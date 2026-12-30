use std::collections::BTreeSet;

use super::error::MidSideMatrixError;
use super::matrix::{validate_band_config, validate_bands, validate_route_rule, validate_routes};
use super::model::{
    AuditionSlot, MAX_ROUTING_SNAPSHOTS, MatrixBandConfig, MatrixSnapshot, MidSideBandMatrixState,
    StemRouteRule,
};

fn make_snapshot(state: &MidSideBandMatrixState, label: &str) -> MatrixSnapshot {
    MatrixSnapshot {
        snapshot_id: state.next_snapshot_id,
        label: label.to_string(),
        active_slot: state.active_slot,
        slot_a_bands: state.slot_a_bands.clone(),
        slot_b_bands: state.slot_b_bands.clone(),
        slot_a_routes: state.slot_a_routes.clone(),
        slot_b_routes: state.slot_b_routes.clone(),
    }
}

fn push_undo_snapshot(state: &mut MidSideBandMatrixState, label: &str) {
    let snapshot = make_snapshot(state, label);
    state.next_snapshot_id = state.next_snapshot_id.saturating_add(1);
    state.undo_stack.push(snapshot);
    if state.undo_stack.len() > MAX_ROUTING_SNAPSHOTS {
        let excess = state.undo_stack.len() - MAX_ROUTING_SNAPSHOTS;
        state.undo_stack.drain(0..excess);
    }
    state.redo_stack.clear();
}

fn restore_snapshot(state: &mut MidSideBandMatrixState, snapshot: MatrixSnapshot) {
    state.active_slot = snapshot.active_slot;
    state.slot_a_bands = snapshot.slot_a_bands;
    state.slot_b_bands = snapshot.slot_b_bands;
    state.slot_a_routes = snapshot.slot_a_routes;
    state.slot_b_routes = snapshot.slot_b_routes;
}

pub fn upsert_band(
    state: &mut MidSideBandMatrixState,
    band: MatrixBandConfig,
) -> Result<(), MidSideMatrixError> {
    validate_band_config(&band)?;
    let mut candidate = match state.active_slot {
        AuditionSlot::SlotB => state.slot_b_bands.clone(),
        AuditionSlot::BypassDry | AuditionSlot::SlotA => state.slot_a_bands.clone(),
    };
    if let Some(existing) = candidate.iter_mut().find(|b| b.band_id == band.band_id) {
        *existing = band;
    } else {
        candidate.push(band);
    }
    candidate.sort_by(|a, b| {
        a.low_hz
            .total_cmp(&b.low_hz)
            .then_with(|| a.band_id.cmp(&b.band_id))
    });
    validate_bands(&candidate)?;
    push_undo_snapshot(state, "更新频段参数");
    match state.active_slot {
        AuditionSlot::SlotB => state.slot_b_bands = candidate,
        AuditionSlot::BypassDry | AuditionSlot::SlotA => state.slot_a_bands = candidate,
    }
    Ok(())
}

pub fn remove_band(
    state: &mut MidSideBandMatrixState,
    band_id: u32,
) -> Result<(), MidSideMatrixError> {
    let (bands_ref, routes_ref) = match state.active_slot {
        AuditionSlot::SlotB => (&state.slot_b_bands, &state.slot_b_routes),
        AuditionSlot::BypassDry | AuditionSlot::SlotA => {
            (&state.slot_a_bands, &state.slot_a_routes)
        }
    };
    if !bands_ref.iter().any(|b| b.band_id == band_id) {
        return Err(MidSideMatrixError::BandNotFound(band_id));
    }
    if let Some(rule) = routes_ref.iter().find(|r| r.band_id == Some(band_id)) {
        return Err(MidSideMatrixError::BandReferencedByRoute {
            band_id,
            route_id: rule.route_id,
        });
    }
    let mut candidate = bands_ref.clone();
    candidate.retain(|b| b.band_id != band_id);
    validate_bands(&candidate)?;
    push_undo_snapshot(state, "移除频段");
    match state.active_slot {
        AuditionSlot::SlotB => state.slot_b_bands = candidate,
        AuditionSlot::BypassDry | AuditionSlot::SlotA => state.slot_a_bands = candidate,
    }
    Ok(())
}

pub fn upsert_route(
    state: &mut MidSideBandMatrixState,
    route: StemRouteRule,
) -> Result<(), MidSideMatrixError> {
    let (bands_ref, routes_ref) = match state.active_slot {
        AuditionSlot::SlotB => (&state.slot_b_bands, &state.slot_b_routes),
        AuditionSlot::BypassDry | AuditionSlot::SlotA => {
            (&state.slot_a_bands, &state.slot_a_routes)
        }
    };
    let valid_ids: BTreeSet<u32> = bands_ref.iter().map(|b| b.band_id).collect();
    validate_route_rule(&route, &valid_ids)?;
    let mut candidate = routes_ref.clone();
    if let Some(existing) = candidate.iter_mut().find(|r| r.route_id == route.route_id) {
        *existing = route;
    } else {
        candidate.push(route);
    }
    validate_routes(&candidate, bands_ref)?;
    push_undo_snapshot(state, "更新分轨路由");
    match state.active_slot {
        AuditionSlot::SlotB => state.slot_b_routes = candidate,
        AuditionSlot::BypassDry | AuditionSlot::SlotA => state.slot_a_routes = candidate,
    }
    Ok(())
}

pub fn remove_route(
    state: &mut MidSideBandMatrixState,
    route_id: u32,
) -> Result<(), MidSideMatrixError> {
    let routes_ref = match state.active_slot {
        AuditionSlot::SlotB => &state.slot_b_routes,
        AuditionSlot::BypassDry | AuditionSlot::SlotA => &state.slot_a_routes,
    };
    if !routes_ref.iter().any(|r| r.route_id == route_id) {
        return Err(MidSideMatrixError::RouteNotFound(route_id));
    }
    push_undo_snapshot(state, "移除分轨路由");
    match state.active_slot {
        AuditionSlot::SlotB => state.slot_b_routes.retain(|r| r.route_id != route_id),
        AuditionSlot::BypassDry | AuditionSlot::SlotA => {
            state.slot_a_routes.retain(|r| r.route_id != route_id);
        }
    }
    Ok(())
}

pub fn switch_audition_slot(state: &mut MidSideBandMatrixState, slot: AuditionSlot) {
    state.active_slot = slot;
}

pub fn copy_slot_a_to_b(state: &mut MidSideBandMatrixState) {
    push_undo_snapshot(state, "复制方案 A 到方案 B");
    state.slot_b_bands = state.slot_a_bands.clone();
    state.slot_b_routes = state.slot_a_routes.clone();
}

pub fn swap_ab_slots(state: &mut MidSideBandMatrixState) {
    push_undo_snapshot(state, "交换 A/B 矩阵方案");
    std::mem::swap(&mut state.slot_a_bands, &mut state.slot_b_bands);
    std::mem::swap(&mut state.slot_a_routes, &mut state.slot_b_routes);
}

pub fn undo_matrix_edit(state: &mut MidSideBandMatrixState) -> Result<u64, MidSideMatrixError> {
    let Some(previous) = state.undo_stack.pop() else {
        return Err(MidSideMatrixError::HistoryEmpty);
    };
    let restored_id = previous.snapshot_id;
    let redo_entry = make_snapshot(state, "重做前状态");
    state.redo_stack.push(redo_entry);
    if state.redo_stack.len() > MAX_ROUTING_SNAPSHOTS {
        let excess = state.redo_stack.len() - MAX_ROUTING_SNAPSHOTS;
        state.redo_stack.drain(0..excess);
    }
    restore_snapshot(state, previous);
    Ok(restored_id)
}

pub fn redo_matrix_edit(state: &mut MidSideBandMatrixState) -> Result<u64, MidSideMatrixError> {
    let Some(next) = state.redo_stack.pop() else {
        return Err(MidSideMatrixError::HistoryEmpty);
    };
    let restored_id = next.snapshot_id;
    let undo_entry = make_snapshot(state, "撤销前状态");
    state.undo_stack.push(undo_entry);
    if state.undo_stack.len() > MAX_ROUTING_SNAPSHOTS {
        let excess = state.undo_stack.len() - MAX_ROUTING_SNAPSHOTS;
        state.undo_stack.drain(0..excess);
    }
    restore_snapshot(state, next);
    Ok(restored_id)
}

pub fn rollback_to_snapshot(
    state: &mut MidSideBandMatrixState,
    snapshot_id: u64,
) -> Result<(), MidSideMatrixError> {
    let Some(pos) = state
        .undo_stack
        .iter()
        .position(|s| s.snapshot_id == snapshot_id)
    else {
        return Err(MidSideMatrixError::SnapshotNotFound(snapshot_id));
    };
    let target = state.undo_stack[pos].clone();
    state.undo_stack.truncate(pos);
    state.redo_stack.clear();
    restore_snapshot(state, target);
    Ok(())
}

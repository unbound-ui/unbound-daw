use std::collections::BTreeMap;

use unbound_daw_core::automation::AutomationTarget;
use unbound_daw_core::id::{BusId, PatchNodeId, SendId, TrackId};
use unbound_daw_core::model::{
    MAX_TRACK_GAIN_DB, MAX_TRACK_PAN, MIN_TRACK_GAIN_DB, MIN_TRACK_PAN, Project,
};
use unbound_daw_core::patch::{NodeRegistry, ParamKey, ParamSpec, ParamValue};

use crate::plan::{CompiledBus, CompiledFxChain, CompiledNode, CompiledTrack};
use crate::registry::DspNodeRegistry;
use crate::smoother::param_key_hash;

use super::lane::CompiledParamTarget;

#[expect(clippy::too_many_arguments)]
pub(super) fn resolve_target(
    target: &AutomationTarget,
    project: &Project,
    tracks: &[CompiledTrack],
    buses: &[CompiledBus],
    master_fx: Option<&CompiledFxChain>,
    track_idx_by_id: &BTreeMap<TrackId, usize>,
    bus_idx_by_id: &BTreeMap<BusId, usize>,
    registry: &DspNodeRegistry,
) -> Option<(CompiledParamTarget, f64, f64, f64)> {
    match target {
        AutomationTarget::TrackGainDb { track_id } => {
            let &track_idx = track_idx_by_id.get(track_id)?;
            let track = project.tracks.get(track_id)?;
            Some((
                CompiledParamTarget::TrackGainDb { track_idx },
                track.gain_db.get(),
                MIN_TRACK_GAIN_DB,
                MAX_TRACK_GAIN_DB,
            ))
        }
        AutomationTarget::TrackPan { track_id } => {
            let &track_idx = track_idx_by_id.get(track_id)?;
            let track = project.tracks.get(track_id)?;
            Some((
                CompiledParamTarget::TrackPan { track_idx },
                track.pan.get(),
                MIN_TRACK_PAN,
                MAX_TRACK_PAN,
            ))
        }
        AutomationTarget::TrackSendGainDb { track_id, send_id } => {
            let &track_idx = track_idx_by_id.get(track_id)?;
            let track = project.tracks.get(track_id)?;
            let send = track.sends.get(send_id)?;
            let send_idx = tracks[track_idx]
                .sends
                .iter()
                .position(|s| s.id == *send_id)?;
            Some((
                CompiledParamTarget::TrackSendGainDb {
                    track_idx,
                    send_idx,
                },
                send.gain_db.get(),
                MIN_TRACK_GAIN_DB,
                MAX_TRACK_GAIN_DB,
            ))
        }
        AutomationTarget::TrackNodeParam {
            track_id,
            node_id,
            param_key,
        } => {
            let &track_idx = track_idx_by_id.get(track_id)?;
            let track = project.tracks.get(track_id)?;
            let patch_node = track.patch.nodes.get(node_id)?;
            let node_idx = tracks[track_idx]
                .nodes
                .iter()
                .position(|n| n.node_id == *node_id)?;
            let (base, min_v, max_v) = resolve_node_param_bounds(patch_node, param_key, registry)?;
            Some((
                CompiledParamTarget::TrackNodeParam {
                    track_idx,
                    node_idx,
                    param_hash: param_key_hash(param_key.as_str()),
                },
                base,
                min_v,
                max_v,
            ))
        }
        AutomationTarget::BusGainDb { bus_id } => {
            let &bus_idx = bus_idx_by_id.get(bus_id)?;
            let bus = project.buses.get(bus_id)?;
            Some((
                CompiledParamTarget::BusGainDb { bus_idx },
                bus.gain_db.get(),
                MIN_TRACK_GAIN_DB,
                MAX_TRACK_GAIN_DB,
            ))
        }
        AutomationTarget::BusPan { bus_id } => {
            let &bus_idx = bus_idx_by_id.get(bus_id)?;
            let bus = project.buses.get(bus_id)?;
            Some((
                CompiledParamTarget::BusPan { bus_idx },
                bus.pan.get(),
                MIN_TRACK_PAN,
                MAX_TRACK_PAN,
            ))
        }
        AutomationTarget::BusNodeParam {
            bus_id,
            node_id,
            param_key,
        } => {
            let &bus_idx = bus_idx_by_id.get(bus_id)?;
            let bus = project.buses.get(bus_id)?;
            let patch_node = bus.fx_chain.nodes.get(node_id)?;
            let node_idx = buses[bus_idx]
                .nodes
                .iter()
                .position(|n| n.node_id == *node_id)?;
            let (base, min_v, max_v) = resolve_node_param_bounds(patch_node, param_key, registry)?;
            Some((
                CompiledParamTarget::BusNodeParam {
                    bus_idx,
                    node_idx,
                    param_hash: param_key_hash(param_key.as_str()),
                },
                base,
                min_v,
                max_v,
            ))
        }
        AutomationTarget::MasterNodeParam { node_id, param_key } => {
            let graph = project.master_fx.as_ref()?;
            let master = master_fx?;
            let patch_node = graph.nodes.get(node_id)?;
            let node_idx = master.nodes.iter().position(|n| n.node_id == *node_id)?;
            let (base, min_v, max_v) = resolve_node_param_bounds(patch_node, param_key, registry)?;
            Some((
                CompiledParamTarget::MasterNodeParam {
                    node_idx,
                    param_hash: param_key_hash(param_key.as_str()),
                },
                base,
                min_v,
                max_v,
            ))
        }
    }
}

fn resolve_node_param_bounds(
    patch_node: &unbound_daw_core::patch::PatchNode,
    param_key: &ParamKey,
    registry: &DspNodeRegistry,
) -> Option<(f64, f64, f64)> {
    let spec = NodeRegistry::lookup(registry, &patch_node.kind)?;
    let param_spec = spec.params.get(param_key)?;
    let ParamSpec::Float { min, max, .. } = param_spec else {
        return None;
    };
    let min_v = min.get();
    let max_v = max.get();
    let default_v = registry
        .descriptor(&patch_node.kind)
        .and_then(|d| d.param(param_key.as_str()))
        .and_then(|m| match m.default_value {
            ParamValue::Float(v) => Some(v.get()),
            _ => None,
        })
        .unwrap_or(min_v);
    let base = match patch_node.params.get(param_key) {
        Some(ParamValue::Float(v)) => v.get().clamp(min_v, max_v),
        _ => default_v.clamp(min_v, max_v),
    };
    Some((base, min_v, max_v))
}

pub fn find_send_idx(track: &CompiledTrack, send_id: SendId) -> Option<usize> {
    track.sends.iter().position(|s| s.id == send_id)
}

pub fn find_node_idx(nodes: &[CompiledNode], node_id: PatchNodeId) -> Option<usize> {
    nodes.iter().position(|n| n.node_id == node_id)
}

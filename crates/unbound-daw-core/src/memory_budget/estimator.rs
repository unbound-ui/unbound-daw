use std::collections::BTreeMap;
use std::mem::size_of;

use crate::audio_clip::{
    AudioAssetRef, AudioClip, WaveformPeakBucket, WaveformPeakLevel, WaveformPeaks,
};
use crate::automation::{AutomationLane, AutomationPoint, ModulationRoute, Modulator};
use crate::freeze::TrackFreezeState;
use crate::group_bus::GroupBusMetadata;
use crate::model::{BusSend, MidiClip, MidiNote, MixerBus, Project, Track};
use crate::patch::{ParamValue, PatchEdge, PatchGraph, PatchNode};
use crate::tempo_map::{TempoMap, TempoPoint, TimeSignaturePoint};

pub const BTREE_ENTRY_OVERHEAD_BYTES: u64 = 32;
pub const ARC_CONTROL_BLOCK_BYTES: u64 = 16;

pub fn usize_to_u64(value: usize) -> u64 {
    u64::try_from(value).unwrap_or(u64::MAX)
}

pub fn estimate_string_bytes(value: &str) -> u64 {
    usize_to_u64(size_of::<String>()).saturating_add(usize_to_u64(value.len()))
}

pub fn estimate_json_value_bytes(value: &serde_json::Value) -> u64 {
    let base = usize_to_u64(size_of::<serde_json::Value>());
    match value {
        serde_json::Value::Null | serde_json::Value::Bool(_) | serde_json::Value::Number(_) => base,
        serde_json::Value::String(text) => base.saturating_add(usize_to_u64(text.len())),
        serde_json::Value::Array(items) => items.iter().fold(base, |acc, item| {
            acc.saturating_add(estimate_json_value_bytes(item))
        }),
        serde_json::Value::Object(map) => map.iter().fold(base, |acc, (k, v)| {
            acc.saturating_add(BTREE_ENTRY_OVERHEAD_BYTES)
                .saturating_add(estimate_string_bytes(k))
                .saturating_add(estimate_json_value_bytes(v))
        }),
    }
}

pub fn estimate_extra_fields_bytes(fields: &BTreeMap<String, serde_json::Value>) -> u64 {
    fields.iter().fold(0_u64, |acc, (k, v)| {
        acc.saturating_add(BTREE_ENTRY_OVERHEAD_BYTES)
            .saturating_add(estimate_string_bytes(k))
            .saturating_add(estimate_json_value_bytes(v))
    })
}

pub fn estimate_midi_note_bytes(note: &MidiNote) -> u64 {
    usize_to_u64(size_of::<MidiNote>())
        .saturating_add(estimate_extra_fields_bytes(&note.extra_fields))
}

pub fn estimate_midi_clip_bytes(clip: &MidiClip) -> u64 {
    let base = usize_to_u64(size_of::<MidiClip>())
        .saturating_add(usize_to_u64(clip.name.as_str().len()))
        .saturating_add(estimate_extra_fields_bytes(&clip.extra_fields));
    clip.notes.values().fold(base, |acc, note| {
        acc.saturating_add(BTREE_ENTRY_OVERHEAD_BYTES)
            .saturating_add(estimate_midi_note_bytes(note))
    })
}

pub fn estimate_audio_clip_bytes(clip: &AudioClip) -> u64 {
    usize_to_u64(size_of::<AudioClip>())
        .saturating_add(usize_to_u64(clip.name.as_str().len()))
        .saturating_add(estimate_extra_fields_bytes(&clip.extra_fields))
}

pub fn estimate_audio_asset_ref_bytes(asset: &AudioAssetRef) -> u64 {
    usize_to_u64(size_of::<AudioAssetRef>())
        .saturating_add(usize_to_u64(asset.name.as_str().len()))
        .saturating_add(usize_to_u64(asset.relative_path.len()))
        .saturating_add(estimate_extra_fields_bytes(&asset.extra_fields))
}

pub fn estimate_bus_send_bytes(send: &BusSend) -> u64 {
    usize_to_u64(size_of::<BusSend>())
        .saturating_add(estimate_extra_fields_bytes(&send.extra_fields))
}

pub fn estimate_param_value_bytes(value: &ParamValue) -> u64 {
    let base = usize_to_u64(size_of::<ParamValue>());
    match value {
        ParamValue::Enum(text) => base.saturating_add(usize_to_u64(text.as_str().len())),
        ParamValue::Float(_) | ParamValue::Int(_) | ParamValue::Bool(_) => base,
    }
}

pub fn estimate_patch_node_bytes(node: &PatchNode) -> u64 {
    let base = usize_to_u64(size_of::<PatchNode>())
        .saturating_add(usize_to_u64(node.kind.as_str().len()))
        .saturating_add(estimate_extra_fields_bytes(&node.extra_fields));
    node.params.iter().fold(base, |acc, (k, v)| {
        acc.saturating_add(BTREE_ENTRY_OVERHEAD_BYTES)
            .saturating_add(usize_to_u64(k.as_str().len()))
            .saturating_add(estimate_param_value_bytes(v))
    })
}

pub fn estimate_patch_edge_bytes(edge: &PatchEdge) -> u64 {
    usize_to_u64(size_of::<PatchEdge>())
        .saturating_add(usize_to_u64(edge.from.port.as_str().len()))
        .saturating_add(usize_to_u64(edge.to.port.as_str().len()))
        .saturating_add(estimate_extra_fields_bytes(&edge.extra_fields))
}

pub fn estimate_patch_graph_bytes(graph: &PatchGraph) -> u64 {
    let base = usize_to_u64(size_of::<PatchGraph>())
        .saturating_add(estimate_extra_fields_bytes(&graph.extra_fields));
    let with_nodes = graph.nodes.values().fold(base, |acc, node| {
        acc.saturating_add(BTREE_ENTRY_OVERHEAD_BYTES)
            .saturating_add(estimate_patch_node_bytes(node))
    });
    graph.edges.values().fold(with_nodes, |acc, edge| {
        acc.saturating_add(BTREE_ENTRY_OVERHEAD_BYTES)
            .saturating_add(estimate_patch_edge_bytes(edge))
    })
}

pub fn estimate_freeze_state_bytes(state: &TrackFreezeState) -> u64 {
    usize_to_u64(size_of::<TrackFreezeState>()).saturating_add(match state {
        TrackFreezeState::Unfrozen => 0,
        TrackFreezeState::Frozen(meta) => usize_to_u64(meta.sha256_hex.len()),
    })
}

pub fn estimate_track_bytes(track: &Track) -> u64 {
    let mut total = usize_to_u64(size_of::<Track>())
        .saturating_add(usize_to_u64(track.name.as_str().len()))
        .saturating_add(estimate_patch_graph_bytes(&track.patch))
        .saturating_add(estimate_freeze_state_bytes(&track.freeze_state))
        .saturating_add(estimate_extra_fields_bytes(&track.extra_fields));
    for send in track.sends.values() {
        total = total
            .saturating_add(BTREE_ENTRY_OVERHEAD_BYTES)
            .saturating_add(estimate_bus_send_bytes(send));
    }
    for clip in track.clips.values() {
        total = total
            .saturating_add(BTREE_ENTRY_OVERHEAD_BYTES)
            .saturating_add(estimate_midi_clip_bytes(clip));
    }
    for clip in track.audio_clips.values() {
        total = total
            .saturating_add(BTREE_ENTRY_OVERHEAD_BYTES)
            .saturating_add(estimate_audio_clip_bytes(clip));
    }
    total
}

pub fn estimate_mixer_bus_bytes(bus: &MixerBus) -> u64 {
    usize_to_u64(size_of::<MixerBus>())
        .saturating_add(usize_to_u64(bus.name.as_str().len()))
        .saturating_add(estimate_patch_graph_bytes(&bus.fx_chain))
        .saturating_add(estimate_extra_fields_bytes(&bus.extra_fields))
}

pub fn estimate_group_bus_meta_bytes(meta: &GroupBusMetadata) -> u64 {
    usize_to_u64(size_of::<GroupBusMetadata>())
        .saturating_add(estimate_extra_fields_bytes(&meta.extra_fields))
}

pub fn estimate_automation_point_bytes(point: &AutomationPoint) -> u64 {
    usize_to_u64(size_of::<AutomationPoint>())
        .saturating_add(estimate_extra_fields_bytes(&point.extra_fields))
}

pub fn estimate_automation_lane_bytes(lane: &AutomationLane) -> u64 {
    let base = usize_to_u64(size_of::<AutomationLane>())
        .saturating_add(estimate_extra_fields_bytes(&lane.extra_fields));
    lane.points.values().fold(base, |acc, point| {
        acc.saturating_add(BTREE_ENTRY_OVERHEAD_BYTES)
            .saturating_add(estimate_automation_point_bytes(point))
    })
}

pub fn estimate_modulator_bytes(modulator: &Modulator) -> u64 {
    usize_to_u64(size_of::<Modulator>())
        .saturating_add(usize_to_u64(modulator.name.as_str().len()))
        .saturating_add(estimate_extra_fields_bytes(&modulator.extra_fields))
}

pub fn estimate_modulation_route_bytes(route: &ModulationRoute) -> u64 {
    usize_to_u64(size_of::<ModulationRoute>())
        .saturating_add(estimate_extra_fields_bytes(&route.extra_fields))
}

pub fn estimate_tempo_map_bytes(tempo_map: &TempoMap) -> u64 {
    usize_to_u64(size_of::<TempoMap>())
        .saturating_add(
            usize_to_u64(tempo_map.tempo_points.len())
                .saturating_mul(usize_to_u64(size_of::<TempoPoint>())),
        )
        .saturating_add(
            usize_to_u64(tempo_map.time_signature_points.len())
                .saturating_mul(usize_to_u64(size_of::<TimeSignaturePoint>())),
        )
}

pub fn estimate_project_bytes(project: &Project) -> u64 {
    let mut total = usize_to_u64(size_of::<Project>())
        .saturating_add(usize_to_u64(project.name.as_str().len()))
        .saturating_add(estimate_extra_fields_bytes(
            &project.id_allocator.extra_fields,
        ))
        .saturating_add(estimate_extra_fields_bytes(&project.extra_fields));
    if let Some(tempo_map) = &project.tempo_map {
        total = total.saturating_add(estimate_tempo_map_bytes(tempo_map));
    }
    if let Some(master_fx) = &project.master_fx {
        total = total.saturating_add(estimate_patch_graph_bytes(master_fx));
    }
    for track in project.tracks.values() {
        total = total
            .saturating_add(BTREE_ENTRY_OVERHEAD_BYTES)
            .saturating_add(estimate_track_bytes(track));
    }
    for bus in project.buses.values() {
        total = total
            .saturating_add(BTREE_ENTRY_OVERHEAD_BYTES)
            .saturating_add(estimate_mixer_bus_bytes(bus));
    }
    for meta in project.group_bus_meta.values() {
        total = total
            .saturating_add(BTREE_ENTRY_OVERHEAD_BYTES)
            .saturating_add(estimate_group_bus_meta_bytes(meta));
    }
    for lane in project.automation_lanes.values() {
        total = total
            .saturating_add(BTREE_ENTRY_OVERHEAD_BYTES)
            .saturating_add(estimate_automation_lane_bytes(lane));
    }
    for modulator in project.modulators.values() {
        total = total
            .saturating_add(BTREE_ENTRY_OVERHEAD_BYTES)
            .saturating_add(estimate_modulator_bytes(modulator));
    }
    for route in project.modulation_routes.values() {
        total = total
            .saturating_add(BTREE_ENTRY_OVERHEAD_BYTES)
            .saturating_add(estimate_modulation_route_bytes(route));
    }
    for asset in project.audio_assets.values() {
        total = total
            .saturating_add(BTREE_ENTRY_OVERHEAD_BYTES)
            .saturating_add(estimate_audio_asset_ref_bytes(asset));
    }
    total
}

pub fn estimate_waveform_peaks_bytes(peaks: &WaveformPeaks) -> u64 {
    let base = usize_to_u64(size_of::<WaveformPeaks>());
    let levels_vec = usize_to_u64(peaks.levels.len())
        .saturating_mul(usize_to_u64(size_of::<WaveformPeakLevel>()));
    let buckets_total = peaks.levels.iter().fold(0_u64, |acc, level| {
        let level_bytes = usize_to_u64(level.buckets.len())
            .saturating_mul(usize_to_u64(size_of::<WaveformPeakBucket>()));
        acc.saturating_add(level_bytes)
    });
    base.saturating_add(levels_vec)
        .saturating_add(buckets_total)
}

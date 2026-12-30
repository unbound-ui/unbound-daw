use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use unbound_daw_core::audio_elastic::ProjectAudioElasticState;
use unbound_daw_core::id::{AudioAssetId, BusId, PatchNodeId, TrackId};
use unbound_daw_core::model::{BusTarget, MixerBus, ModelError, Project, SendTap, Track};
use unbound_daw_core::patch::{PatchGraph, PortDirection, PortKind};
use unbound_daw_core::timebase::{RoundingMode, SampleRate};

use crate::audio_clip::AudioAssetStore;
use crate::nodes::db_to_linear;
use crate::smoother::ParamSmoother;
use crate::tempo::TempoIntegrator;
use crate::{BLOCK_FRAMES, DspError, DspNodeRegistry, RenderSeed};

use super::clip_compile::{compile_track_audio_clips, compile_track_frozen_buffer};
use super::factory::build_node_processor;
use super::runtime::{
    ChannelBlockMeter, CompiledBus, CompiledFxChain, CompiledNode, CompiledSend, CompiledTrack,
    MidiEventKind, ScheduledMidiEvent, equal_power_pan_gains,
};

pub(super) type ResampledStereoCache = BTreeMap<AudioAssetId, (Arc<[f32]>, Arc<[f32]>)>;

pub(super) fn topo_sort_buses(buses: &BTreeMap<BusId, MixerBus>) -> Result<Vec<BusId>, DspError> {
    if buses.is_empty() {
        return Ok(Vec::new());
    }
    let mut indegree: BTreeMap<BusId, usize> = buses.keys().map(|&id| (id, 0)).collect();
    let mut adjacency: BTreeMap<BusId, Vec<BusId>> =
        buses.keys().map(|&id| (id, Vec::new())).collect();

    for (&bus_id, bus) in buses {
        if let BusTarget::Bus(target_id) = bus.output_target {
            if !buses.contains_key(&target_id) {
                return Err(DspError::Model(ModelError::DanglingBusOutputBus {
                    bus_id,
                    target_bus_id: target_id,
                }));
            }
            if let Some(neighbors) = adjacency.get_mut(&bus_id) {
                neighbors.push(target_id);
            }
            if let Some(deg) = indegree.get_mut(&target_id) {
                *deg += 1;
            }
        }
    }

    let mut ready: BTreeSet<BusId> = indegree
        .iter()
        .filter_map(|(&id, &deg)| if deg == 0 { Some(id) } else { None })
        .collect();
    let mut order = Vec::with_capacity(buses.len());

    while let Some(bus_id) = ready.pop_first() {
        order.push(bus_id);
        if let Some(neighbors) = adjacency.get(&bus_id) {
            for &next in neighbors {
                if let Some(deg) = indegree.get_mut(&next) {
                    *deg -= 1;
                    if *deg == 0 {
                        ready.insert(next);
                    }
                }
            }
        }
    }

    if order.len() != buses.len() {
        return Err(DspError::Model(ModelError::BusRoutingCycle));
    }

    Ok(order)
}

pub(super) fn compute_solo_mute_audibility(
    project: &Project,
) -> (BTreeMap<TrackId, bool>, BTreeMap<BusId, bool>) {
    let any_solo =
        project.tracks.values().any(|t| t.solo) || project.buses.values().any(|b| b.solo);

    let mut track_audible = BTreeMap::new();
    let mut bus_audible = BTreeMap::new();

    if !any_solo {
        for (&id, track) in &project.tracks {
            track_audible.insert(id, !track.mute);
        }
        for (&id, bus) in &project.buses {
            bus_audible.insert(id, !bus.mute);
        }
        return (track_audible, bus_audible);
    }

    for (&id, track) in &project.tracks {
        track_audible.insert(id, track.solo && !track.mute);
    }
    for (&id, bus) in &project.buses {
        bus_audible.insert(id, bus.solo && !bus.mute);
    }

    let mut pending_buses: Vec<BusId> = Vec::new();
    for track in project.tracks.values() {
        if !track_audible.get(&track.id).copied().unwrap_or(false) {
            continue;
        }
        if let BusTarget::Bus(target_id) = track.output_target {
            pending_buses.push(target_id);
        }
        for send in track.sends.values() {
            if send.enabled && send.tap == SendTap::PostFader {
                pending_buses.push(send.target_bus);
            }
        }
    }
    for bus in project.buses.values() {
        if bus_audible.get(&bus.id).copied().unwrap_or(false)
            && let BusTarget::Bus(target_id) = bus.output_target
        {
            pending_buses.push(target_id);
        }
    }

    let mut visited = BTreeSet::new();
    while let Some(bus_id) = pending_buses.pop() {
        if !visited.insert(bus_id) {
            continue;
        }
        if let Some(bus) = project.buses.get(&bus_id)
            && !bus.mute
        {
            bus_audible.insert(bus_id, true);
            if let BusTarget::Bus(next_id) = bus.output_target {
                pending_buses.push(next_id);
            }
        }
    }

    (track_audible, bus_audible)
}

fn compile_patch_nodes(
    graph: &PatchGraph,
    sample_rate: SampleRate,
    seed: RenderSeed,
    salt_base: u64,
    registry: &DspNodeRegistry,
    allow_external_input: bool,
) -> Result<(Vec<CompiledNode>, usize), DspError> {
    let mut indegree: BTreeMap<PatchNodeId, usize> =
        graph.nodes.keys().map(|&id| (id, 0)).collect();
    let mut adjacency: BTreeMap<PatchNodeId, Vec<PatchNodeId>> =
        graph.nodes.keys().map(|&id| (id, Vec::new())).collect();
    let mut audio_inputs: BTreeMap<PatchNodeId, Vec<PatchNodeId>> =
        graph.nodes.keys().map(|&id| (id, Vec::new())).collect();

    for edge in graph.edges.values() {
        if let Some(neighbors) = adjacency.get_mut(&edge.from.node_id) {
            neighbors.push(edge.to.node_id);
        }
        if let Some(deg) = indegree.get_mut(&edge.to.node_id) {
            *deg += 1;
        }
        if let Some(from_node) = graph.nodes.get(&edge.from.node_id)
            && let Some(spec) =
                unbound_daw_core::patch::NodeRegistry::lookup(registry, &from_node.kind)
            && let Some(port) = spec.find_port(&edge.from.port)
            && port.kind == PortKind::Audio
            && let Some(list) = audio_inputs.get_mut(&edge.to.node_id)
        {
            list.push(edge.from.node_id);
        }
    }

    let mut ready: BTreeSet<PatchNodeId> = indegree
        .iter()
        .filter_map(|(&id, &deg)| if deg == 0 { Some(id) } else { None })
        .collect();
    let mut topo_order: Vec<PatchNodeId> = Vec::with_capacity(graph.nodes.len());

    while let Some(node_id) = ready.pop_first() {
        topo_order.push(node_id);
        if let Some(neighbors) = adjacency.get(&node_id) {
            for &next in neighbors {
                if let Some(deg) = indegree.get_mut(&next) {
                    *deg -= 1;
                    if *deg == 0 {
                        ready.insert(next);
                    }
                }
            }
        }
    }

    let mut buffer_index_by_node: BTreeMap<PatchNodeId, usize> = BTreeMap::new();
    for (idx, &node_id) in topo_order.iter().enumerate() {
        buffer_index_by_node.insert(node_id, idx);
    }

    let sr_hz = f64::from(sample_rate.get());
    let mut nodes = Vec::with_capacity(topo_order.len());
    for (idx, &node_id) in topo_order.iter().enumerate() {
        let patch_node = graph.nodes.get(&node_id).ok_or(
            unbound_daw_core::patch::PatchError::MissingOutputNode(node_id),
        )?;
        let input_buffers: Vec<usize> = audio_inputs
            .get(&node_id)
            .map(|sources| {
                sources
                    .iter()
                    .filter_map(|src_id| buffer_index_by_node.get(src_id).copied())
                    .collect()
            })
            .unwrap_or_default();
        let salt = salt_base
            .wrapping_mul(0x9E37_79B9)
            .wrapping_add(node_id.get());
        let processor = build_node_processor(patch_node, sr_hz, seed, salt)?;
        let receives_external_input = allow_external_input && input_buffers.is_empty();
        nodes.push(CompiledNode {
            node_id,
            input_buffers,
            output_buffer: idx,
            receives_external_input,
            bypass: patch_node.bypass,
            bypass_wet_gain: if patch_node.bypass { 0.0 } else { 1.0 },
            processor,
        });
    }

    let output_buffer_idx = *buffer_index_by_node.get(&graph.output_node).ok_or(
        unbound_daw_core::patch::PatchError::MissingOutputNode(graph.output_node),
    )?;

    Ok((nodes, output_buffer_idx))
}

#[allow(clippy::too_many_arguments)]
pub(super) fn compile_track(
    track: &Track,
    tempo: &TempoIntegrator,
    sample_rate: SampleRate,
    seed: RenderSeed,
    audible: bool,
    bus_idx_by_id: &BTreeMap<BusId, usize>,
    registry: &DspNodeRegistry,
    assets: &AudioAssetStore,
    resampled_cache: &mut ResampledStereoCache,
    elastic_state: &ProjectAudioElasticState,
) -> Result<CompiledTrack, DspError> {
    let frozen_bypass = compile_track_frozen_buffer(track, sample_rate, assets, resampled_cache);

    let (nodes, output_buffer_idx, has_audio_clip_injection_node, audio_clips, events) =
        if frozen_bypass.is_some() {
            (Vec::new(), 0, false, Vec::new(), Vec::new())
        } else {
            let (mut nodes, output_buffer_idx) = compile_patch_nodes(
                &track.patch,
                sample_rate,
                seed,
                track.id.get(),
                registry,
                false,
            )?;

            let mut has_root_audio_in = false;
            for node in &mut nodes {
                if node.input_buffers.is_empty()
                    && node_accepts_audio_input(&track.patch, node.node_id, registry)
                {
                    node.receives_external_input = true;
                    has_root_audio_in = true;
                }
            }
            if !has_root_audio_in {
                for node in &mut nodes {
                    if node_accepts_audio_input(&track.patch, node.node_id, registry) {
                        node.receives_external_input = true;
                        break;
                    }
                }
            }
            let has_audio_clip_injection_node = nodes.iter().any(|n| n.receives_external_input);

            let audio_clips = compile_track_audio_clips(
                track,
                tempo,
                sample_rate,
                assets,
                resampled_cache,
                elastic_state,
            )?;

            let mut events = Vec::new();
            for clip in track.clips.values() {
                for note in clip.notes.values() {
                    let start_tick = unbound_daw_core::timebase::Tick::new(
                        clip.start.get().saturating_add(note.start_offset.get()),
                    );
                    let end_tick = start_tick
                        .checked_add(note.duration)
                        .ok_or(unbound_daw_core::timebase::TimebaseError::Overflow)?;
                    let start_frame = tempo
                        .tick_to_sample(start_tick, RoundingMode::Nearest)?
                        .get();
                    let raw_end_frame =
                        tempo.tick_to_sample(end_tick, RoundingMode::Nearest)?.get();
                    let end_frame = raw_end_frame.max(start_frame.saturating_add(1));
                    events.push(ScheduledMidiEvent {
                        frame: start_frame,
                        kind: MidiEventKind::NoteOn,
                        pitch: note.pitch.get(),
                        velocity: note.velocity.get(),
                        note_id: note.id.get(),
                    });
                    events.push(ScheduledMidiEvent {
                        frame: end_frame,
                        kind: MidiEventKind::NoteOff,
                        pitch: note.pitch.get(),
                        velocity: 0,
                        note_id: note.id.get(),
                    });
                }
            }

            events.sort_by_key(|ev| (ev.frame, ev.kind, ev.pitch, ev.note_id));

            (
                nodes,
                output_buffer_idx,
                has_audio_clip_injection_node,
                audio_clips,
                events,
            )
        };

    let output_target = match track.output_target {
        BusTarget::Master => None,
        BusTarget::Bus(bus_id) => {
            let idx = *bus_idx_by_id
                .get(&bus_id)
                .ok_or(ModelError::DanglingTrackOutputBus {
                    track_id: track.id,
                    bus_id,
                })?;
            Some(idx)
        }
    };

    let sr_hz = f64::from(sample_rate.get());
    let mut sends = Vec::with_capacity(track.sends.len());
    for send in track.sends.values() {
        let target_bus_idx =
            *bus_idx_by_id
                .get(&send.target_bus)
                .ok_or(ModelError::DanglingSendTargetBus {
                    track_id: track.id,
                    send_id: send.id,
                    bus_id: send.target_bus,
                })?;
        let send_gain_linear = db_to_linear(send.gain_db.get());
        let mut gain_smoother = ParamSmoother::new(send_gain_linear, 8.0, sr_hz);
        gain_smoother.reset(send_gain_linear);
        sends.push(CompiledSend {
            id: send.id,
            target_bus_idx,
            gain_linear: send_gain_linear,
            gain_smoother,
            tap: send.tap,
            enabled: send.enabled,
            pdc_compensation_samples: 0,
            pdc_delay: None,
        });
    }
    let gain_linear = db_to_linear(track.gain_db.get());
    let (pan_l, pan_r) = equal_power_pan_gains(track.pan.get());
    let scratch_count = if frozen_bypass.is_some() {
        1
    } else {
        nodes.len()
    };

    Ok(CompiledTrack {
        id: track.id,
        audible,
        gain_linear,
        pan_l,
        pan_r,
        gain_smoother: ParamSmoother::new(gain_linear, 8.0, sr_hz),
        pan_l_smoother: ParamSmoother::new(pan_l, 8.0, sr_hz),
        pan_r_smoother: ParamSmoother::new(pan_r, 8.0, sr_hz),
        output_target,
        sends,
        nodes,
        output_buffer_idx,
        events,
        audio_clips,
        has_audio_clip_injection_node,
        frozen_bypass,
        audio_clip_l: [0.0; BLOCK_FRAMES],
        audio_clip_r: [0.0; BLOCK_FRAMES],
        scratch_l: vec![[0.0; BLOCK_FRAMES]; scratch_count],
        scratch_r: vec![[0.0; BLOCK_FRAMES]; scratch_count],
        in_mix_l: [0.0; BLOCK_FRAMES],
        in_mix_r: [0.0; BLOCK_FRAMES],
        post_l: [0.0; BLOCK_FRAMES],
        post_r: [0.0; BLOCK_FRAMES],
        meter: ChannelBlockMeter {
            id: track.id.get(),
            ..ChannelBlockMeter::default()
        },
        last_render_us: 0.0,
        pdc_compensation_samples: 0,
        pdc_delay: None,
    })
}

fn node_accepts_audio_input(
    graph: &PatchGraph,
    node_id: PatchNodeId,
    registry: &DspNodeRegistry,
) -> bool {
    let Some(node) = graph.nodes.get(&node_id) else {
        return false;
    };
    let Some(spec) = unbound_daw_core::patch::NodeRegistry::lookup(registry, &node.kind) else {
        return false;
    };
    spec.ports
        .iter()
        .any(|p| p.direction == PortDirection::Input && p.kind == PortKind::Audio)
}

pub(super) fn compile_bus(
    bus: &MixerBus,
    sample_rate: SampleRate,
    seed: RenderSeed,
    audible: bool,
    bus_idx_by_id: &BTreeMap<BusId, usize>,
    registry: &DspNodeRegistry,
) -> Result<CompiledBus, DspError> {
    let (nodes, output_buffer_idx) = compile_patch_nodes(
        &bus.fx_chain,
        sample_rate,
        seed,
        bus.id.get().wrapping_add(0xB050_0000),
        registry,
        true,
    )?;

    let output_target = match bus.output_target {
        BusTarget::Master => None,
        BusTarget::Bus(target_bus_id) => {
            let idx =
                *bus_idx_by_id
                    .get(&target_bus_id)
                    .ok_or(ModelError::DanglingBusOutputBus {
                        bus_id: bus.id,
                        target_bus_id,
                    })?;
            Some(idx)
        }
    };

    let sr_hz = f64::from(sample_rate.get());
    let gain_linear = db_to_linear(bus.gain_db.get());
    let (pan_l, pan_r) = equal_power_pan_gains(bus.pan.get());
    let scratch_count = nodes.len();

    Ok(CompiledBus {
        id: bus.id,
        kind: bus.kind,
        audible,
        gain_linear,
        pan_l,
        pan_r,
        gain_smoother: ParamSmoother::new(gain_linear, 8.0, sr_hz),
        pan_l_smoother: ParamSmoother::new(pan_l, 8.0, sr_hz),
        pan_r_smoother: ParamSmoother::new(pan_r, 8.0, sr_hz),
        output_target,
        nodes,
        output_buffer_idx,
        input_l: [0.0; BLOCK_FRAMES],
        input_r: [0.0; BLOCK_FRAMES],
        scratch_l: vec![[0.0; BLOCK_FRAMES]; scratch_count],
        scratch_r: vec![[0.0; BLOCK_FRAMES]; scratch_count],
        in_mix_l: [0.0; BLOCK_FRAMES],
        in_mix_r: [0.0; BLOCK_FRAMES],
        post_l: [0.0; BLOCK_FRAMES],
        post_r: [0.0; BLOCK_FRAMES],
        meter: ChannelBlockMeter {
            id: bus.id.get(),
            ..ChannelBlockMeter::default()
        },
        pdc_compensation_samples: 0,
        pdc_delay: None,
    })
}

pub(super) fn compile_fx_chain(
    graph: &PatchGraph,
    sample_rate: SampleRate,
    seed: RenderSeed,
    salt_base: u64,
    registry: &DspNodeRegistry,
) -> Result<CompiledFxChain, DspError> {
    let (nodes, output_buffer_idx) =
        compile_patch_nodes(graph, sample_rate, seed, salt_base, registry, true)?;
    let scratch_count = nodes.len();
    Ok(CompiledFxChain {
        nodes,
        output_buffer_idx,
        scratch_l: vec![[0.0; BLOCK_FRAMES]; scratch_count],
        scratch_r: vec![[0.0; BLOCK_FRAMES]; scratch_count],
        in_mix_l: [0.0; BLOCK_FRAMES],
        in_mix_r: [0.0; BLOCK_FRAMES],
    })
}

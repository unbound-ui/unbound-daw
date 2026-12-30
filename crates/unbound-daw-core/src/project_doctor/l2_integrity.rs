use std::collections::{BTreeMap, BTreeSet};

use serde_json::json;

use crate::automation::{
    AutomationCurve, AutomationTarget, MAX_AUTOMATION_TENSION, MAX_MODULATION_DEPTH,
    MIN_AUTOMATION_TENSION, MIN_MODULATION_DEPTH, ModSourceSpec,
};
use crate::group_bus::MAX_GROUP_BUS_COLOR_INDEX;
use crate::id::{AudioClipId, AutomationLaneId, BusId, ClipId, PatchEdgeId, PatchNodeId};
use crate::model::{
    BusKind, BusTarget, MAX_TRACK_GAIN_DB, MAX_TRACK_PAN, MIN_TRACK_GAIN_DB, MIN_TRACK_PAN, Project,
};
use crate::patch::{
    FiniteF64, NodeKindId, NodeRegistry, NodeSpec, ParamKey, ParamSpec, ParamValue, PatchGraph,
    PatchNode, PortDirection,
};
use crate::timebase::{TickDuration, TickRange};

use super::types::{
    BYPASS_PLACEHOLDER_METADATA_KEY, BYPASS_PLACEHOLDER_NODE_KIND, DiagnosticFinding,
    DiagnosticLevel, DiagnosticSeverity, FaultCode, ProjectDoctorError, RepairAction,
    RepairOptions,
};

const WELL_KNOWN_FALLBACK_KINDS: [&str; 7] = [
    BYPASS_PLACEHOLDER_NODE_KIND,
    "audio.pass",
    "bus.pass",
    "synth.out",
    "synth.output",
    "out",
    "output",
];

pub(crate) fn repair_project_integrity(
    project: &mut Project,
    registry: &dyn NodeRegistry,
    options: &RepairOptions,
    findings: &mut Vec<DiagnosticFinding>,
) -> Result<(), ProjectDoctorError> {
    let fallback_kind = resolve_fallback_node_kind(registry, options);

    repair_buses(project, registry, fallback_kind.as_ref(), findings)?;
    repair_group_bus_meta(project, findings);
    repair_tracks(project, registry, fallback_kind.as_ref(), findings)?;

    if let Some(master_fx) = &mut project.master_fx {
        repair_patch_graph(
            master_fx,
            "$.project.master_fx",
            registry,
            fallback_kind.as_ref(),
            findings,
        )?;
    }

    repair_automation_lanes(project, registry, findings);
    repair_modulators(project, findings);
    repair_modulation_routes(project, registry, findings);
    recompute_id_allocator(project, findings);

    Ok(())
}

fn resolve_fallback_node_kind(
    registry: &dyn NodeRegistry,
    options: &RepairOptions,
) -> Option<NodeKindId> {
    if let Some(explicit) = &options.fallback_node_kind
        && registry.lookup(explicit).is_some()
    {
        return Some(explicit.clone());
    }
    for candidate in WELL_KNOWN_FALLBACK_KINDS {
        if let Ok(kind) = NodeKindId::new(candidate)
            && registry.lookup(&kind).is_some()
        {
            return Some(kind);
        }
    }
    None
}

fn repair_buses(
    project: &mut Project,
    registry: &dyn NodeRegistry,
    fallback_kind: Option<&NodeKindId>,
    findings: &mut Vec<DiagnosticFinding>,
) -> Result<(), ProjectDoctorError> {
    let bus_ids: BTreeSet<BusId> = project.buses.keys().copied().collect();

    for (&bus_id, bus) in &mut project.buses {
        let base_path = format!("$.project.buses.{}", bus_id.get());
        repair_patch_graph(
            &mut bus.fx_chain,
            &format!("{base_path}.fx_chain"),
            registry,
            fallback_kind,
            findings,
        )?;

        if let BusTarget::Bus(target_bus_id) = bus.output_target
            && (!bus_ids.contains(&target_bus_id) || target_bus_id == bus_id)
        {
            bus.output_target = BusTarget::Master;
            findings.push(DiagnosticFinding {
                level: DiagnosticLevel::L2ReferentialIntegrity,
                severity: DiagnosticSeverity::Error,
                code: if target_bus_id == bus_id {
                    FaultCode::BusRoutingCycle
                } else {
                    FaultCode::DanglingBusTarget
                },
                json_path: format!("{base_path}.output_target"),
                original_value: Some(format!("bus:{}", target_bus_id.get())),
                repaired_value: Some("master".to_string()),
                action: if target_bus_id == bus_id {
                    RepairAction::BrokeRoutingCycle
                } else {
                    RepairAction::ResetToMaster
                },
                message: "reset invalid or self-referencing bus output_target to master"
                    .to_string(),
            });
        }
    }

    break_bus_routing_cycles(project, findings);
    Ok(())
}

fn break_bus_routing_cycles(project: &mut Project, findings: &mut Vec<DiagnosticFinding>) {
    while let Some(cycle_breaker) = find_bus_cycle_breaker(&project.buses) {
        if let Some(bus) = project.buses.get_mut(&cycle_breaker) {
            let original = match bus.output_target {
                BusTarget::Bus(target) => Some(format!("bus:{}", target.get())),
                BusTarget::Master => Some("master".to_string()),
            };
            bus.output_target = BusTarget::Master;
            findings.push(DiagnosticFinding {
                level: DiagnosticLevel::L2ReferentialIntegrity,
                severity: DiagnosticSeverity::Error,
                code: FaultCode::BusRoutingCycle,
                json_path: format!("$.project.buses.{}.output_target", cycle_breaker.get()),
                original_value: original,
                repaired_value: Some("master".to_string()),
                action: RepairAction::BrokeRoutingCycle,
                message: "broke mixer bus routing cycle by routing bus to master".to_string(),
            });
        } else {
            break;
        }
    }
}

fn find_bus_cycle_breaker(buses: &BTreeMap<BusId, crate::model::MixerBus>) -> Option<BusId> {
    for &start in buses.keys() {
        let mut visited = BTreeSet::new();
        let mut path = Vec::new();
        let mut current = start;
        while visited.insert(current) {
            path.push(current);
            let Some(bus) = buses.get(&current) else {
                break;
            };
            match bus.output_target {
                BusTarget::Master => break,
                BusTarget::Bus(next) => {
                    if let Some(pos) = path.iter().position(|&id| id == next) {
                        return path[pos..].iter().copied().max();
                    }
                    current = next;
                }
            }
        }
    }
    None
}

fn repair_group_bus_meta(project: &mut Project, findings: &mut Vec<DiagnosticFinding>) {
    let mut to_remove = Vec::new();
    for (&bus_id, meta) in &mut project.group_bus_meta {
        match project.buses.get(&bus_id) {
            None => {
                to_remove.push((bus_id, FaultCode::DanglingGroupBusRef, "missing bus"));
            }
            Some(bus) if bus.kind != BusKind::Group => {
                to_remove.push((bus_id, FaultCode::InvalidGroupBusMeta, "non-group bus"));
            }
            Some(_) => {
                if meta.color_index > MAX_GROUP_BUS_COLOR_INDEX {
                    let orig = meta.color_index;
                    meta.color_index = MAX_GROUP_BUS_COLOR_INDEX;
                    findings.push(DiagnosticFinding {
                        level: DiagnosticLevel::L3DomainValuesAndNodes,
                        severity: DiagnosticSeverity::Warning,
                        code: FaultCode::OutOfRangeColorIndex,
                        json_path: format!("$.project.group_bus_meta.{}.color_index", bus_id.get()),
                        original_value: Some(orig.to_string()),
                        repaired_value: Some(MAX_GROUP_BUS_COLOR_INDEX.to_string()),
                        action: RepairAction::Clamped,
                        message: "clamped group_bus_meta color_index".to_string(),
                    });
                }
            }
        }
    }

    for (bus_id, code, reason) in to_remove {
        project.group_bus_meta.remove(&bus_id);
        findings.push(DiagnosticFinding {
            level: DiagnosticLevel::L2ReferentialIntegrity,
            severity: DiagnosticSeverity::Warning,
            code,
            json_path: format!("$.project.group_bus_meta.{}", bus_id.get()),
            original_value: Some(bus_id.get().to_string()),
            repaired_value: None,
            action: RepairAction::PrunedDanglingRef,
            message: format!("pruned group_bus_meta referencing {reason}"),
        });
    }
}

fn repair_tracks(
    project: &mut Project,
    registry: &dyn NodeRegistry,
    fallback_kind: Option<&NodeKindId>,
    findings: &mut Vec<DiagnosticFinding>,
) -> Result<(), ProjectDoctorError> {
    let valid_buses: BTreeSet<BusId> = project.buses.keys().copied().collect();
    let audio_assets = project.audio_assets.clone();

    for (&track_id, track) in &mut project.tracks {
        let base_path = format!("$.project.tracks.{}", track_id.get());
        repair_patch_graph(
            &mut track.patch,
            &format!("{base_path}.patch"),
            registry,
            fallback_kind,
            findings,
        )?;

        if let BusTarget::Bus(bus_id) = track.output_target
            && !valid_buses.contains(&bus_id)
        {
            track.output_target = BusTarget::Master;
            findings.push(DiagnosticFinding {
                level: DiagnosticLevel::L2ReferentialIntegrity,
                severity: DiagnosticSeverity::Error,
                code: FaultCode::DanglingGroupBusRef,
                json_path: format!("{base_path}.output_target"),
                original_value: Some(format!("bus:{}", bus_id.get())),
                repaired_value: Some("master".to_string()),
                action: RepairAction::ResetToMaster,
                message: "reset dangling track output_target bus to master".to_string(),
            });
        }

        let dangling_sends: Vec<_> = track
            .sends
            .iter()
            .filter(|(_, send)| !valid_buses.contains(&send.target_bus))
            .map(|(&send_id, send)| (send_id, send.target_bus))
            .collect();
        for (send_id, bus_id) in dangling_sends {
            track.sends.remove(&send_id);
            findings.push(DiagnosticFinding {
                level: DiagnosticLevel::L2ReferentialIntegrity,
                severity: DiagnosticSeverity::Error,
                code: FaultCode::DanglingBusTarget,
                json_path: format!("{base_path}.sends.{}", send_id.get()),
                original_value: Some(format!("bus:{}", bus_id.get())),
                repaired_value: None,
                action: RepairAction::PrunedDanglingRef,
                message: "pruned send targeting missing mixer bus".to_string(),
            });
        }

        repair_track_midi_clips(track, &base_path, findings);
        repair_track_audio_clips(track, &audio_assets, &base_path, findings);
    }

    Ok(())
}

fn repair_track_midi_clips(
    track: &mut crate::model::Track,
    base_path: &str,
    findings: &mut Vec<DiagnosticFinding>,
) {
    for (&clip_id, clip) in &mut track.clips {
        let clip_dur = clip.duration.get();
        let mut prune_notes = Vec::new();
        for (&note_id, note) in &mut clip.notes {
            let note_end = note.start_offset.get().saturating_add(note.duration.get());
            if note_end > clip_dur {
                if note.start_offset.get() >= clip_dur {
                    prune_notes.push(note_id);
                } else if let Ok(clamped_dur) =
                    TickDuration::new(clip_dur - note.start_offset.get())
                {
                    let orig = note.duration.get();
                    note.duration = clamped_dur;
                    findings.push(DiagnosticFinding {
                        level: DiagnosticLevel::L2ReferentialIntegrity,
                        severity: DiagnosticSeverity::Warning,
                        code: FaultCode::NoteOutOfClipBounds,
                        json_path: format!(
                            "{base_path}.clips.{}.notes.{}.duration",
                            clip_id.get(),
                            note_id.get()
                        ),
                        original_value: Some(orig.to_string()),
                        repaired_value: Some(clamped_dur.get().to_string()),
                        action: RepairAction::Clamped,
                        message: "clamped note duration to clip boundary".to_string(),
                    });
                }
            }
        }
        for note_id in prune_notes {
            clip.notes.remove(&note_id);
            findings.push(DiagnosticFinding {
                level: DiagnosticLevel::L2ReferentialIntegrity,
                severity: DiagnosticSeverity::Warning,
                code: FaultCode::NoteOutOfClipBounds,
                json_path: format!(
                    "{base_path}.clips.{}.notes.{}",
                    clip_id.get(),
                    note_id.get()
                ),
                original_value: Some(note_id.get().to_string()),
                repaired_value: None,
                action: RepairAction::PrunedInvalidEntry,
                message: "pruned note starting past clip boundary".to_string(),
            });
        }
    }

    let mut ranges: Vec<(TickRange, ClipId)> = track
        .clips
        .values()
        .filter_map(|c| c.tick_range().ok().map(|r| (r, c.id)))
        .collect();
    ranges.sort_by_key(|(r, id)| (r.start(), r.end(), *id));
    let mut last_end = None;
    let mut overlapping = Vec::new();
    for (range, clip_id) in ranges {
        if let Some(prev_end) = last_end
            && range.start() < prev_end
        {
            overlapping.push(clip_id);
            continue;
        }
        last_end = Some(range.end());
    }
    for clip_id in overlapping {
        track.clips.remove(&clip_id);
        findings.push(DiagnosticFinding {
            level: DiagnosticLevel::L2ReferentialIntegrity,
            severity: DiagnosticSeverity::Warning,
            code: FaultCode::OverlappingClips,
            json_path: format!("{base_path}.clips.{}", clip_id.get()),
            original_value: Some(clip_id.get().to_string()),
            repaired_value: None,
            action: RepairAction::PrunedInvalidEntry,
            message: "pruned overlapping MIDI clip".to_string(),
        });
    }
}

fn repair_track_audio_clips(
    track: &mut crate::model::Track,
    audio_assets: &BTreeMap<crate::id::AudioAssetId, crate::audio_clip::AudioAssetRef>,
    base_path: &str,
    findings: &mut Vec<DiagnosticFinding>,
) {
    let dangling: Vec<_> = track
        .audio_clips
        .iter()
        .filter(|(_, clip)| !audio_assets.contains_key(&clip.asset_id))
        .map(|(&clip_id, clip)| (clip_id, clip.asset_id))
        .collect();
    for (clip_id, asset_id) in dangling {
        track.audio_clips.remove(&clip_id);
        findings.push(DiagnosticFinding {
            level: DiagnosticLevel::L2ReferentialIntegrity,
            severity: DiagnosticSeverity::Error,
            code: FaultCode::DanglingAudioAssetRef,
            json_path: format!("{base_path}.audio_clips.{}", clip_id.get()),
            original_value: Some(format!("asset:{}", asset_id.get())),
            repaired_value: None,
            action: RepairAction::PrunedDanglingRef,
            message: "pruned audio clip referencing missing audio_asset_id".to_string(),
        });
    }

    for (&clip_id, clip) in &mut track.audio_clips {
        let clip_path = format!("{base_path}.audio_clips.{}", clip_id.get());
        if let Some(asset) = audio_assets.get(&clip.asset_id)
            && clip.source_offset_frames >= asset.frame_count
        {
            let orig = clip.source_offset_frames;
            let clamped = asset.frame_count.saturating_sub(1);
            clip.source_offset_frames = clamped;
            findings.push(DiagnosticFinding {
                level: DiagnosticLevel::L3DomainValuesAndNodes,
                severity: DiagnosticSeverity::Warning,
                code: FaultCode::InvalidAudioClipBounds,
                json_path: format!("{clip_path}.source_offset_frames"),
                original_value: Some(orig.to_string()),
                repaired_value: Some(clamped.to_string()),
                action: RepairAction::Clamped,
                message: "clamped audio clip source_offset_frames within asset bounds".to_string(),
            });
        }
        let dur = clip.duration.get();
        if clip.fade_in_ticks.saturating_add(clip.fade_out_ticks) > dur {
            let orig = format!("{}+{}", clip.fade_in_ticks, clip.fade_out_ticks);
            clip.fade_in_ticks = clip.fade_in_ticks.min(dur / 2);
            clip.fade_out_ticks = clip.fade_out_ticks.min(dur - clip.fade_in_ticks);
            findings.push(DiagnosticFinding {
                level: DiagnosticLevel::L3DomainValuesAndNodes,
                severity: DiagnosticSeverity::Warning,
                code: FaultCode::InvalidAudioClipBounds,
                json_path: format!("{clip_path}.fade_in_ticks"),
                original_value: Some(orig),
                repaired_value: Some(format!("{}+{}", clip.fade_in_ticks, clip.fade_out_ticks)),
                action: RepairAction::Clamped,
                message: "clamped audio clip fades to fit clip duration".to_string(),
            });
        }
    }

    let mut ranges: Vec<(TickRange, AudioClipId)> = track
        .audio_clips
        .values()
        .filter_map(|c| c.tick_range().ok().map(|r| (r, c.id)))
        .collect();
    ranges.sort_by_key(|(r, id)| (r.start(), r.end(), *id));
    let mut last_end = None;
    let mut overlapping = Vec::new();
    for (range, clip_id) in ranges {
        if let Some(prev_end) = last_end
            && range.start() < prev_end
        {
            overlapping.push(clip_id);
            continue;
        }
        last_end = Some(range.end());
    }
    for clip_id in overlapping {
        track.audio_clips.remove(&clip_id);
        findings.push(DiagnosticFinding {
            level: DiagnosticLevel::L2ReferentialIntegrity,
            severity: DiagnosticSeverity::Warning,
            code: FaultCode::OverlappingClips,
            json_path: format!("{base_path}.audio_clips.{}", clip_id.get()),
            original_value: Some(clip_id.get().to_string()),
            repaired_value: None,
            action: RepairAction::PrunedInvalidEntry,
            message: "pruned overlapping audio clip".to_string(),
        });
    }
}

fn repair_patch_graph(
    patch: &mut PatchGraph,
    base_path: &str,
    registry: &dyn NodeRegistry,
    fallback_kind: Option<&NodeKindId>,
    findings: &mut Vec<DiagnosticFinding>,
) -> Result<(), ProjectDoctorError> {
    let existing_valid_kind = patch
        .nodes
        .values()
        .find(|node| registry.lookup(&node.kind).is_some())
        .map(|node| node.kind.clone());
    let resolved_fallback = fallback_kind.cloned().or(existing_valid_kind);

    if patch.nodes.is_empty() {
        let kind = resolved_fallback
            .clone()
            .ok_or(ProjectDoctorError::NoFallbackNodeKind)?;
        let spec = registry
            .lookup(&kind)
            .ok_or(ProjectDoctorError::NoFallbackNodeKind)?;
        let node_id = patch.output_node;
        let node = PatchNode {
            id: node_id,
            kind: kind.clone(),
            bypass: true,
            params: build_default_params(spec),
            extra_fields: BTreeMap::new(),
        };
        patch.nodes.insert(node_id, node);
        findings.push(DiagnosticFinding {
            level: DiagnosticLevel::L2ReferentialIntegrity,
            severity: DiagnosticSeverity::Error,
            code: FaultCode::PatchMissingOutputNode,
            json_path: format!("{base_path}.nodes.{}", node_id.get()),
            original_value: None,
            repaired_value: Some(kind.as_str().to_string()),
            action: RepairAction::DowngradedToBypassPlaceholder,
            message: "synthesized bypassed output node for empty patch graph".to_string(),
        });
    }

    for (&node_id, node) in &mut patch.nodes {
        let node_path = format!("{base_path}.nodes.{}", node_id.get());
        if registry.lookup(&node.kind).is_none() {
            let fallback = resolved_fallback
                .clone()
                .ok_or(ProjectDoctorError::NoFallbackNodeKind)?;
            let fallback_spec = registry
                .lookup(&fallback)
                .ok_or(ProjectDoctorError::NoFallbackNodeKind)?;
            let original_kind = node.kind.as_str().to_string();
            let preserved_params = serde_json::to_value(&node.params).unwrap_or_else(|_| json!({}));
            node.extra_fields.insert(
                BYPASS_PLACEHOLDER_METADATA_KEY.to_string(),
                json!({
                    "original_kind": original_kind,
                    "original_params": preserved_params,
                }),
            );
            node.kind = fallback.clone();
            node.bypass = true;
            node.params = build_default_params(fallback_spec);
            findings.push(DiagnosticFinding {
                level: DiagnosticLevel::L3DomainValuesAndNodes,
                severity: DiagnosticSeverity::Warning,
                code: FaultCode::UnknownNodeKind,
                json_path: format!("{node_path}.kind"),
                original_value: Some(original_kind),
                repaired_value: Some(fallback.as_str().to_string()),
                action: RepairAction::DowngradedToBypassPlaceholder,
                message: "downgraded unknown node kind to bypassed placeholder while preserving original params".to_string(),
            });
        } else if let Some(spec) = registry.lookup(&node.kind) {
            repair_node_params(node, spec, &node_path, findings);
        }
    }

    if !patch.nodes.contains_key(&patch.output_node)
        && let Some(&first_id) = patch.nodes.keys().next()
    {
        let orig = patch.output_node;
        patch.output_node = first_id;
        findings.push(DiagnosticFinding {
            level: DiagnosticLevel::L2ReferentialIntegrity,
            severity: DiagnosticSeverity::Error,
            code: FaultCode::PatchMissingOutputNode,
            json_path: format!("{base_path}.output_node"),
            original_value: Some(orig.get().to_string()),
            repaired_value: Some(first_id.get().to_string()),
            action: RepairAction::ReplacedWithDefault,
            message: "repointed missing output_node to existing node".to_string(),
        });
    }

    let mut invalid_edges = Vec::new();
    for (&edge_id, edge) in &patch.edges {
        let Some(from_node) = patch.nodes.get(&edge.from.node_id) else {
            invalid_edges.push((edge_id, FaultCode::PatchDanglingEdge, "missing source node"));
            continue;
        };
        let Some(to_node) = patch.nodes.get(&edge.to.node_id) else {
            invalid_edges.push((edge_id, FaultCode::PatchDanglingEdge, "missing target node"));
            continue;
        };
        let Some(from_spec) = registry.lookup(&from_node.kind) else {
            invalid_edges.push((edge_id, FaultCode::PatchDanglingEdge, "unknown source spec"));
            continue;
        };
        let Some(to_spec) = registry.lookup(&to_node.kind) else {
            invalid_edges.push((edge_id, FaultCode::PatchDanglingEdge, "unknown target spec"));
            continue;
        };
        let Some(from_port) = from_spec.find_port(&edge.from.port) else {
            invalid_edges.push((
                edge_id,
                FaultCode::PatchInvalidEdgePort,
                "unknown source port",
            ));
            continue;
        };
        let Some(to_port) = to_spec.find_port(&edge.to.port) else {
            invalid_edges.push((
                edge_id,
                FaultCode::PatchInvalidEdgePort,
                "unknown target port",
            ));
            continue;
        };
        if from_port.direction != PortDirection::Output
            || to_port.direction != PortDirection::Input
            || from_port.kind != to_port.kind
        {
            invalid_edges.push((
                edge_id,
                FaultCode::PatchInvalidEdgePort,
                "incompatible port direction or kind",
            ));
        }
    }

    for (edge_id, code, reason) in invalid_edges {
        patch.edges.remove(&edge_id);
        findings.push(DiagnosticFinding {
            level: DiagnosticLevel::L2ReferentialIntegrity,
            severity: DiagnosticSeverity::Error,
            code,
            json_path: format!("{base_path}.edges.{}", edge_id.get()),
            original_value: Some(edge_id.get().to_string()),
            repaired_value: None,
            action: RepairAction::PrunedDanglingRef,
            message: format!("pruned invalid patch edge ({reason})"),
        });
    }

    break_patch_graph_cycles(patch, base_path, findings);
    Ok(())
}

fn break_patch_graph_cycles(
    patch: &mut PatchGraph,
    base_path: &str,
    findings: &mut Vec<DiagnosticFinding>,
) {
    while let Some(edge_id) = find_patch_cycle_edge(patch) {
        patch.edges.remove(&edge_id);
        findings.push(DiagnosticFinding {
            level: DiagnosticLevel::L2ReferentialIntegrity,
            severity: DiagnosticSeverity::Error,
            code: FaultCode::PatchRoutingCycle,
            json_path: format!("{base_path}.edges.{}", edge_id.get()),
            original_value: Some(edge_id.get().to_string()),
            repaired_value: None,
            action: RepairAction::BrokeRoutingCycle,
            message: "pruned patch edge participating in routing cycle".to_string(),
        });
    }
}

fn find_patch_cycle_edge(patch: &PatchGraph) -> Option<PatchEdgeId> {
    let mut indegree: BTreeMap<PatchNodeId, usize> =
        patch.nodes.keys().map(|&id| (id, 0)).collect();
    let mut adjacency: BTreeMap<PatchNodeId, Vec<PatchNodeId>> =
        patch.nodes.keys().map(|&id| (id, Vec::new())).collect();

    for edge in patch.edges.values() {
        if let Some(neighbors) = adjacency.get_mut(&edge.from.node_id) {
            neighbors.push(edge.to.node_id);
        }
        if let Some(deg) = indegree.get_mut(&edge.to.node_id) {
            *deg += 1;
        }
    }

    let mut ready: BTreeSet<PatchNodeId> = indegree
        .iter()
        .filter_map(|(&id, &deg)| if deg == 0 { Some(id) } else { None })
        .collect();
    let mut visited = BTreeSet::new();

    while let Some(node_id) = ready.pop_first() {
        visited.insert(node_id);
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

    if visited.len() == patch.nodes.len() {
        return None;
    }

    patch
        .edges
        .iter()
        .rev()
        .find(|(_, edge)| {
            !visited.contains(&edge.from.node_id) && !visited.contains(&edge.to.node_id)
        })
        .map(|(&edge_id, _)| edge_id)
}

fn build_default_params(spec: &NodeSpec) -> BTreeMap<ParamKey, ParamValue> {
    let mut params = BTreeMap::new();
    for (key, param_spec) in &spec.params {
        if param_spec.is_required()
            && let Some(val) = default_value_for_spec(param_spec)
        {
            params.insert(key.clone(), val);
        }
    }
    params
}

fn default_value_for_spec(spec: &ParamSpec) -> Option<ParamValue> {
    match spec {
        ParamSpec::Float { min, max, .. } => {
            let clamped = 0.0_f64.clamp(min.get(), max.get());
            FiniteF64::new(clamped).ok().map(ParamValue::Float)
        }
        ParamSpec::Int { min, max, .. } => Some(ParamValue::Int(0_i64.clamp(*min, *max))),
        ParamSpec::Bool { .. } => Some(ParamValue::Bool(false)),
        ParamSpec::Enum { variants, .. } => variants.first().cloned().map(ParamValue::Enum),
    }
}

fn repair_node_params(
    node: &mut PatchNode,
    spec: &NodeSpec,
    node_path: &str,
    findings: &mut Vec<DiagnosticFinding>,
) {
    let unknown_keys: Vec<ParamKey> = node
        .params
        .keys()
        .filter(|key| !spec.params.contains_key(*key))
        .cloned()
        .collect();
    for key in unknown_keys {
        node.params.remove(&key);
        findings.push(DiagnosticFinding {
            level: DiagnosticLevel::L3DomainValuesAndNodes,
            severity: DiagnosticSeverity::Warning,
            code: FaultCode::InvalidNodeParam,
            json_path: format!("{node_path}.params.{}", key.as_str()),
            original_value: Some(key.as_str().to_string()),
            repaired_value: None,
            action: RepairAction::PrunedInvalidEntry,
            message: "pruned unknown parameter not present in node spec".to_string(),
        });
    }

    for (key, param_spec) in &spec.params {
        match node.params.get_mut(key) {
            None if param_spec.is_required() => {
                if let Some(default_val) = default_value_for_spec(param_spec) {
                    node.params.insert(key.clone(), default_val);
                    findings.push(DiagnosticFinding {
                        level: DiagnosticLevel::L3DomainValuesAndNodes,
                        severity: DiagnosticSeverity::Warning,
                        code: FaultCode::InvalidNodeParam,
                        json_path: format!("{node_path}.params.{}", key.as_str()),
                        original_value: None,
                        repaired_value: Some("default".to_string()),
                        action: RepairAction::ReplacedWithDefault,
                        message: "inserted missing required node parameter".to_string(),
                    });
                }
            }
            Some(val) => match (param_spec, val) {
                (ParamSpec::Float { min, max, .. }, ParamValue::Float(v)) => {
                    if *v < *min || *v > *max {
                        let orig = v.get();
                        let clamped = orig.clamp(min.get(), max.get());
                        if let Ok(finite) = FiniteF64::new(clamped) {
                            *v = finite;
                            findings.push(DiagnosticFinding {
                                level: DiagnosticLevel::L3DomainValuesAndNodes,
                                severity: DiagnosticSeverity::Warning,
                                code: FaultCode::InvalidNodeParam,
                                json_path: format!("{node_path}.params.{}", key.as_str()),
                                original_value: Some(orig.to_string()),
                                repaired_value: Some(clamped.to_string()),
                                action: RepairAction::Clamped,
                                message: "clamped float node parameter to spec bounds".to_string(),
                            });
                        }
                    }
                }
                (ParamSpec::Int { min, max, .. }, ParamValue::Int(v)) => {
                    if *v < *min || *v > *max {
                        let orig = *v;
                        *v = orig.clamp(*min, *max);
                        findings.push(DiagnosticFinding {
                            level: DiagnosticLevel::L3DomainValuesAndNodes,
                            severity: DiagnosticSeverity::Warning,
                            code: FaultCode::InvalidNodeParam,
                            json_path: format!("{node_path}.params.{}", key.as_str()),
                            original_value: Some(orig.to_string()),
                            repaired_value: Some((*v).to_string()),
                            action: RepairAction::Clamped,
                            message: "clamped int node parameter to spec bounds".to_string(),
                        });
                    }
                }
                (ParamSpec::Bool { .. }, ParamValue::Bool(_)) => {}
                (ParamSpec::Enum { variants, .. }, ParamValue::Enum(v)) => {
                    if !variants.contains(v)
                        && let Some(first) = variants.first().cloned()
                    {
                        let orig = v.as_str().to_string();
                        *v = first.clone();
                        findings.push(DiagnosticFinding {
                            level: DiagnosticLevel::L3DomainValuesAndNodes,
                            severity: DiagnosticSeverity::Warning,
                            code: FaultCode::InvalidNodeParam,
                            json_path: format!("{node_path}.params.{}", key.as_str()),
                            original_value: Some(orig),
                            repaired_value: Some(first.as_str().to_string()),
                            action: RepairAction::ReplacedWithDefault,
                            message: "replaced invalid enum variant with first valid variant"
                                .to_string(),
                        });
                    }
                }
                (spec_mismatch, slot) => {
                    if let Some(default_val) = default_value_for_spec(spec_mismatch) {
                        *slot = default_val;
                        findings.push(DiagnosticFinding {
                            level: DiagnosticLevel::L3DomainValuesAndNodes,
                            severity: DiagnosticSeverity::Warning,
                            code: FaultCode::InvalidNodeParam,
                            json_path: format!("{node_path}.params.{}", key.as_str()),
                            original_value: Some("type_mismatch".to_string()),
                            repaired_value: Some("default".to_string()),
                            action: RepairAction::ReplacedWithDefault,
                            message: "replaced mismatched node parameter type with default"
                                .to_string(),
                        });
                    }
                }
            },
            None => {}
        }
    }
}

fn repair_automation_lanes(
    project: &mut Project,
    registry: &dyn NodeRegistry,
    findings: &mut Vec<DiagnosticFinding>,
) {
    let mut lane_bounds: BTreeMap<AutomationLaneId, (f64, f64)> = BTreeMap::new();
    let mut dangling_lanes = Vec::new();
    for (&lane_id, lane) in &project.automation_lanes {
        match resolve_target_bounds(project, &lane.target, registry) {
            Some(bounds) => {
                lane_bounds.insert(lane_id, bounds);
            }
            None => dangling_lanes.push(lane_id),
        }
    }

    for lane_id in dangling_lanes {
        project.automation_lanes.remove(&lane_id);
        findings.push(DiagnosticFinding {
            level: DiagnosticLevel::L2ReferentialIntegrity,
            severity: DiagnosticSeverity::Error,
            code: FaultCode::DanglingAutomationTarget,
            json_path: format!("$.project.automation_lanes.{}", lane_id.get()),
            original_value: Some(lane_id.get().to_string()),
            repaired_value: None,
            action: RepairAction::PrunedDanglingRef,
            message: "pruned automation lane targeting missing entity or parameter".to_string(),
        });
    }

    let mut seen_enabled_targets: BTreeSet<AutomationTarget> = BTreeSet::new();
    for (&lane_id, lane) in &mut project.automation_lanes {
        let lane_path = format!("$.project.automation_lanes.{}", lane_id.get());
        if lane.enabled && !seen_enabled_targets.insert(lane.target.clone()) {
            lane.enabled = false;
            findings.push(DiagnosticFinding {
                level: DiagnosticLevel::L2ReferentialIntegrity,
                severity: DiagnosticSeverity::Warning,
                code: FaultCode::DuplicateEnabledAutomationLane,
                json_path: format!("{lane_path}.enabled"),
                original_value: Some("true".to_string()),
                repaired_value: Some("false".to_string()),
                action: RepairAction::DisabledDuplicateLane,
                message: "disabled duplicate enabled automation lane for same target".to_string(),
            });
        }
        if let Some(&(min_val, max_val)) = lane_bounds.get(&lane_id) {
            for (&point_id, point) in &mut lane.points {
                let raw_val = point.value.get();
                if !(min_val..=max_val).contains(&raw_val) {
                    let clamped = raw_val.clamp(min_val, max_val);
                    if let Ok(finite) = FiniteF64::new(clamped) {
                        point.value = finite;
                        findings.push(DiagnosticFinding {
                            level: DiagnosticLevel::L3DomainValuesAndNodes,
                            severity: DiagnosticSeverity::Error,
                            code: FaultCode::OutOfRangeAutomationValue,
                            json_path: format!("{lane_path}.points.{}.value", point_id.get()),
                            original_value: Some(raw_val.to_string()),
                            repaired_value: Some(clamped.to_string()),
                            action: RepairAction::Clamped,
                            message: format!(
                                "clamped automation point value to {min_val}..={max_val}"
                            ),
                        });
                    }
                }
                if let AutomationCurve::Exponential { tension } = &mut point.curve {
                    let raw_t = tension.get();
                    if !(MIN_AUTOMATION_TENSION..=MAX_AUTOMATION_TENSION).contains(&raw_t) {
                        let clamped = raw_t.clamp(MIN_AUTOMATION_TENSION, MAX_AUTOMATION_TENSION);
                        if let Ok(finite) = FiniteF64::new(clamped) {
                            *tension = finite;
                            findings.push(DiagnosticFinding {
                                level: DiagnosticLevel::L3DomainValuesAndNodes,
                                severity: DiagnosticSeverity::Warning,
                                code: FaultCode::OutOfRangeAutomationTension,
                                json_path: format!(
                                    "{lane_path}.points.{}.curve.tension",
                                    point_id.get()
                                ),
                                original_value: Some(raw_t.to_string()),
                                repaired_value: Some(clamped.to_string()),
                                action: RepairAction::Clamped,
                                message: "clamped automation curve tension to -1.0..=1.0"
                                    .to_string(),
                            });
                        }
                    }
                }
            }
        }
    }
}

fn repair_modulators(project: &mut Project, findings: &mut Vec<DiagnosticFinding>) {
    let dangling: Vec<_> = project
        .modulators
        .iter()
        .filter_map(|(&id, modulator)| match &modulator.source {
            ModSourceSpec::Lfo { .. } => None,
            ModSourceSpec::EnvelopeFollower {
                source_track_id, ..
            } if !project.tracks.contains_key(source_track_id) => Some(id),
            ModSourceSpec::AdsrMod { track_id, .. } if !project.tracks.contains_key(track_id) => {
                Some(id)
            }
            _ => None,
        })
        .collect();
    for id in dangling {
        project.modulators.remove(&id);
        findings.push(DiagnosticFinding {
            level: DiagnosticLevel::L2ReferentialIntegrity,
            severity: DiagnosticSeverity::Error,
            code: FaultCode::DanglingModulatorRef,
            json_path: format!("$.project.modulators.{}", id.get()),
            original_value: Some(id.get().to_string()),
            repaired_value: None,
            action: RepairAction::PrunedDanglingRef,
            message: "pruned modulator referencing missing track".to_string(),
        });
    }
}

fn repair_modulation_routes(
    project: &mut Project,
    registry: &dyn NodeRegistry,
    findings: &mut Vec<DiagnosticFinding>,
) {
    let dangling: Vec<_> = project
        .modulation_routes
        .iter()
        .filter(|(_, route)| {
            !project.modulators.contains_key(&route.source_id)
                || resolve_target_bounds(project, &route.target, registry).is_none()
        })
        .map(|(&route_id, _)| route_id)
        .collect();
    for route_id in dangling {
        project.modulation_routes.remove(&route_id);
        findings.push(DiagnosticFinding {
            level: DiagnosticLevel::L2ReferentialIntegrity,
            severity: DiagnosticSeverity::Error,
            code: FaultCode::DanglingModulationRoute,
            json_path: format!("$.project.modulation_routes.{}", route_id.get()),
            original_value: Some(route_id.get().to_string()),
            repaired_value: None,
            action: RepairAction::PrunedDanglingRef,
            message: "pruned modulation route with dangling modulator or target".to_string(),
        });
    }

    for (&route_id, route) in &mut project.modulation_routes {
        let raw = route.depth.get();
        if !(MIN_MODULATION_DEPTH..=MAX_MODULATION_DEPTH).contains(&raw) {
            let clamped = raw.clamp(MIN_MODULATION_DEPTH, MAX_MODULATION_DEPTH);
            if let Ok(finite) = FiniteF64::new(clamped) {
                route.depth = finite;
                findings.push(DiagnosticFinding {
                    level: DiagnosticLevel::L3DomainValuesAndNodes,
                    severity: DiagnosticSeverity::Warning,
                    code: FaultCode::OutOfRangeModulationDepth,
                    json_path: format!("$.project.modulation_routes.{}.depth", route_id.get()),
                    original_value: Some(raw.to_string()),
                    repaired_value: Some(clamped.to_string()),
                    action: RepairAction::Clamped,
                    message: "clamped modulation route depth to -1.0..=1.0".to_string(),
                });
            }
        }
    }
}

fn resolve_target_bounds(
    project: &Project,
    target: &AutomationTarget,
    registry: &dyn NodeRegistry,
) -> Option<(f64, f64)> {
    match target {
        AutomationTarget::TrackGainDb { track_id } => project
            .tracks
            .contains_key(track_id)
            .then_some((MIN_TRACK_GAIN_DB, MAX_TRACK_GAIN_DB)),
        AutomationTarget::TrackPan { track_id } => project
            .tracks
            .contains_key(track_id)
            .then_some((MIN_TRACK_PAN, MAX_TRACK_PAN)),
        AutomationTarget::TrackSendGainDb { track_id, send_id } => project
            .tracks
            .get(track_id)
            .is_some_and(|t| t.sends.contains_key(send_id))
            .then_some((MIN_TRACK_GAIN_DB, MAX_TRACK_GAIN_DB)),
        AutomationTarget::TrackNodeParam {
            track_id,
            node_id,
            param_key,
        } => {
            let track = project.tracks.get(track_id)?;
            resolve_patch_float_bounds(&track.patch, *node_id, param_key, registry)
        }
        AutomationTarget::BusGainDb { bus_id } => project
            .buses
            .contains_key(bus_id)
            .then_some((MIN_TRACK_GAIN_DB, MAX_TRACK_GAIN_DB)),
        AutomationTarget::BusPan { bus_id } => project
            .buses
            .contains_key(bus_id)
            .then_some((MIN_TRACK_PAN, MAX_TRACK_PAN)),
        AutomationTarget::BusNodeParam {
            bus_id,
            node_id,
            param_key,
        } => {
            let bus = project.buses.get(bus_id)?;
            resolve_patch_float_bounds(&bus.fx_chain, *node_id, param_key, registry)
        }
        AutomationTarget::MasterNodeParam { node_id, param_key } => {
            let master_fx = project.master_fx.as_ref()?;
            resolve_patch_float_bounds(master_fx, *node_id, param_key, registry)
        }
    }
}

fn resolve_patch_float_bounds(
    patch: &PatchGraph,
    node_id: PatchNodeId,
    param_key: &ParamKey,
    registry: &dyn NodeRegistry,
) -> Option<(f64, f64)> {
    let node = patch.nodes.get(&node_id)?;
    let spec = registry.lookup(&node.kind)?;
    match spec.params.get(param_key) {
        Some(ParamSpec::Float { min, max, .. }) => Some((min.get(), max.get())),
        _ => None,
    }
}

fn recompute_id_allocator(project: &mut Project, findings: &mut Vec<DiagnosticFinding>) {
    let max_id = compute_max_existing_id(project);
    if project.id_allocator.peek_next() <= max_id {
        let orig = project.id_allocator.peek_next();
        if project.id_allocator.ensure_above(max_id).is_ok() {
            findings.push(DiagnosticFinding {
                level: DiagnosticLevel::L2ReferentialIntegrity,
                severity: DiagnosticSeverity::Error,
                code: FaultCode::IdAllocatorOutOfSync,
                json_path: "$.project.id_allocator.next_id".to_string(),
                original_value: Some(orig.to_string()),
                repaired_value: Some(project.id_allocator.peek_next().to_string()),
                action: RepairAction::RecomputedAllocator,
                message: format!("recomputed id_allocator.next_id above max existing id {max_id}"),
            });
        }
    }
}

fn compute_max_existing_id(project: &Project) -> u64 {
    let mut max_id = 0_u64;
    for &id in project.audio_assets.keys() {
        max_id = max_id.max(id.get());
    }
    for (&bus_id, bus) in &project.buses {
        max_id = max_id.max(bus_id.get());
        for &node_id in bus.fx_chain.nodes.keys() {
            max_id = max_id.max(node_id.get());
        }
        for &edge_id in bus.fx_chain.edges.keys() {
            max_id = max_id.max(edge_id.get());
        }
    }
    for (&track_id, track) in &project.tracks {
        max_id = max_id.max(track_id.get());
        for &node_id in track.patch.nodes.keys() {
            max_id = max_id.max(node_id.get());
        }
        for &edge_id in track.patch.edges.keys() {
            max_id = max_id.max(edge_id.get());
        }
        for &send_id in track.sends.keys() {
            max_id = max_id.max(send_id.get());
        }
        for (&clip_id, clip) in &track.clips {
            max_id = max_id.max(clip_id.get());
            for &note_id in clip.notes.keys() {
                max_id = max_id.max(note_id.get());
            }
        }
        for &audio_clip_id in track.audio_clips.keys() {
            max_id = max_id.max(audio_clip_id.get());
        }
    }
    if let Some(master_fx) = &project.master_fx {
        for &node_id in master_fx.nodes.keys() {
            max_id = max_id.max(node_id.get());
        }
        for &edge_id in master_fx.edges.keys() {
            max_id = max_id.max(edge_id.get());
        }
    }
    for (&lane_id, lane) in &project.automation_lanes {
        max_id = max_id.max(lane_id.get());
        for &point_id in lane.points.keys() {
            max_id = max_id.max(point_id.get());
        }
    }
    for &modulator_id in project.modulators.keys() {
        max_id = max_id.max(modulator_id.get());
    }
    for &route_id in project.modulation_routes.keys() {
        max_id = max_id.max(route_id.get());
    }
    max_id
}

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::modular_patch_graph::codec::fnv1a_64;
use crate::modular_patch_graph::macros::{MacroError, validate_macro_bank};
use crate::modular_patch_graph::model::{
    CableId, MODULAR_PATCH_SCHEMA_VERSION_V1, ModularPatch, ModuleId, PortDirection,
    RackLayoutConstraints, RackLayoutError, validate_rack_layout,
};

#[derive(Debug, Clone, PartialEq, Error)]
pub enum PatchGraphError {
    #[error("unsupported schema_version {found}, expected {expected}")]
    UnsupportedSchemaVersion { found: u32, expected: u32 },
    #[error("module map key {map_key:?} does not match instance id {instance_id:?}")]
    ModuleIdMismatch {
        map_key: ModuleId,
        instance_id: ModuleId,
    },
    #[error("module {module_id:?} has empty module_type")]
    EmptyModuleType { module_id: ModuleId },
    #[error("module {module_id:?} port key {map_key} does not match port spec id {spec_id}")]
    PortIdMismatch {
        module_id: ModuleId,
        map_key: String,
        spec_id: String,
    },
    #[error("module {module_id:?} port {port_id} has non-finite default_value")]
    NonFinitePortDefault {
        module_id: ModuleId,
        port_id: String,
    },
    #[error("module {module_id:?} param {param_key} has non-finite value")]
    NonFiniteParamValue {
        module_id: ModuleId,
        param_key: String,
    },
    #[error("cable map key {map_key:?} does not match cable id {cable_id:?}")]
    CableIdMismatch { map_key: CableId, cable_id: CableId },
    #[error("cable {cable_id:?} references missing source module {module_id:?}")]
    MissingSourceModule {
        cable_id: CableId,
        module_id: ModuleId,
    },
    #[error("cable {cable_id:?} references missing target module {module_id:?}")]
    MissingTargetModule {
        cable_id: CableId,
        module_id: ModuleId,
    },
    #[error("cable {cable_id:?} references missing source port {port_id} on {module_id:?}")]
    MissingSourcePort {
        cable_id: CableId,
        module_id: ModuleId,
        port_id: String,
    },
    #[error("cable {cable_id:?} references missing target port {port_id} on {module_id:?}")]
    MissingTargetPort {
        cable_id: CableId,
        module_id: ModuleId,
        port_id: String,
    },
    #[error("cable {cable_id:?} source port {port_id} on {module_id:?} is not an output port")]
    InvalidSourcePortDirection {
        cable_id: CableId,
        module_id: ModuleId,
        port_id: String,
    },
    #[error("cable {cable_id:?} target port {port_id} on {module_id:?} is not an input port")]
    InvalidTargetPortDirection {
        cable_id: CableId,
        module_id: ModuleId,
        port_id: String,
    },
    #[error("cable {cable_id:?} has non-finite attenuverter")]
    NonFiniteCableAttenuverter { cable_id: CableId },
    #[error("rack layout invalid: {0}")]
    RackLayout(#[from] RackLayoutError),
    #[error("macro configuration invalid: {0}")]
    Macro(#[from] MacroError),
    #[error("topological sort failed after feedback cycle breaking")]
    CycleBreakInvariantViolated,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CompiledCable {
    pub cable_id: CableId,
    pub source_module: ModuleId,
    pub source_port: String,
    pub target_module: ModuleId,
    pub target_port: String,
    pub attenuverter: f32,
    pub feedback_delay_edge: bool,
    pub explicit_feedback_delay: bool,
    pub muted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeedbackDomainSegment {
    pub domain_index: usize,
    pub modules: Vec<ModuleId>,
    pub feedback_cables: Vec<CableId>,
    pub requires_single_sample_eval: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExecutionStage {
    AcyclicBlock {
        modules: Vec<ModuleId>,
    },
    FeedbackSingleSample {
        domain_index: usize,
        modules: Vec<ModuleId>,
        feedback_cables: Vec<CableId>,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CompiledPatchPlan {
    pub schema_version: u32,
    pub execution_order: Vec<ModuleId>,
    pub cables: Vec<CompiledCable>,
    pub feedback_delay_cables: Vec<CableId>,
    pub feedback_domains: Vec<FeedbackDomainSegment>,
    pub stages: Vec<ExecutionStage>,
    pub plan_checksum_fnv1a: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DfsColor {
    White,
    Gray,
    Black,
}

pub fn compile_patch_plan(patch: &ModularPatch) -> Result<CompiledPatchPlan, PatchGraphError> {
    compile_patch_plan_with_constraints(patch, RackLayoutConstraints::default())
}

pub fn compile_patch_plan_with_constraints(
    patch: &ModularPatch,
    constraints: RackLayoutConstraints,
) -> Result<CompiledPatchPlan, PatchGraphError> {
    validate_patch_graph(patch, constraints)?;

    let mut feedback_edges = BTreeSet::new();
    for (&cable_id, cable) in &patch.cables {
        if cable.explicit_feedback_delay || cable.source_module == cable.target_module {
            feedback_edges.insert(cable_id);
        }
    }

    while let Some(edge_to_break) = find_deterministic_cycle_break_edge(patch, &feedback_edges) {
        feedback_edges.insert(edge_to_break);
    }

    let execution_order = kahn_topological_sort(patch, &feedback_edges)?;
    let order_index: BTreeMap<ModuleId, usize> = execution_order
        .iter()
        .enumerate()
        .map(|(idx, &id)| (id, idx))
        .collect();

    let mut compiled_cables = Vec::with_capacity(patch.cables.len());
    for (&cable_id, cable) in &patch.cables {
        compiled_cables.push(CompiledCable {
            cable_id,
            source_module: cable.source_module,
            source_port: cable.source_port.clone(),
            target_module: cable.target_module,
            target_port: cable.target_port.clone(),
            attenuverter: cable.attenuverter,
            feedback_delay_edge: feedback_edges.contains(&cable_id),
            explicit_feedback_delay: cable.explicit_feedback_delay,
            muted: cable.muted,
        });
    }

    let feedback_delay_cables: Vec<CableId> = feedback_edges.iter().copied().collect();
    let (feedback_domains, stages) =
        build_feedback_domains_and_stages(patch, &execution_order, &order_index, &feedback_edges);

    let plan_checksum_fnv1a = compute_plan_checksum(
        patch.schema_version,
        &execution_order,
        &compiled_cables,
        &feedback_domains,
    );

    Ok(CompiledPatchPlan {
        schema_version: patch.schema_version,
        execution_order,
        cables: compiled_cables,
        feedback_delay_cables,
        feedback_domains,
        stages,
        plan_checksum_fnv1a,
    })
}

fn validate_patch_graph(
    patch: &ModularPatch,
    constraints: RackLayoutConstraints,
) -> Result<(), PatchGraphError> {
    if patch.schema_version != MODULAR_PATCH_SCHEMA_VERSION_V1 {
        return Err(PatchGraphError::UnsupportedSchemaVersion {
            found: patch.schema_version,
            expected: MODULAR_PATCH_SCHEMA_VERSION_V1,
        });
    }

    for (&map_key, module) in &patch.modules {
        if map_key != module.id {
            return Err(PatchGraphError::ModuleIdMismatch {
                map_key,
                instance_id: module.id,
            });
        }
        if module.module_type.trim().is_empty() {
            return Err(PatchGraphError::EmptyModuleType {
                module_id: module.id,
            });
        }
        for (port_key, port) in &module.ports {
            if port_key != &port.id {
                return Err(PatchGraphError::PortIdMismatch {
                    module_id: module.id,
                    map_key: port_key.clone(),
                    spec_id: port.id.clone(),
                });
            }
            if !port.default_value.is_finite() {
                return Err(PatchGraphError::NonFinitePortDefault {
                    module_id: module.id,
                    port_id: port.id.clone(),
                });
            }
        }
        for (param_key, &value) in &module.params {
            if !value.is_finite() {
                return Err(PatchGraphError::NonFiniteParamValue {
                    module_id: module.id,
                    param_key: param_key.clone(),
                });
            }
        }
    }

    validate_rack_layout(&patch.modules, constraints)?;

    for (&map_key, cable) in &patch.cables {
        if map_key != cable.id {
            return Err(PatchGraphError::CableIdMismatch {
                map_key,
                cable_id: cable.id,
            });
        }
        if !cable.attenuverter.is_finite() {
            return Err(PatchGraphError::NonFiniteCableAttenuverter { cable_id: cable.id });
        }
        let Some(src_mod) = patch.modules.get(&cable.source_module) else {
            return Err(PatchGraphError::MissingSourceModule {
                cable_id: cable.id,
                module_id: cable.source_module,
            });
        };
        let Some(src_port) = src_mod.ports.get(&cable.source_port) else {
            return Err(PatchGraphError::MissingSourcePort {
                cable_id: cable.id,
                module_id: cable.source_module,
                port_id: cable.source_port.clone(),
            });
        };
        if src_port.direction != PortDirection::Output {
            return Err(PatchGraphError::InvalidSourcePortDirection {
                cable_id: cable.id,
                module_id: cable.source_module,
                port_id: cable.source_port.clone(),
            });
        }

        let Some(dst_mod) = patch.modules.get(&cable.target_module) else {
            return Err(PatchGraphError::MissingTargetModule {
                cable_id: cable.id,
                module_id: cable.target_module,
            });
        };
        let Some(dst_port) = dst_mod.ports.get(&cable.target_port) else {
            return Err(PatchGraphError::MissingTargetPort {
                cable_id: cable.id,
                module_id: cable.target_module,
                port_id: cable.target_port.clone(),
            });
        };
        if dst_port.direction != PortDirection::Input {
            return Err(PatchGraphError::InvalidTargetPortDirection {
                cable_id: cable.id,
                module_id: cable.target_module,
                port_id: cable.target_port.clone(),
            });
        }
    }

    validate_macro_bank(&patch.macros, Some(&patch.modules))?;

    Ok(())
}

fn find_deterministic_cycle_break_edge(
    patch: &ModularPatch,
    feedback_edges: &BTreeSet<CableId>,
) -> Option<CableId> {
    let mut adjacency: BTreeMap<ModuleId, Vec<(ModuleId, CableId)>> = BTreeMap::new();
    for &module_id in patch.modules.keys() {
        adjacency.insert(module_id, Vec::new());
    }
    for (&cable_id, cable) in &patch.cables {
        if feedback_edges.contains(&cable_id) {
            continue;
        }
        if let Some(edges) = adjacency.get_mut(&cable.source_module) {
            edges.push((cable.target_module, cable_id));
        }
    }
    for edges in adjacency.values_mut() {
        edges.sort_by_key(|&(target, cable_id)| (target, cable_id));
    }

    let mut colors: BTreeMap<ModuleId, DfsColor> = patch
        .modules
        .keys()
        .map(|&id| (id, DfsColor::White))
        .collect();
    let mut stack: Vec<(ModuleId, Option<CableId>)> = Vec::new();

    for &start_node in patch.modules.keys() {
        if colors.get(&start_node) != Some(&DfsColor::White) {
            continue;
        }
        if let Some(broken) = dfs_detect_cycle(start_node, &adjacency, &mut colors, &mut stack) {
            return Some(broken);
        }
    }

    None
}

fn dfs_detect_cycle(
    node: ModuleId,
    adjacency: &BTreeMap<ModuleId, Vec<(ModuleId, CableId)>>,
    colors: &mut BTreeMap<ModuleId, DfsColor>,
    stack: &mut Vec<(ModuleId, Option<CableId>)>,
) -> Option<CableId> {
    colors.insert(node, DfsColor::Gray);
    stack.push((node, None));

    if let Some(edges) = adjacency.get(&node) {
        for &(target, cable_id) in edges {
            if let Some(last) = stack.last_mut() {
                last.1 = Some(cable_id);
            }
            match colors.get(&target).copied().unwrap_or(DfsColor::White) {
                DfsColor::White => {
                    if let Some(broken) = dfs_detect_cycle(target, adjacency, colors, stack) {
                        return Some(broken);
                    }
                }
                DfsColor::Gray => {
                    let mut cycle_max = cable_id;
                    let mut in_cycle = false;
                    for &(stack_node, outgoing_edge) in stack.iter() {
                        if stack_node == target {
                            in_cycle = true;
                        }
                        if in_cycle
                            && let Some(edge_id) = outgoing_edge
                            && edge_id > cycle_max
                        {
                            cycle_max = edge_id;
                        }
                    }
                    return Some(cycle_max);
                }
                DfsColor::Black => {}
            }
        }
    }

    stack.pop();
    colors.insert(node, DfsColor::Black);
    None
}

fn kahn_topological_sort(
    patch: &ModularPatch,
    feedback_edges: &BTreeSet<CableId>,
) -> Result<Vec<ModuleId>, PatchGraphError> {
    let mut in_degree: BTreeMap<ModuleId, usize> = BTreeMap::new();
    let mut adjacency: BTreeMap<ModuleId, Vec<(ModuleId, CableId)>> = BTreeMap::new();

    for &module_id in patch.modules.keys() {
        in_degree.insert(module_id, 0);
        adjacency.insert(module_id, Vec::new());
    }

    for (&cable_id, cable) in &patch.cables {
        if feedback_edges.contains(&cable_id) {
            continue;
        }
        if let Some(edges) = adjacency.get_mut(&cable.source_module) {
            edges.push((cable.target_module, cable_id));
        }
        if let Some(deg) = in_degree.get_mut(&cable.target_module) {
            *deg += 1;
        }
    }

    for edges in adjacency.values_mut() {
        edges.sort_by_key(|&(target, cable_id)| (target, cable_id));
    }

    let mut ready: BTreeSet<ModuleId> = BTreeSet::new();
    for (&module_id, &deg) in &in_degree {
        if deg == 0 {
            ready.insert(module_id);
        }
    }

    let mut order = Vec::with_capacity(patch.modules.len());
    while let Some(current) = ready.pop_first() {
        order.push(current);
        if let Some(edges) = adjacency.get(&current) {
            for &(target, _cable_id) in edges {
                if let Some(deg) = in_degree.get_mut(&target)
                    && *deg > 0
                {
                    *deg -= 1;
                    if *deg == 0 {
                        ready.insert(target);
                    }
                }
            }
        }
    }

    if order.len() != patch.modules.len() {
        return Err(PatchGraphError::CycleBreakInvariantViolated);
    }

    Ok(order)
}

fn build_feedback_domains_and_stages(
    patch: &ModularPatch,
    execution_order: &[ModuleId],
    order_index: &BTreeMap<ModuleId, usize>,
    feedback_edges: &BTreeSet<CableId>,
) -> (Vec<FeedbackDomainSegment>, Vec<ExecutionStage>) {
    let mut full_adj: BTreeMap<ModuleId, Vec<ModuleId>> = BTreeMap::new();
    for &module_id in patch.modules.keys() {
        full_adj.insert(module_id, Vec::new());
    }
    for cable in patch.cables.values() {
        if let Some(edges) = full_adj.get_mut(&cable.source_module) {
            edges.push(cable.target_module);
        }
    }
    for edges in full_adj.values_mut() {
        edges.sort();
        edges.dedup();
    }

    let sccs = tarjan_scc(patch.modules.keys().copied(), &full_adj);
    let mut domains: Vec<FeedbackDomainSegment> = Vec::new();
    let mut module_to_domain: BTreeMap<ModuleId, usize> = BTreeMap::new();

    let mut raw_domains: Vec<(usize, Vec<ModuleId>, Vec<CableId>)> = Vec::new();
    for mut scc in sccs {
        scc.sort_by_key(|id| order_index.get(id).copied().unwrap_or(usize::MAX));
        let scc_set: BTreeSet<ModuleId> = scc.iter().copied().collect();
        let mut internal_feedback = Vec::new();
        for &cable_id in feedback_edges {
            if let Some(cable) = patch.cables.get(&cable_id)
                && scc_set.contains(&cable.source_module)
                && scc_set.contains(&cable.target_module)
            {
                internal_feedback.push(cable_id);
            }
        }
        let has_cycle = scc.len() > 1 || !internal_feedback.is_empty();
        if has_cycle {
            let min_order = scc
                .first()
                .and_then(|id| order_index.get(id).copied())
                .unwrap_or(usize::MAX);
            raw_domains.push((min_order, scc, internal_feedback));
        }
    }

    raw_domains.sort_by_key(|(min_order, modules, _)| {
        (*min_order, modules.first().copied().unwrap_or(ModuleId(0)))
    });

    for (domain_index, (_, modules, feedback_cables)) in raw_domains.into_iter().enumerate() {
        for &module_id in &modules {
            module_to_domain.insert(module_id, domain_index);
        }
        domains.push(FeedbackDomainSegment {
            domain_index,
            modules,
            feedback_cables,
            requires_single_sample_eval: true,
        });
    }

    let mut stages: Vec<ExecutionStage> = Vec::new();
    let mut emitted_domains: BTreeSet<usize> = BTreeSet::new();
    let mut pending_acyclic: Vec<ModuleId> = Vec::new();

    for &module_id in execution_order {
        if let Some(&domain_idx) = module_to_domain.get(&module_id) {
            if !pending_acyclic.is_empty() {
                stages.push(ExecutionStage::AcyclicBlock {
                    modules: std::mem::take(&mut pending_acyclic),
                });
            }
            if emitted_domains.insert(domain_idx)
                && let Some(domain) = domains.get(domain_idx)
            {
                stages.push(ExecutionStage::FeedbackSingleSample {
                    domain_index: domain.domain_index,
                    modules: domain.modules.clone(),
                    feedback_cables: domain.feedback_cables.clone(),
                });
            }
        } else {
            pending_acyclic.push(module_id);
        }
    }

    if !pending_acyclic.is_empty() {
        stages.push(ExecutionStage::AcyclicBlock {
            modules: pending_acyclic,
        });
    }

    (domains, stages)
}

struct TarjanState {
    next_index: usize,
    indices: BTreeMap<ModuleId, usize>,
    lowlinks: BTreeMap<ModuleId, usize>,
    stack: Vec<ModuleId>,
    on_stack: BTreeSet<ModuleId>,
    sccs: Vec<Vec<ModuleId>>,
}

fn tarjan_scc(
    nodes: impl Iterator<Item = ModuleId>,
    adjacency: &BTreeMap<ModuleId, Vec<ModuleId>>,
) -> Vec<Vec<ModuleId>> {
    let mut state = TarjanState {
        next_index: 0,
        indices: BTreeMap::new(),
        lowlinks: BTreeMap::new(),
        stack: Vec::new(),
        on_stack: BTreeSet::new(),
        sccs: Vec::new(),
    };

    for node in nodes {
        if !state.indices.contains_key(&node) {
            tarjan_strongconnect(node, adjacency, &mut state);
        }
    }

    state.sccs
}

fn tarjan_strongconnect(
    node: ModuleId,
    adjacency: &BTreeMap<ModuleId, Vec<ModuleId>>,
    state: &mut TarjanState,
) {
    let idx = state.next_index;
    state.next_index += 1;
    state.indices.insert(node, idx);
    state.lowlinks.insert(node, idx);
    state.stack.push(node);
    state.on_stack.insert(node);

    if let Some(neighbors) = adjacency.get(&node) {
        for &neighbor in neighbors {
            if !state.indices.contains_key(&neighbor) {
                tarjan_strongconnect(neighbor, adjacency, state);
                let n_low = state.lowlinks.get(&neighbor).copied().unwrap_or(usize::MAX);
                if let Some(v_low) = state.lowlinks.get_mut(&node)
                    && n_low < *v_low
                {
                    *v_low = n_low;
                }
            } else if state.on_stack.contains(&neighbor) {
                let n_idx = state.indices.get(&neighbor).copied().unwrap_or(usize::MAX);
                if let Some(v_low) = state.lowlinks.get_mut(&node)
                    && n_idx < *v_low
                {
                    *v_low = n_idx;
                }
            }
        }
    }

    let is_root = state.lowlinks.get(&node) == state.indices.get(&node);
    if is_root {
        let mut component = Vec::new();
        while let Some(member) = state.stack.pop() {
            state.on_stack.remove(&member);
            component.push(member);
            if member == node {
                break;
            }
        }
        state.sccs.push(component);
    }
}

fn compute_plan_checksum(
    schema_version: u32,
    execution_order: &[ModuleId],
    cables: &[CompiledCable],
    domains: &[FeedbackDomainSegment],
) -> u64 {
    let mut buf = Vec::new();
    buf.extend_from_slice(&schema_version.to_le_bytes());
    buf.extend_from_slice(&(execution_order.len() as u64).to_le_bytes());
    for id in execution_order {
        buf.extend_from_slice(&id.0.to_le_bytes());
    }
    buf.extend_from_slice(&(cables.len() as u64).to_le_bytes());
    for cable in cables {
        buf.extend_from_slice(&cable.cable_id.0.to_le_bytes());
        buf.extend_from_slice(&cable.source_module.0.to_le_bytes());
        buf.extend_from_slice(cable.source_port.as_bytes());
        buf.push(0);
        buf.extend_from_slice(&cable.target_module.0.to_le_bytes());
        buf.extend_from_slice(cable.target_port.as_bytes());
        buf.push(0);
        let att = if cable.attenuverter == 0.0 {
            0.0_f32
        } else {
            cable.attenuverter
        };
        buf.extend_from_slice(&att.to_bits().to_le_bytes());
        buf.push(u8::from(cable.feedback_delay_edge));
        buf.push(u8::from(cable.explicit_feedback_delay));
        buf.push(u8::from(cable.muted));
    }
    buf.extend_from_slice(&(domains.len() as u64).to_le_bytes());
    for domain in domains {
        buf.extend_from_slice(&(domain.domain_index as u64).to_le_bytes());
        buf.extend_from_slice(&(domain.modules.len() as u64).to_le_bytes());
        for id in &domain.modules {
            buf.extend_from_slice(&id.0.to_le_bytes());
        }
        buf.extend_from_slice(&(domain.feedback_cables.len() as u64).to_le_bytes());
        for cid in &domain.feedback_cables {
            buf.extend_from_slice(&cid.0.to_le_bytes());
        }
    }
    fnv1a_64(&buf)
}

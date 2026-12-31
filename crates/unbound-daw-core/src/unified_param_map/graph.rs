use super::types::{
    CycleDetectionResult, MAX_BINDINGS_PER_MACRO, MacroDependencyEdge, MacroNodeId,
    ParamSourceKind, TRACK_MACRO_SLOT_COUNT, UnifiedParamBinding, UnifiedParamMapError,
};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub fn detect_macro_cycles(edges: &[MacroDependencyEdge]) -> CycleDetectionResult {
    let mut nodes: BTreeSet<MacroNodeId> = BTreeSet::new();
    let mut adjacency: BTreeMap<MacroNodeId, Vec<MacroNodeId>> = BTreeMap::new();
    let mut indegree: BTreeMap<MacroNodeId, usize> = BTreeMap::new();

    let mut unique_edges: BTreeSet<MacroDependencyEdge> = BTreeSet::new();
    for edge in edges {
        unique_edges.insert(*edge);
    }

    for edge in &unique_edges {
        nodes.insert(edge.from);
        nodes.insert(edge.to);
        indegree.entry(edge.from).or_insert(0);
        *indegree.entry(edge.to).or_insert(0) += 1;
        adjacency.entry(edge.from).or_default().push(edge.to);
    }

    let mut queue: VecDeque<MacroNodeId> = VecDeque::new();
    for node in &nodes {
        let deg = match indegree.get(node) {
            Some(&value) => value,
            None => 0,
        };
        if deg == 0 {
            queue.push_back(*node);
        }
    }

    let mut topo_order: Vec<MacroNodeId> = Vec::with_capacity(nodes.len());
    while let Some(current) = queue.pop_front() {
        topo_order.push(current);
        if let Some(neighbors) = adjacency.get(&current) {
            for next in neighbors {
                if let Some(deg) = indegree.get_mut(next) {
                    if *deg > 0 {
                        *deg -= 1;
                    }
                    if *deg == 0 {
                        queue.push_back(*next);
                    }
                }
            }
        }
    }

    if topo_order.len() == nodes.len() {
        CycleDetectionResult {
            has_cycle: false,
            cycle_nodes: Vec::new(),
            topo_order,
        }
    } else {
        let mut cycle_nodes = Vec::new();
        for node in &nodes {
            let deg = match indegree.get(node) {
                Some(&value) => value,
                None => 0,
            };
            if deg > 0 {
                cycle_nodes.push(*node);
            }
        }
        CycleDetectionResult {
            has_cycle: true,
            cycle_nodes,
            topo_order,
        }
    }
}

pub fn validate_macro_dependency_graph(
    edges: &[MacroDependencyEdge],
) -> Result<Vec<MacroNodeId>, UnifiedParamMapError> {
    let result = detect_macro_cycles(edges);
    if result.has_cycle {
        Err(UnifiedParamMapError::CycleDetected {
            nodes: result.cycle_nodes,
        })
    } else {
        Ok(result.topo_order)
    }
}

pub fn validate_macro_slot_capacity(
    bindings: &BTreeMap<u32, UnifiedParamBinding>,
) -> Result<(), UnifiedParamMapError> {
    let mut counts: BTreeMap<MacroNodeId, usize> = BTreeMap::new();
    for binding in bindings.values() {
        if let ParamSourceKind::MacroKnob {
            track_id,
            slot_index,
        } = binding.source
        {
            if usize::from(slot_index) >= TRACK_MACRO_SLOT_COUNT {
                return Err(UnifiedParamMapError::MacroSlotOutOfBounds { slot_index });
            }
            let node = MacroNodeId {
                track_id,
                slot_index,
            };
            let entry = counts.entry(node).or_insert(0);
            *entry += 1;
            if *entry > MAX_BINDINGS_PER_MACRO {
                return Err(UnifiedParamMapError::TooManyMacroBindings {
                    track_id,
                    slot_index,
                    count: *entry,
                    limit: MAX_BINDINGS_PER_MACRO,
                });
            }
        }
    }
    Ok(())
}

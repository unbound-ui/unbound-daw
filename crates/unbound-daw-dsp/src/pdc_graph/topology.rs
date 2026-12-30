use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::delay_line_f64::StereoDelayLineF64;
use super::{PdcGraphError, StereoSlice, StereoSliceMut};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct PdcNodeId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct PdcEdgeId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum PdcNodeKind {
    Track,
    GroupBus,
    AuxBus,
    MasterBus,
    LookaheadProcessor,
    OversampledProcessor,
    SidechainProcessor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum PdcEdgeKind {
    MainRoute,
    PreFaderSend,
    PostFaderSend,
    ParallelDry,
    ParallelWet,
    SidechainKey,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PdcNodeSpec {
    pub id: PdcNodeId,
    pub kind: PdcNodeKind,
    pub pre_fader_latency_samples: usize,
    pub post_fader_latency_samples: usize,
}

impl PdcNodeSpec {
    pub const fn new(id: PdcNodeId, kind: PdcNodeKind, total_latency_samples: usize) -> Self {
        Self {
            id,
            kind,
            pre_fader_latency_samples: 0,
            post_fader_latency_samples: total_latency_samples,
        }
    }

    pub const fn with_split_latency(
        id: PdcNodeId,
        kind: PdcNodeKind,
        pre_fader_latency_samples: usize,
        post_fader_latency_samples: usize,
    ) -> Self {
        Self {
            id,
            kind,
            pre_fader_latency_samples,
            post_fader_latency_samples,
        }
    }

    pub fn total_latency_samples(&self) -> Result<usize, PdcGraphError> {
        self.pre_fader_latency_samples
            .checked_add(self.post_fader_latency_samples)
            .ok_or(PdcGraphError::CapacityOverflow)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PdcEdgeSpec {
    pub id: PdcEdgeId,
    pub from: PdcNodeId,
    pub to: PdcNodeId,
    pub kind: PdcEdgeKind,
    pub gain_linear: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PdcGraphSpec {
    pub nodes: Vec<PdcNodeSpec>,
    pub edges: Vec<PdcEdgeSpec>,
    pub max_compensation_samples: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SolvedNodeTiming {
    pub node_id: PdcNodeId,
    pub kind: PdcNodeKind,
    pub input_arrival_latency_samples: usize,
    pub pre_fader_latency_samples: usize,
    pub post_fader_latency_samples: usize,
    pub output_latency_samples: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SolvedEdgeCompensation {
    pub edge_id: PdcEdgeId,
    pub from: PdcNodeId,
    pub to: PdcNodeId,
    pub kind: PdcEdgeKind,
    pub source_latency_samples: usize,
    pub target_arrival_latency_samples: usize,
    pub compensation_samples: usize,
    pub gain_linear: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SolvedPdcPlan {
    pub topo_order: Vec<PdcNodeId>,
    pub node_timings: BTreeMap<PdcNodeId, SolvedNodeTiming>,
    pub edge_compensations: BTreeMap<PdcEdgeId, SolvedEdgeCompensation>,
    pub total_graph_latency_samples: usize,
    pub max_edge_compensation_samples: usize,
}

impl SolvedPdcPlan {
    pub fn solve(spec: &PdcGraphSpec) -> Result<Self, PdcGraphError> {
        let mut node_map: BTreeMap<PdcNodeId, &PdcNodeSpec> = BTreeMap::new();
        for node in &spec.nodes {
            if node_map.insert(node.id, node).is_some() {
                return Err(PdcGraphError::DuplicateNodeId { node_id: node.id });
            }
            let _ = node.total_latency_samples()?;
        }

        let mut seen_edges: BTreeSet<PdcEdgeId> = BTreeSet::new();
        let mut indegree: BTreeMap<PdcNodeId, usize> = BTreeMap::new();
        let mut outgoing: BTreeMap<PdcNodeId, Vec<&PdcEdgeSpec>> = BTreeMap::new();
        let mut incoming: BTreeMap<PdcNodeId, Vec<&PdcEdgeSpec>> = BTreeMap::new();

        for &node_id in node_map.keys() {
            indegree.insert(node_id, 0);
            outgoing.insert(node_id, Vec::new());
            incoming.insert(node_id, Vec::new());
        }

        for edge in &spec.edges {
            if !seen_edges.insert(edge.id) {
                return Err(PdcGraphError::DuplicateEdgeId { edge_id: edge.id });
            }
            if !edge.gain_linear.is_finite() {
                return Err(PdcGraphError::InvalidGain {
                    value: edge.gain_linear,
                });
            }
            if !node_map.contains_key(&edge.from) {
                return Err(PdcGraphError::UnknownNodeId { node_id: edge.from });
            }
            if !node_map.contains_key(&edge.to) {
                return Err(PdcGraphError::UnknownNodeId { node_id: edge.to });
            }
            if edge.from == edge.to {
                return Err(PdcGraphError::CycleDetected {
                    nodes: vec![edge.from],
                });
            }
            if let Some(list) = outgoing.get_mut(&edge.from) {
                list.push(edge);
            }
            if let Some(list) = incoming.get_mut(&edge.to) {
                list.push(edge);
            }
            if let Some(deg) = indegree.get_mut(&edge.to) {
                *deg += 1;
            }
        }

        let mut ready: BTreeSet<PdcNodeId> = BTreeSet::new();
        for (&node_id, &deg) in &indegree {
            if deg == 0 {
                ready.insert(node_id);
            }
        }

        let mut topo_order = Vec::with_capacity(node_map.len());
        while let Some(node_id) = ready.pop_first() {
            topo_order.push(node_id);
            if let Some(edges) = outgoing.get(&node_id) {
                for edge in edges {
                    if let Some(deg) = indegree.get_mut(&edge.to) {
                        *deg -= 1;
                        if *deg == 0 {
                            ready.insert(edge.to);
                        }
                    }
                }
            }
        }

        if topo_order.len() != node_map.len() {
            let cycle_nodes: Vec<PdcNodeId> = indegree
                .iter()
                .filter_map(|(&id, &deg)| if deg > 0 { Some(id) } else { None })
                .collect();
            return Err(PdcGraphError::CycleDetected { nodes: cycle_nodes });
        }

        let mut node_timings: BTreeMap<PdcNodeId, SolvedNodeTiming> = BTreeMap::new();
        let mut edge_compensations: BTreeMap<PdcEdgeId, SolvedEdgeCompensation> = BTreeMap::new();
        let mut total_graph_latency_samples = 0_usize;
        let mut max_edge_compensation_samples = 0_usize;

        for &node_id in &topo_order {
            let node = node_map
                .get(&node_id)
                .copied()
                .ok_or(PdcGraphError::UnknownNodeId { node_id })?;
            let in_edges = incoming.get(&node_id).map(Vec::as_slice).unwrap_or(&[]);

            let mut target_arrival = 0_usize;
            for edge in in_edges {
                let src_timing = node_timings
                    .get(&edge.from)
                    .ok_or(PdcGraphError::UnknownNodeId { node_id: edge.from })?;
                let src_latency = edge_source_latency(src_timing, edge.kind)?;
                if src_latency > target_arrival {
                    target_arrival = src_latency;
                }
            }

            for edge in in_edges {
                let src_timing = node_timings
                    .get(&edge.from)
                    .ok_or(PdcGraphError::UnknownNodeId { node_id: edge.from })?;
                let src_latency = edge_source_latency(src_timing, edge.kind)?;
                let compensation = target_arrival.saturating_sub(src_latency);
                if compensation > spec.max_compensation_samples {
                    return Err(PdcGraphError::CompensationLimitExceeded {
                        edge_id: edge.id,
                        required: compensation,
                        limit: spec.max_compensation_samples,
                    });
                }
                if compensation > max_edge_compensation_samples {
                    max_edge_compensation_samples = compensation;
                }
                edge_compensations.insert(
                    edge.id,
                    SolvedEdgeCompensation {
                        edge_id: edge.id,
                        from: edge.from,
                        to: edge.to,
                        kind: edge.kind,
                        source_latency_samples: src_latency,
                        target_arrival_latency_samples: target_arrival,
                        compensation_samples: compensation,
                        gain_linear: edge.gain_linear,
                    },
                );
            }

            let total_node_latency = node.total_latency_samples()?;
            let output_latency = target_arrival
                .checked_add(total_node_latency)
                .ok_or(PdcGraphError::CapacityOverflow)?;
            if output_latency > total_graph_latency_samples {
                total_graph_latency_samples = output_latency;
            }

            node_timings.insert(
                node_id,
                SolvedNodeTiming {
                    node_id,
                    kind: node.kind,
                    input_arrival_latency_samples: target_arrival,
                    pre_fader_latency_samples: node.pre_fader_latency_samples,
                    post_fader_latency_samples: node.post_fader_latency_samples,
                    output_latency_samples: output_latency,
                },
            );
        }

        Ok(Self {
            topo_order,
            node_timings,
            edge_compensations,
            total_graph_latency_samples,
            max_edge_compensation_samples,
        })
    }

    pub fn node_timing(&self, node_id: PdcNodeId) -> Option<SolvedNodeTiming> {
        self.node_timings.get(&node_id).copied()
    }

    pub fn edge_compensation(&self, edge_id: PdcEdgeId) -> Option<SolvedEdgeCompensation> {
        self.edge_compensations.get(&edge_id).copied()
    }
}

fn edge_source_latency(
    src_timing: &SolvedNodeTiming,
    kind: PdcEdgeKind,
) -> Result<usize, PdcGraphError> {
    match kind {
        PdcEdgeKind::PreFaderSend => src_timing
            .input_arrival_latency_samples
            .checked_add(src_timing.pre_fader_latency_samples)
            .ok_or(PdcGraphError::CapacityOverflow),
        PdcEdgeKind::MainRoute
        | PdcEdgeKind::PostFaderSend
        | PdcEdgeKind::ParallelDry
        | PdcEdgeKind::ParallelWet
        | PdcEdgeKind::SidechainKey => Ok(src_timing.output_latency_samples),
    }
}

#[derive(Debug, Clone)]
struct RuntimeEdge {
    from_slot: usize,
    kind: PdcEdgeKind,
    gain_linear: f64,
    delay: StereoDelayLineF64,
}

#[derive(Debug, Clone)]
struct RuntimeNode {
    node_id: PdcNodeId,
    incoming_edges: Vec<RuntimeEdge>,
    pre_delay: StereoDelayLineF64,
    post_delay: StereoDelayLineF64,
    external_in_l: Vec<f64>,
    external_in_r: Vec<f64>,
    main_in_l: Vec<f64>,
    main_in_r: Vec<f64>,
    key_in_l: Vec<f64>,
    key_in_r: Vec<f64>,
    pre_out_l: Vec<f64>,
    pre_out_r: Vec<f64>,
    out_l: Vec<f64>,
    out_r: Vec<f64>,
}

#[derive(Debug, Clone)]
pub struct PdcGraphRuntime {
    nodes: Vec<RuntimeNode>,
    node_slot_by_id: BTreeMap<PdcNodeId, usize>,
    scratch_l: Vec<f64>,
    scratch_r: Vec<f64>,
    max_block_size: usize,
}

impl PdcGraphRuntime {
    pub fn from_plan(plan: &SolvedPdcPlan, max_block_size: usize) -> Result<Self, PdcGraphError> {
        if max_block_size == 0 {
            return Err(PdcGraphError::InvalidBlockSize {
                max_block_size,
                actual: 0,
            });
        }

        let mut node_slot_by_id: BTreeMap<PdcNodeId, usize> = BTreeMap::new();
        for (slot, &node_id) in plan.topo_order.iter().enumerate() {
            node_slot_by_id.insert(node_id, slot);
        }

        let mut incoming_by_slot: Vec<Vec<SolvedEdgeCompensation>> =
            vec![Vec::new(); plan.topo_order.len()];
        for edge in plan.edge_compensations.values() {
            let dst_slot = *node_slot_by_id
                .get(&edge.to)
                .ok_or(PdcGraphError::UnknownNodeId { node_id: edge.to })?;
            if let Some(bucket) = incoming_by_slot.get_mut(dst_slot) {
                bucket.push(*edge);
            }
        }

        let mut nodes = Vec::with_capacity(plan.topo_order.len());
        for (slot, &node_id) in plan.topo_order.iter().enumerate() {
            let timing = plan
                .node_timings
                .get(&node_id)
                .ok_or(PdcGraphError::UnknownNodeId { node_id })?;

            let mut runtime_edges = Vec::new();
            if let Some(edges) = incoming_by_slot.get(slot) {
                runtime_edges.reserve(edges.len());
                for edge in edges {
                    let from_slot = *node_slot_by_id
                        .get(&edge.from)
                        .ok_or(PdcGraphError::UnknownNodeId { node_id: edge.from })?;
                    let delay = StereoDelayLineF64::new(
                        edge.compensation_samples,
                        max_block_size,
                        edge.compensation_samples,
                    )?;
                    runtime_edges.push(RuntimeEdge {
                        from_slot,
                        kind: edge.kind,
                        gain_linear: edge.gain_linear,
                        delay,
                    });
                }
            }

            let pre_delay = StereoDelayLineF64::new(
                timing.pre_fader_latency_samples,
                max_block_size,
                timing.pre_fader_latency_samples,
            )?;
            let post_delay = StereoDelayLineF64::new(
                timing.post_fader_latency_samples,
                max_block_size,
                timing.post_fader_latency_samples,
            )?;

            nodes.push(RuntimeNode {
                node_id,
                incoming_edges: runtime_edges,
                pre_delay,
                post_delay,
                external_in_l: vec![0.0; max_block_size],
                external_in_r: vec![0.0; max_block_size],
                main_in_l: vec![0.0; max_block_size],
                main_in_r: vec![0.0; max_block_size],
                key_in_l: vec![0.0; max_block_size],
                key_in_r: vec![0.0; max_block_size],
                pre_out_l: vec![0.0; max_block_size],
                pre_out_r: vec![0.0; max_block_size],
                out_l: vec![0.0; max_block_size],
                out_r: vec![0.0; max_block_size],
            });
        }

        Ok(Self {
            nodes,
            node_slot_by_id,
            scratch_l: vec![0.0; max_block_size],
            scratch_r: vec![0.0; max_block_size],
            max_block_size,
        })
    }

    pub fn node_slot(&self, node_id: PdcNodeId) -> Option<usize> {
        self.node_slot_by_id.get(&node_id).copied()
    }

    pub fn node_id_at(&self, slot: usize) -> Option<PdcNodeId> {
        self.nodes.get(slot).map(|node| node.node_id)
    }

    pub fn reset(&mut self) {
        for node in &mut self.nodes {
            for edge in &mut node.incoming_edges {
                edge.delay.reset();
            }
            node.pre_delay.reset();
            node.post_delay.reset();
            node.external_in_l.fill(0.0);
            node.external_in_r.fill(0.0);
            node.main_in_l.fill(0.0);
            node.main_in_r.fill(0.0);
            node.key_in_l.fill(0.0);
            node.key_in_r.fill(0.0);
            node.pre_out_l.fill(0.0);
            node.pre_out_r.fill(0.0);
            node.out_l.fill(0.0);
            node.out_r.fill(0.0);
        }
        self.scratch_l.fill(0.0);
        self.scratch_r.fill(0.0);
    }

    pub fn clear_external_inputs(&mut self, frames: usize) -> Result<(), PdcGraphError> {
        if frames > self.max_block_size {
            return Err(PdcGraphError::InvalidBlockSize {
                max_block_size: self.max_block_size,
                actual: frames,
            });
        }
        for node in &mut self.nodes {
            node.external_in_l[..frames].fill(0.0);
            node.external_in_r[..frames].fill(0.0);
        }
        Ok(())
    }

    pub fn write_external_input(
        &mut self,
        slot: usize,
        input: StereoSlice<'_>,
    ) -> Result<(), PdcGraphError> {
        let frames = input.left.len();
        if input.right.len() != frames {
            return Err(PdcGraphError::BufferLengthMismatch {
                expected: frames,
                actual: input.right.len(),
            });
        }
        if frames > self.max_block_size {
            return Err(PdcGraphError::InvalidBlockSize {
                max_block_size: self.max_block_size,
                actual: frames,
            });
        }
        let node = self
            .nodes
            .get_mut(slot)
            .ok_or(PdcGraphError::InvalidNodeSlot { slot })?;
        node.external_in_l[..frames].copy_from_slice(input.left);
        node.external_in_r[..frames].copy_from_slice(input.right);
        Ok(())
    }

    pub fn node_main_input(
        &self,
        slot: usize,
        frames: usize,
    ) -> Result<StereoSlice<'_>, PdcGraphError> {
        if frames > self.max_block_size {
            return Err(PdcGraphError::InvalidBlockSize {
                max_block_size: self.max_block_size,
                actual: frames,
            });
        }
        let node = self
            .nodes
            .get(slot)
            .ok_or(PdcGraphError::InvalidNodeSlot { slot })?;
        Ok(StereoSlice {
            left: &node.main_in_l[..frames],
            right: &node.main_in_r[..frames],
        })
    }

    pub fn node_sidechain_key_input(
        &self,
        slot: usize,
        frames: usize,
    ) -> Result<StereoSlice<'_>, PdcGraphError> {
        if frames > self.max_block_size {
            return Err(PdcGraphError::InvalidBlockSize {
                max_block_size: self.max_block_size,
                actual: frames,
            });
        }
        let node = self
            .nodes
            .get(slot)
            .ok_or(PdcGraphError::InvalidNodeSlot { slot })?;
        Ok(StereoSlice {
            left: &node.key_in_l[..frames],
            right: &node.key_in_r[..frames],
        })
    }

    pub fn node_output(
        &self,
        slot: usize,
        frames: usize,
    ) -> Result<StereoSlice<'_>, PdcGraphError> {
        if frames > self.max_block_size {
            return Err(PdcGraphError::InvalidBlockSize {
                max_block_size: self.max_block_size,
                actual: frames,
            });
        }
        let node = self
            .nodes
            .get(slot)
            .ok_or(PdcGraphError::InvalidNodeSlot { slot })?;
        Ok(StereoSlice {
            left: &node.out_l[..frames],
            right: &node.out_r[..frames],
        })
    }

    pub fn process_block(&mut self, frames: usize) -> Result<(), PdcGraphError> {
        if frames > self.max_block_size {
            return Err(PdcGraphError::InvalidBlockSize {
                max_block_size: self.max_block_size,
                actual: frames,
            });
        }
        if frames == 0 {
            return Ok(());
        }

        let node_count = self.nodes.len();
        for dst_slot in 0..node_count {
            let (prev_nodes, rest) = self.nodes.split_at_mut(dst_slot);
            let Some(dst_node) = rest.first_mut() else {
                continue;
            };

            dst_node.main_in_l[..frames].copy_from_slice(&dst_node.external_in_l[..frames]);
            dst_node.main_in_r[..frames].copy_from_slice(&dst_node.external_in_r[..frames]);
            dst_node.key_in_l[..frames].fill(0.0);
            dst_node.key_in_r[..frames].fill(0.0);

            for edge in &mut dst_node.incoming_edges {
                let Some(src_node) = prev_nodes.get(edge.from_slot) else {
                    return Err(PdcGraphError::InvalidNodeSlot {
                        slot: edge.from_slot,
                    });
                };
                let (src_l, src_r) = match edge.kind {
                    PdcEdgeKind::PreFaderSend => {
                        (&src_node.pre_out_l[..frames], &src_node.pre_out_r[..frames])
                    }
                    PdcEdgeKind::MainRoute
                    | PdcEdgeKind::PostFaderSend
                    | PdcEdgeKind::ParallelDry
                    | PdcEdgeKind::ParallelWet
                    | PdcEdgeKind::SidechainKey => {
                        (&src_node.out_l[..frames], &src_node.out_r[..frames])
                    }
                };
                edge.delay.process_block(
                    StereoSlice {
                        left: src_l,
                        right: src_r,
                    },
                    StereoSliceMut {
                        left: &mut self.scratch_l[..frames],
                        right: &mut self.scratch_r[..frames],
                    },
                )?;

                let gain = edge.gain_linear;
                match edge.kind {
                    PdcEdgeKind::SidechainKey => {
                        accumulate_scaled(
                            &mut dst_node.key_in_l[..frames],
                            &self.scratch_l[..frames],
                            gain,
                        );
                        accumulate_scaled(
                            &mut dst_node.key_in_r[..frames],
                            &self.scratch_r[..frames],
                            gain,
                        );
                    }
                    PdcEdgeKind::MainRoute
                    | PdcEdgeKind::PreFaderSend
                    | PdcEdgeKind::PostFaderSend
                    | PdcEdgeKind::ParallelDry
                    | PdcEdgeKind::ParallelWet => {
                        accumulate_scaled(
                            &mut dst_node.main_in_l[..frames],
                            &self.scratch_l[..frames],
                            gain,
                        );
                        accumulate_scaled(
                            &mut dst_node.main_in_r[..frames],
                            &self.scratch_r[..frames],
                            gain,
                        );
                    }
                }
            }

            dst_node.pre_delay.process_block(
                StereoSlice {
                    left: &dst_node.main_in_l[..frames],
                    right: &dst_node.main_in_r[..frames],
                },
                StereoSliceMut {
                    left: &mut dst_node.pre_out_l[..frames],
                    right: &mut dst_node.pre_out_r[..frames],
                },
            )?;
            dst_node.post_delay.process_block(
                StereoSlice {
                    left: &dst_node.pre_out_l[..frames],
                    right: &dst_node.pre_out_r[..frames],
                },
                StereoSliceMut {
                    left: &mut dst_node.out_l[..frames],
                    right: &mut dst_node.out_r[..frames],
                },
            )?;
        }

        Ok(())
    }
}

#[inline]
fn accumulate_scaled(dst: &mut [f64], src: &[f64], gain: f64) {
    for (out, &sample) in dst.iter_mut().zip(src.iter()) {
        *out += sample * gain;
    }
}

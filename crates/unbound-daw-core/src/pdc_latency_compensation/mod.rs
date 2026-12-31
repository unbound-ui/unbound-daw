#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

pub const DEFAULT_SAMPLE_RATE_HZ: u32 = 48_000;
pub const DEFAULT_MAX_LATENCY_SAMPLES: u64 = 480_000;
pub const MAX_GRAPH_NODES: usize = 4_096;
pub const MAX_GRAPH_EDGES: usize = 16_384;

const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PdcNodeKind {
    Source,
    Track,
    Plugin,
    Bus,
    Sidechain,
    Master,
    Output,
}

impl PdcNodeKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Source => "信号源",
            Self::Track => "音轨",
            Self::Plugin => "插件",
            Self::Bus => "母线",
            Self::Sidechain => "侧链",
            Self::Master => "主母线",
            Self::Output => "输出",
        }
    }

    fn code(self) -> u8 {
        match self {
            Self::Source => 1,
            Self::Track => 2,
            Self::Plugin => 3,
            Self::Bus => 4,
            Self::Sidechain => 5,
            Self::Master => 6,
            Self::Output => 7,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PdcEdgeKind {
    MainAudio,
    Send,
    Sidechain,
}

impl PdcEdgeKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MainAudio => "主音频",
            Self::Send => "发送",
            Self::Sidechain => "侧链",
        }
    }

    fn code(self) -> u8 {
        match self {
            Self::MainAudio => 1,
            Self::Send => 2,
            Self::Sidechain => 3,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdcNode {
    pub id: u64,
    pub name: String,
    pub kind: PdcNodeKind,
    pub intrinsic_latency_samples: u64,
    pub bypassed: bool,
}

impl PdcNode {
    pub fn new(
        id: u64,
        name: impl Into<String>,
        kind: PdcNodeKind,
        intrinsic_latency_samples: u64,
    ) -> Self {
        Self {
            id,
            name: name.into(),
            kind,
            intrinsic_latency_samples,
            bypassed: false,
        }
    }

    pub fn with_bypassed(mut self, bypassed: bool) -> Self {
        self.bypassed = bypassed;
        self
    }

    pub fn effective_latency(&self, compensate_bypassed: bool) -> u64 {
        if self.bypassed && !compensate_bypassed {
            0
        } else {
            self.intrinsic_latency_samples
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdcEdge {
    pub id: u64,
    pub from_node: u64,
    pub to_node: u64,
    pub kind: PdcEdgeKind,
    pub additional_latency_samples: u64,
    pub active: bool,
}

impl PdcEdge {
    pub fn new(
        id: u64,
        from_node: u64,
        to_node: u64,
        kind: PdcEdgeKind,
        additional_latency_samples: u64,
    ) -> Self {
        Self {
            id,
            from_node,
            to_node,
            kind,
            additional_latency_samples,
            active: true,
        }
    }

    pub fn with_active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PdcConfig {
    pub sample_rate_hz: u32,
    pub max_latency_samples: u64,
    pub compensate_bypassed: bool,
    pub compensate_sidechain: bool,
}

impl Default for PdcConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            max_latency_samples: DEFAULT_MAX_LATENCY_SAMPLES,
            compensate_bypassed: false,
            compensate_sidechain: true,
        }
    }
}

impl PdcConfig {
    pub fn validate(&self) -> Result<(), PdcError> {
        if self.sample_rate_hz == 0 {
            return Err(PdcError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.max_latency_samples == 0 {
            return Err(PdcError::ZeroMaxLatency);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PdcError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    ZeroMaxLatency,
    EmptyGraph,
    EmptyNodeName {
        node_id: u64,
    },
    DuplicateNodeId {
        node_id: u64,
    },
    DuplicateEdgeId {
        edge_id: u64,
    },
    MissingEndpoint {
        edge_id: u64,
        endpoint_id: u64,
        role: &'static str,
    },
    SelfLoop {
        edge_id: u64,
        node_id: u64,
    },
    CycleDetected {
        involved_nodes: Vec<u64>,
    },
    LatencyOverflow {
        context: &'static str,
        node_id: u64,
    },
    MaxLatencyExceeded {
        node_id: u64,
        latency_samples: u64,
        max_latency_samples: u64,
    },
    GraphNodeLimitExceeded {
        count: usize,
        limit: usize,
    },
    GraphEdgeLimitExceeded {
        count: usize,
        limit: usize,
    },
}

impl fmt::Display for PdcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率无效：{sample_rate_hz} Hz，必须大于 0")
            }
            Self::ZeroMaxLatency => {
                write!(f, "最大允许延迟配置无效，必须大于 0 个采样点")
            }
            Self::EmptyGraph => {
                write!(f, "延迟补偿图为空，至少需要一个有效节点")
            }
            Self::EmptyNodeName { node_id } => {
                write!(f, "节点 {node_id} 的名称为空")
            }
            Self::DuplicateNodeId { node_id } => {
                write!(f, "检测到重复节点编号：{node_id}")
            }
            Self::DuplicateEdgeId { edge_id } => {
                write!(f, "检测到重复连线编号：{edge_id}")
            }
            Self::MissingEndpoint {
                edge_id,
                endpoint_id,
                role,
            } => {
                write!(f, "连线 {edge_id} 的{role}节点 {endpoint_id} 不存在")
            }
            Self::SelfLoop { edge_id, node_id } => {
                write!(f, "连线 {edge_id} 存在自环，节点编号为 {node_id}")
            }
            Self::CycleDetected { involved_nodes } => {
                write!(f, "检测到拓扑环路，涉及节点：{involved_nodes:?}")
            }
            Self::LatencyOverflow { context, node_id } => {
                write!(f, "节点 {node_id} 在{context}计算时发生整数溢出")
            }
            Self::MaxLatencyExceeded {
                node_id,
                latency_samples,
                max_latency_samples,
            } => {
                write!(
                    f,
                    "节点 {node_id} 的累计延迟 {latency_samples} 超出上限 {max_latency_samples}"
                )
            }
            Self::GraphNodeLimitExceeded { count, limit } => {
                write!(f, "节点数量 {count} 超出上限 {limit}")
            }
            Self::GraphEdgeLimitExceeded { count, limit } => {
                write!(f, "连线数量 {count} 超出上限 {limit}")
            }
        }
    }
}

impl Error for PdcError {}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PdcGraph {
    nodes: BTreeMap<u64, PdcNode>,
    edges: BTreeMap<u64, PdcEdge>,
}

impl PdcGraph {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_node(&mut self, node: PdcNode) -> Result<(), PdcError> {
        if self.nodes.len() >= MAX_GRAPH_NODES {
            return Err(PdcError::GraphNodeLimitExceeded {
                count: self.nodes.len() + 1,
                limit: MAX_GRAPH_NODES,
            });
        }
        if node.name.trim().is_empty() {
            return Err(PdcError::EmptyNodeName { node_id: node.id });
        }
        if self.nodes.contains_key(&node.id) {
            return Err(PdcError::DuplicateNodeId { node_id: node.id });
        }
        self.nodes.insert(node.id, node);
        Ok(())
    }

    pub fn add_edge(&mut self, edge: PdcEdge) -> Result<(), PdcError> {
        if self.edges.len() >= MAX_GRAPH_EDGES {
            return Err(PdcError::GraphEdgeLimitExceeded {
                count: self.edges.len() + 1,
                limit: MAX_GRAPH_EDGES,
            });
        }
        if self.edges.contains_key(&edge.id) {
            return Err(PdcError::DuplicateEdgeId { edge_id: edge.id });
        }
        if edge.from_node == edge.to_node {
            return Err(PdcError::SelfLoop {
                edge_id: edge.id,
                node_id: edge.from_node,
            });
        }
        if !self.nodes.contains_key(&edge.from_node) {
            return Err(PdcError::MissingEndpoint {
                edge_id: edge.id,
                endpoint_id: edge.from_node,
                role: "源",
            });
        }
        if !self.nodes.contains_key(&edge.to_node) {
            return Err(PdcError::MissingEndpoint {
                edge_id: edge.id,
                endpoint_id: edge.to_node,
                role: "目标",
            });
        }
        self.edges.insert(edge.id, edge);
        Ok(())
    }

    pub fn nodes(&self) -> &BTreeMap<u64, PdcNode> {
        &self.nodes
    }

    pub fn edges(&self) -> &BTreeMap<u64, PdcEdge> {
        &self.edges
    }

    pub fn node(&self, node_id: u64) -> Option<&PdcNode> {
        self.nodes.get(&node_id)
    }

    pub fn edge(&self, edge_id: u64) -> Option<&PdcEdge> {
        self.edges.get(&edge_id)
    }

    pub fn validate(&self, config: &PdcConfig) -> Result<(), PdcError> {
        config.validate()?;
        if self.nodes.is_empty() {
            return Err(PdcError::EmptyGraph);
        }
        if self.nodes.len() > MAX_GRAPH_NODES {
            return Err(PdcError::GraphNodeLimitExceeded {
                count: self.nodes.len(),
                limit: MAX_GRAPH_NODES,
            });
        }
        if self.edges.len() > MAX_GRAPH_EDGES {
            return Err(PdcError::GraphEdgeLimitExceeded {
                count: self.edges.len(),
                limit: MAX_GRAPH_EDGES,
            });
        }
        for node in self.nodes.values() {
            if node.name.trim().is_empty() {
                return Err(PdcError::EmptyNodeName { node_id: node.id });
            }
        }
        for edge in self.edges.values() {
            if edge.from_node == edge.to_node {
                return Err(PdcError::SelfLoop {
                    edge_id: edge.id,
                    node_id: edge.from_node,
                });
            }
            if !self.nodes.contains_key(&edge.from_node) {
                return Err(PdcError::MissingEndpoint {
                    edge_id: edge.id,
                    endpoint_id: edge.from_node,
                    role: "源",
                });
            }
            if !self.nodes.contains_key(&edge.to_node) {
                return Err(PdcError::MissingEndpoint {
                    edge_id: edge.id,
                    endpoint_id: edge.to_node,
                    role: "目标",
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdcNodeAllocation {
    pub node_id: u64,
    pub kind: PdcNodeKind,
    pub arrival_latency_samples: u64,
    pub effective_latency_samples: u64,
    pub exit_latency_samples: u64,
    pub input_compensation_max_samples: u64,
    pub output_alignment_pad_samples: u64,
    pub critical_predecessor: Option<u64>,
    pub is_sink: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdcEdgeCompensation {
    pub edge_id: u64,
    pub from_node: u64,
    pub to_node: u64,
    pub kind: PdcEdgeKind,
    pub source_exit_latency_samples: u64,
    pub additional_latency_samples: u64,
    pub arrived_latency_samples: u64,
    pub compensation_delay_samples: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdcPlan {
    pub sample_rate_hz: u32,
    pub topological_order: Vec<u64>,
    pub node_allocations: BTreeMap<u64, PdcNodeAllocation>,
    pub edge_compensations: BTreeMap<u64, PdcEdgeCompensation>,
    pub global_max_latency_samples: u64,
    pub critical_path: Vec<u64>,
    pub digest_fnv1a64: u64,
    pub digest_hex: String,
}

impl PdcPlan {
    pub fn total_latency_ms(&self) -> f64 {
        samples_to_ms(self.global_max_latency_samples, self.sample_rate_hz)
    }

    pub fn format_summary_zh(&self) -> String {
        format!(
            "节点数：{}，补偿连线数：{}，全链路最大延迟：{} 采样点（{:.2} ms），校验摘要：{}",
            self.node_allocations.len(),
            self.edge_compensations.len(),
            self.global_max_latency_samples,
            self.total_latency_ms(),
            self.digest_hex
        )
    }
}

pub fn samples_to_ms(samples: u64, sample_rate_hz: u32) -> f64 {
    if sample_rate_hz == 0 {
        0.0
    } else {
        (samples as f64) * 1000.0 / (sample_rate_hz as f64)
    }
}

fn edge_is_considered(edge: &PdcEdge, config: &PdcConfig) -> bool {
    if !edge.active {
        return false;
    }
    if edge.kind == PdcEdgeKind::Sidechain && !config.compensate_sidechain {
        return false;
    }
    true
}

fn lookup_u64(map: &BTreeMap<u64, u64>, key: u64) -> u64 {
    match map.get(&key) {
        Some(&value) => value,
        None => 0,
    }
}

fn compute_topological_order(
    graph: &PdcGraph,
    config: &PdcConfig,
) -> Result<(Vec<u64>, BTreeMap<u64, Vec<u64>>, BTreeMap<u64, Vec<u64>>), PdcError> {
    let mut indegree: BTreeMap<u64, usize> = BTreeMap::new();
    let mut outgoing: BTreeMap<u64, Vec<u64>> = BTreeMap::new();
    let mut incoming: BTreeMap<u64, Vec<u64>> = BTreeMap::new();

    for &node_id in graph.nodes().keys() {
        indegree.insert(node_id, 0);
        outgoing.insert(node_id, Vec::new());
        incoming.insert(node_id, Vec::new());
    }

    for edge in graph.edges().values() {
        if !edge_is_considered(edge, config) {
            continue;
        }
        if let Some(list) = outgoing.get_mut(&edge.from_node) {
            list.push(edge.id);
        }
        if let Some(list) = incoming.get_mut(&edge.to_node) {
            list.push(edge.id);
        }
        if let Some(deg) = indegree.get_mut(&edge.to_node) {
            *deg += 1;
        }
    }

    let mut ready: BTreeSet<u64> = BTreeSet::new();
    for (&node_id, &deg) in &indegree {
        if deg == 0 {
            ready.insert(node_id);
        }
    }

    let mut order = Vec::with_capacity(graph.nodes().len());
    while let Some(node_id) = ready.pop_first() {
        order.push(node_id);
        if let Some(out_edges) = outgoing.get(&node_id) {
            for edge_id in out_edges {
                if let Some(edge) = graph.edge(*edge_id)
                    && let Some(deg) = indegree.get_mut(&edge.to_node)
                {
                    *deg -= 1;
                    if *deg == 0 {
                        ready.insert(edge.to_node);
                    }
                }
            }
        }
    }

    if order.len() != graph.nodes().len() {
        let mut involved_nodes = Vec::new();
        for (&node_id, &deg) in &indegree {
            if deg > 0 {
                involved_nodes.push(node_id);
            }
        }
        return Err(PdcError::CycleDetected { involved_nodes });
    }

    Ok((order, incoming, outgoing))
}

struct Fnv1a64 {
    state: u64,
}

impl Fnv1a64 {
    fn new() -> Self {
        Self {
            state: FNV1A_OFFSET_BASIS,
        }
    }

    fn write_bytes(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.state ^= u64::from(byte);
            self.state = self.state.wrapping_mul(FNV1A_PRIME);
        }
    }

    fn write_u8(&mut self, value: u8) {
        self.write_bytes(&[value]);
    }

    fn write_u32(&mut self, value: u32) {
        self.write_bytes(&value.to_le_bytes());
    }

    fn write_u64(&mut self, value: u64) {
        self.write_bytes(&value.to_le_bytes());
    }

    fn write_bool(&mut self, value: bool) {
        self.write_u8(u8::from(value));
    }

    fn finish(self) -> u64 {
        self.state
    }
}

pub fn compute_plan_digest(plan: &PdcPlan) -> u64 {
    let mut hasher = Fnv1a64::new();
    hasher.write_bytes(b"PDC-V1");
    hasher.write_u32(plan.sample_rate_hz);
    hasher.write_u64(plan.global_max_latency_samples);

    hasher.write_u64(plan.topological_order.len() as u64);
    for &node_id in &plan.topological_order {
        hasher.write_u64(node_id);
    }

    hasher.write_u64(plan.node_allocations.len() as u64);
    for alloc in plan.node_allocations.values() {
        hasher.write_u64(alloc.node_id);
        hasher.write_u8(alloc.kind.code());
        hasher.write_u64(alloc.arrival_latency_samples);
        hasher.write_u64(alloc.effective_latency_samples);
        hasher.write_u64(alloc.exit_latency_samples);
        hasher.write_u64(alloc.input_compensation_max_samples);
        hasher.write_u64(alloc.output_alignment_pad_samples);
        match alloc.critical_predecessor {
            Some(pred) => {
                hasher.write_bool(true);
                hasher.write_u64(pred);
            }
            None => {
                hasher.write_bool(false);
            }
        }
        hasher.write_bool(alloc.is_sink);
    }

    hasher.write_u64(plan.edge_compensations.len() as u64);
    for comp in plan.edge_compensations.values() {
        hasher.write_u64(comp.edge_id);
        hasher.write_u64(comp.from_node);
        hasher.write_u64(comp.to_node);
        hasher.write_u8(comp.kind.code());
        hasher.write_u64(comp.source_exit_latency_samples);
        hasher.write_u64(comp.additional_latency_samples);
        hasher.write_u64(comp.arrived_latency_samples);
        hasher.write_u64(comp.compensation_delay_samples);
    }

    hasher.write_u64(plan.critical_path.len() as u64);
    for &node_id in &plan.critical_path {
        hasher.write_u64(node_id);
    }

    hasher.finish()
}

pub fn verify_plan_digest(plan: &PdcPlan) -> bool {
    let computed = compute_plan_digest(plan);
    computed == plan.digest_fnv1a64 && format!("{computed:016x}") == plan.digest_hex
}

pub fn compute_pdc_plan(graph: &PdcGraph, config: &PdcConfig) -> Result<PdcPlan, PdcError> {
    graph.validate(config)?;
    let (topological_order, incoming, outgoing) = compute_topological_order(graph, config)?;

    let mut arrival_map: BTreeMap<u64, u64> = BTreeMap::new();
    let mut exit_map: BTreeMap<u64, u64> = BTreeMap::new();
    let mut pred_map: BTreeMap<u64, Option<u64>> = BTreeMap::new();
    let mut edge_compensations: BTreeMap<u64, PdcEdgeCompensation> = BTreeMap::new();
    let mut input_comp_max_map: BTreeMap<u64, u64> = BTreeMap::new();

    for &node_id in &topological_order {
        let Some(node) = graph.node(node_id) else {
            return Err(PdcError::MissingEndpoint {
                edge_id: 0,
                endpoint_id: node_id,
                role: "内部",
            });
        };

        let mut max_arrival: u64 = 0;
        let mut best_pred: Option<u64> = None;
        let mut branch_arrivals: Vec<(u64, u64, u64)> = Vec::new();

        if let Some(in_edges) = incoming.get(&node_id) {
            for &edge_id in in_edges {
                let Some(edge) = graph.edge(edge_id) else {
                    continue;
                };
                let src_exit = lookup_u64(&exit_map, edge.from_node);
                let arrived = src_exit
                    .checked_add(edge.additional_latency_samples)
                    .ok_or(PdcError::LatencyOverflow {
                        context: "连线输入延迟",
                        node_id,
                    })?;
                branch_arrivals.push((edge.id, src_exit, arrived));
                match best_pred {
                    None => {
                        max_arrival = arrived;
                        best_pred = Some(edge.from_node);
                    }
                    Some(current_pred) => {
                        if arrived > max_arrival
                            || (arrived == max_arrival && edge.from_node < current_pred)
                        {
                            max_arrival = arrived;
                            best_pred = Some(edge.from_node);
                        }
                    }
                }
            }
        }

        let effective = node.effective_latency(config.compensate_bypassed);
        let exit = max_arrival
            .checked_add(effective)
            .ok_or(PdcError::LatencyOverflow {
                context: "节点输出延迟",
                node_id,
            })?;

        if exit > config.max_latency_samples {
            return Err(PdcError::MaxLatencyExceeded {
                node_id,
                latency_samples: exit,
                max_latency_samples: config.max_latency_samples,
            });
        }

        let mut max_input_comp: u64 = 0;
        for (edge_id, src_exit, arrived) in branch_arrivals {
            let Some(edge) = graph.edge(edge_id) else {
                continue;
            };
            let comp_delay = max_arrival.saturating_sub(arrived);
            if comp_delay > max_input_comp {
                max_input_comp = comp_delay;
            }
            edge_compensations.insert(
                edge_id,
                PdcEdgeCompensation {
                    edge_id,
                    from_node: edge.from_node,
                    to_node: edge.to_node,
                    kind: edge.kind,
                    source_exit_latency_samples: src_exit,
                    additional_latency_samples: edge.additional_latency_samples,
                    arrived_latency_samples: arrived,
                    compensation_delay_samples: comp_delay,
                },
            );
        }

        arrival_map.insert(node_id, max_arrival);
        exit_map.insert(node_id, exit);
        pred_map.insert(node_id, best_pred);
        input_comp_max_map.insert(node_id, max_input_comp);
    }

    let mut global_max_latency_samples: u64 = 0;
    let mut best_sink_id: Option<u64> = None;

    for (&node_id, &exit) in &exit_map {
        let is_sink = outgoing
            .get(&node_id)
            .map(|list| list.is_empty())
            .is_some_and(|empty| empty);
        if is_sink {
            match best_sink_id {
                None => {
                    global_max_latency_samples = exit;
                    best_sink_id = Some(node_id);
                }
                Some(current_sink) => {
                    if exit > global_max_latency_samples
                        || (exit == global_max_latency_samples && node_id < current_sink)
                    {
                        global_max_latency_samples = exit;
                        best_sink_id = Some(node_id);
                    }
                }
            }
        }
    }

    let mut critical_path = Vec::new();
    let mut cursor = best_sink_id;
    let mut seen_guard: BTreeSet<u64> = BTreeSet::new();
    while let Some(node_id) = cursor {
        if !seen_guard.insert(node_id) {
            break;
        }
        critical_path.push(node_id);
        cursor = pred_map.get(&node_id).copied().flatten();
    }
    critical_path.reverse();

    let mut node_allocations: BTreeMap<u64, PdcNodeAllocation> = BTreeMap::new();
    for (&node_id, node) in graph.nodes() {
        let is_sink = outgoing
            .get(&node_id)
            .map(|list| list.is_empty())
            .is_some_and(|empty| empty);
        let arrival = lookup_u64(&arrival_map, node_id);
        let exit = lookup_u64(&exit_map, node_id);
        let effective = node.effective_latency(config.compensate_bypassed);
        let max_input_comp = lookup_u64(&input_comp_max_map, node_id);
        let output_pad = if is_sink {
            global_max_latency_samples.saturating_sub(exit)
        } else {
            0
        };
        let critical_predecessor = pred_map.get(&node_id).copied().flatten();

        node_allocations.insert(
            node_id,
            PdcNodeAllocation {
                node_id,
                kind: node.kind,
                arrival_latency_samples: arrival,
                effective_latency_samples: effective,
                exit_latency_samples: exit,
                input_compensation_max_samples: max_input_comp,
                output_alignment_pad_samples: output_pad,
                critical_predecessor,
                is_sink,
            },
        );
    }

    let mut plan = PdcPlan {
        sample_rate_hz: config.sample_rate_hz,
        topological_order,
        node_allocations,
        edge_compensations,
        global_max_latency_samples,
        critical_path,
        digest_fnv1a64: 0,
        digest_hex: String::new(),
    };
    let digest = compute_plan_digest(&plan);
    plan.digest_fnv1a64 = digest;
    plan.digest_hex = format!("{digest:016x}");

    Ok(plan)
}

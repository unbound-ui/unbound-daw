use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

#[cfg(test)]
mod tests;

const GAIN_BPS_SCALE: u32 = 10_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AudioNodeId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AudioEdgeId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioNodeKind {
    Track,
    AuxBus,
    GroupBus,
    MasterBus,
    SidechainTap,
    HardwareOut,
    PluginSlot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioEdgeKind {
    MainSignal,
    SendBus,
    BypassDry,
    SidechainKey,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BypassLatencyPolicy {
    ZeroWhenBypassed,
    PreserveWhenBypassed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BufferAllocationStrategy {
    PerEdgeIndependent,
    SharedSourceMultiTap,
    HoistedCommonPrefix,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransitionStrategy {
    EqualPowerCrossfade,
    LinearCrossfade,
    BlockQuantizedStep,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhaseIssueKind {
    BypassDrySkew,
    SidechainKeySkew,
    MultiBusConvergenceSkew,
    MissingEdgePlan,
    UnknownPlanEdge,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PdcError {
    EmptyGraph,
    DuplicateNode(AudioNodeId),
    DuplicateEdge(AudioEdgeId),
    UnknownNode(AudioNodeId),
    InvalidConfig(String),
    InvalidTransitionConfig(String),
    LatencyOverflow { node_id: AudioNodeId },
    CycleDetected { cycle_nodes: Vec<AudioNodeId> },
}

impl fmt::Display for PdcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyGraph => write!(f, "音频图为空，无法执行延迟补偿规划"),
            Self::DuplicateNode(id) => write!(f, "音频节点编号重复：{}", id.0),
            Self::DuplicateEdge(id) => write!(f, "音频路由边编号重复：{}", id.0),
            Self::UnknownNode(id) => write!(f, "引用了不存在的音频节点编号：{}", id.0),
            Self::InvalidConfig(msg) => write!(f, "延迟补偿规划配置无效：{}", msg),
            Self::InvalidTransitionConfig(msg) => write!(f, "动态延迟平滑重算配置无效：{}", msg),
            Self::LatencyOverflow { node_id } => {
                write!(f, "节点 {} 传播累加固有延迟发生整数溢出", node_id.0)
            }
            Self::CycleDetected { cycle_nodes } => {
                let path = cycle_nodes
                    .iter()
                    .map(|n| n.0.to_string())
                    .collect::<Vec<String>>()
                    .join(" -> ");
                write!(f, "检测到音频图存在环路，拒绝执行延迟补偿规划：{}", path)
            }
        }
    }
}

impl std::error::Error for PdcError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioNodeSpec {
    pub id: AudioNodeId,
    pub name: String,
    pub kind: AudioNodeKind,
    pub intrinsic_latency_samples: u64,
    pub bypassed: bool,
}

impl AudioNodeSpec {
    pub fn new(
        id: AudioNodeId,
        name: impl Into<String>,
        kind: AudioNodeKind,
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

    pub fn effective_latency(&self, policy: BypassLatencyPolicy) -> u64 {
        if self.bypassed && policy == BypassLatencyPolicy::ZeroWhenBypassed {
            0
        } else {
            self.intrinsic_latency_samples
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioEdgeSpec {
    pub id: AudioEdgeId,
    pub from: AudioNodeId,
    pub to: AudioNodeId,
    pub kind: AudioEdgeKind,
    pub enabled: bool,
}

impl AudioEdgeSpec {
    pub fn new(id: AudioEdgeId, from: AudioNodeId, to: AudioNodeId, kind: AudioEdgeKind) -> Self {
        Self {
            id,
            from,
            to,
            kind,
            enabled: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AudioGraphSpec {
    pub nodes: BTreeMap<AudioNodeId, AudioNodeSpec>,
    pub edges: BTreeMap<AudioEdgeId, AudioEdgeSpec>,
}

impl AudioGraphSpec {
    pub fn new() -> Self {
        Self {
            nodes: BTreeMap::new(),
            edges: BTreeMap::new(),
        }
    }

    pub fn add_node(&mut self, node: AudioNodeSpec) -> Result<(), PdcError> {
        if self.nodes.contains_key(&node.id) {
            return Err(PdcError::DuplicateNode(node.id));
        }
        self.nodes.insert(node.id, node);
        Ok(())
    }

    pub fn add_edge(&mut self, edge: AudioEdgeSpec) -> Result<(), PdcError> {
        if self.edges.contains_key(&edge.id) {
            return Err(PdcError::DuplicateEdge(edge.id));
        }
        if !self.nodes.contains_key(&edge.from) {
            return Err(PdcError::UnknownNode(edge.from));
        }
        if !self.nodes.contains_key(&edge.to) {
            return Err(PdcError::UnknownNode(edge.to));
        }
        self.edges.insert(edge.id, edge);
        Ok(())
    }

    pub fn set_node_latency(
        &mut self,
        node_id: AudioNodeId,
        latency_samples: u64,
    ) -> Result<(), PdcError> {
        match self.nodes.get_mut(&node_id) {
            Some(node) => {
                node.intrinsic_latency_samples = latency_samples;
                Ok(())
            }
            None => Err(PdcError::UnknownNode(node_id)),
        }
    }

    pub fn set_node_bypass(
        &mut self,
        node_id: AudioNodeId,
        bypassed: bool,
    ) -> Result<(), PdcError> {
        match self.nodes.get_mut(&node_id) {
            Some(node) => {
                node.bypassed = bypassed;
                Ok(())
            }
            None => Err(PdcError::UnknownNode(node_id)),
        }
    }

    pub fn set_edge_enabled(
        &mut self,
        edge_id: AudioEdgeId,
        enabled: bool,
    ) -> Result<(), PdcError> {
        match self.edges.get_mut(&edge_id) {
            Some(edge) => {
                edge.enabled = enabled;
                Ok(())
            }
            None => Err(PdcError::InvalidConfig(format!(
                "未找到编号为 {} 的路由边",
                edge_id.0
            ))),
        }
    }

    pub fn validate_structure(&self) -> Result<(), PdcError> {
        if self.nodes.is_empty() {
            return Err(PdcError::EmptyGraph);
        }
        for edge in self.edges.values() {
            if !self.nodes.contains_key(&edge.from) {
                return Err(PdcError::UnknownNode(edge.from));
            }
            if !self.nodes.contains_key(&edge.to) {
                return Err(PdcError::UnknownNode(edge.to));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdcPlannerConfig {
    pub bypass_policy: BypassLatencyPolicy,
    pub allocation_strategy: BufferAllocationStrategy,
    pub align_sinks_to_max_latency: bool,
    pub channel_count: u32,
    pub bytes_per_sample: u32,
    pub buffer_headroom_samples: u64,
}

impl Default for PdcPlannerConfig {
    fn default() -> Self {
        Self {
            bypass_policy: BypassLatencyPolicy::ZeroWhenBypassed,
            allocation_strategy: BufferAllocationStrategy::SharedSourceMultiTap,
            align_sinks_to_max_latency: true,
            channel_count: 2,
            bytes_per_sample: 4,
            buffer_headroom_samples: 0,
        }
    }
}

impl PdcPlannerConfig {
    pub fn validate(&self) -> Result<(), PdcError> {
        if self.channel_count == 0 {
            return Err(PdcError::InvalidConfig("通道数必须大于零".to_string()));
        }
        if self.bytes_per_sample == 0 {
            return Err(PdcError::InvalidConfig(
                "单采样字节数必须大于零".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeLatencyInfo {
    pub node_id: AudioNodeId,
    pub effective_intrinsic_latency: u64,
    pub arrival_latency: u64,
    pub output_latency: u64,
    pub hoisted_output_delay: u64,
    pub sink_tail_compensation: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EdgeDelayAssignment {
    pub edge_id: AudioEdgeId,
    pub from: AudioNodeId,
    pub to: AudioNodeId,
    pub kind: AudioEdgeKind,
    pub required_delay_samples: u64,
    pub residual_tap_delay_samples: u64,
    pub buffer_group_source: Option<AudioNodeId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SharedDelayBufferSpec {
    pub source_node: AudioNodeId,
    pub capacity_samples: u64,
    pub allocated_with_headroom_samples: u64,
    pub memory_bytes: u64,
    pub tap_edges: Vec<AudioEdgeId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MinimizedBufferSummary {
    pub strategy: BufferAllocationStrategy,
    pub naive_total_delay_samples: u64,
    pub optimized_total_buffer_samples: u64,
    pub saved_delay_samples: u64,
    pub active_buffer_count: usize,
    pub total_memory_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdcBalancePlan {
    pub topological_order: Vec<AudioNodeId>,
    pub node_latencies: BTreeMap<AudioNodeId, NodeLatencyInfo>,
    pub edge_assignments: BTreeMap<AudioEdgeId, EdgeDelayAssignment>,
    pub shared_buffers: BTreeMap<AudioNodeId, SharedDelayBufferSpec>,
    pub summary: MinimizedBufferSummary,
    pub graph_total_latency: u64,
    pub sink_nodes: Vec<AudioNodeId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhaseAlignmentIssue {
    pub kind: PhaseIssueKind,
    pub target_node: AudioNodeId,
    pub edge_id: AudioEdgeId,
    pub target_arrival_samples: u64,
    pub actual_arrival_samples: u64,
    pub skew_samples: u64,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhaseAlignmentReport {
    pub aligned: bool,
    pub checked_convergence_nodes: usize,
    pub checked_bypass_edges: usize,
    pub checked_sidechain_edges: usize,
    pub max_observed_skew_samples: u64,
    pub issues: Vec<PhaseAlignmentIssue>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmoothTransitionConfig {
    pub strategy: TransitionStrategy,
    pub crossfade_samples: u64,
    pub block_size_samples: u64,
    pub max_slew_samples_per_block: u64,
}

impl Default for SmoothTransitionConfig {
    fn default() -> Self {
        Self {
            strategy: TransitionStrategy::EqualPowerCrossfade,
            crossfade_samples: 512,
            block_size_samples: 128,
            max_slew_samples_per_block: 64,
        }
    }
}

impl SmoothTransitionConfig {
    pub fn validate(&self) -> Result<(), PdcError> {
        if self.block_size_samples == 0 {
            return Err(PdcError::InvalidTransitionConfig(
                "音频块长度必须大于零".to_string(),
            ));
        }
        if self.strategy == TransitionStrategy::BlockQuantizedStep
            && self.max_slew_samples_per_block == 0
        {
            return Err(PdcError::InvalidTransitionConfig(
                "分块步进策略的单块最大步进量必须大于零".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EdgeDelayDelta {
    pub edge_id: AudioEdgeId,
    pub old_delay_samples: u64,
    pub new_delay_samples: u64,
    pub delta_samples: i64,
    pub requires_crossfade: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BufferResizeAction {
    pub source_node: AudioNodeId,
    pub old_capacity_samples: u64,
    pub new_capacity_samples: u64,
    pub needs_background_reallocation: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransitionBlockStep {
    pub block_index: u64,
    pub old_tap_gain_bps: u32,
    pub new_tap_gain_bps: u32,
    pub interpolated_delay_samples: u64,
    pub dual_tap_active: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LatencyTransitionPlan {
    pub previous_total_latency: u64,
    pub target_total_latency: u64,
    pub global_latency_delta: i64,
    pub edge_deltas: Vec<EdgeDelayDelta>,
    pub buffer_resizes: Vec<BufferResizeAction>,
    pub transition_blocks: Vec<TransitionBlockStep>,
    pub total_transition_blocks: u64,
    pub glitch_free_in_place: bool,
    pub target_plan: PdcBalancePlan,
}

pub fn detect_cycle_and_topological_sort(
    graph: &AudioGraphSpec,
) -> Result<Vec<AudioNodeId>, PdcError> {
    graph.validate_structure()?;

    let mut in_degree: BTreeMap<AudioNodeId, usize> = BTreeMap::new();
    let mut adj: BTreeMap<AudioNodeId, Vec<AudioNodeId>> = BTreeMap::new();

    for &node_id in graph.nodes.keys() {
        in_degree.insert(node_id, 0);
        adj.insert(node_id, Vec::new());
    }

    for edge in graph.edges.values() {
        if !edge.enabled {
            continue;
        }
        if edge.from == edge.to {
            return Err(PdcError::CycleDetected {
                cycle_nodes: vec![edge.from, edge.to],
            });
        }
        if let Some(neighbors) = adj.get_mut(&edge.from) {
            neighbors.push(edge.to);
        }
        if let Some(deg) = in_degree.get_mut(&edge.to) {
            *deg += 1;
        }
    }

    for neighbors in adj.values_mut() {
        neighbors.sort();
    }

    let mut ready: BTreeSet<AudioNodeId> = BTreeSet::new();
    for (&node_id, &deg) in &in_degree {
        if deg == 0 {
            ready.insert(node_id);
        }
    }

    let mut order: Vec<AudioNodeId> = Vec::with_capacity(graph.nodes.len());
    while let Some(&current) = ready.iter().next() {
        ready.remove(&current);
        order.push(current);
        if let Some(neighbors) = adj.get(&current) {
            for &next in neighbors {
                if let Some(deg) = in_degree.get_mut(&next) {
                    *deg = deg.saturating_sub(1);
                    if *deg == 0 {
                        ready.insert(next);
                    }
                }
            }
        }
    }

    if order.len() == graph.nodes.len() {
        return Ok(order);
    }

    let cycle_nodes = extract_deterministic_cycle(&adj);
    Err(PdcError::CycleDetected { cycle_nodes })
}

fn extract_deterministic_cycle(adj: &BTreeMap<AudioNodeId, Vec<AudioNodeId>>) -> Vec<AudioNodeId> {
    let mut state: BTreeMap<AudioNodeId, u8> = BTreeMap::new();
    for &node in adj.keys() {
        state.insert(node, 0);
    }

    let mut stack: Vec<AudioNodeId> = Vec::new();
    let mut found: Vec<AudioNodeId> = Vec::new();

    for &start in adj.keys() {
        if state.get(&start).copied().map_or(0, |v| v) != 0 {
            continue;
        }
        if dfs_find_cycle(start, adj, &mut state, &mut stack, &mut found) {
            return found;
        }
    }

    found
}

fn dfs_find_cycle(
    node: AudioNodeId,
    adj: &BTreeMap<AudioNodeId, Vec<AudioNodeId>>,
    state: &mut BTreeMap<AudioNodeId, u8>,
    stack: &mut Vec<AudioNodeId>,
    found: &mut Vec<AudioNodeId>,
) -> bool {
    state.insert(node, 1);
    stack.push(node);

    if let Some(neighbors) = adj.get(&node) {
        for &next in neighbors {
            let next_state = state.get(&next).copied().map_or(0, |v| v);
            if next_state == 1 {
                if let Some(pos) = stack.iter().position(|&item| item == next) {
                    found.extend_from_slice(&stack[pos..]);
                    found.push(next);
                    return true;
                }
            } else if next_state == 0 && dfs_find_cycle(next, adj, state, stack, found) {
                return true;
            }
        }
    }

    stack.pop();
    state.insert(node, 2);
    false
}

pub fn compute_pdc_balance_plan(
    graph: &AudioGraphSpec,
    config: &PdcPlannerConfig,
) -> Result<PdcBalancePlan, PdcError> {
    config.validate()?;
    let topological_order = detect_cycle_and_topological_sort(graph)?;

    let mut incoming_edges: BTreeMap<AudioNodeId, Vec<&AudioEdgeSpec>> = BTreeMap::new();
    let mut outgoing_edges: BTreeMap<AudioNodeId, Vec<&AudioEdgeSpec>> = BTreeMap::new();

    for &node_id in graph.nodes.keys() {
        incoming_edges.insert(node_id, Vec::new());
        outgoing_edges.insert(node_id, Vec::new());
    }

    for edge in graph.edges.values() {
        if !edge.enabled {
            continue;
        }
        if let Some(list) = incoming_edges.get_mut(&edge.to) {
            list.push(edge);
        }
        if let Some(list) = outgoing_edges.get_mut(&edge.from) {
            list.push(edge);
        }
    }

    let mut node_latencies: BTreeMap<AudioNodeId, NodeLatencyInfo> = BTreeMap::new();
    let mut graph_total_latency: u64 = 0;

    for &node_id in &topological_order {
        let Some(node) = graph.nodes.get(&node_id) else {
            return Err(PdcError::UnknownNode(node_id));
        };
        let effective_intrinsic = node.effective_latency(config.bypass_policy);
        let mut arrival_latency: u64 = 0;

        if let Some(in_list) = incoming_edges.get(&node_id) {
            for edge in in_list {
                if let Some(src_info) = node_latencies.get(&edge.from) {
                    if src_info.output_latency > arrival_latency {
                        arrival_latency = src_info.output_latency;
                    }
                }
            }
        }

        let output_latency = arrival_latency
            .checked_add(effective_intrinsic)
            .ok_or(PdcError::LatencyOverflow { node_id })?;

        if output_latency > graph_total_latency {
            graph_total_latency = output_latency;
        }

        node_latencies.insert(
            node_id,
            NodeLatencyInfo {
                node_id,
                effective_intrinsic_latency: effective_intrinsic,
                arrival_latency,
                output_latency,
                hoisted_output_delay: 0,
                sink_tail_compensation: 0,
            },
        );
    }

    let mut sink_nodes: Vec<AudioNodeId> = Vec::new();
    for (&node_id, out_list) in &outgoing_edges {
        if out_list.is_empty() {
            sink_nodes.push(node_id);
            if config.align_sinks_to_max_latency {
                if let Some(info) = node_latencies.get_mut(&node_id) {
                    info.sink_tail_compensation =
                        graph_total_latency.saturating_sub(info.output_latency);
                }
            }
        }
    }

    let mut raw_edge_delays: BTreeMap<AudioEdgeId, u64> = BTreeMap::new();
    let mut naive_total_delay_samples: u64 = 0;

    for edge in graph.edges.values() {
        if !edge.enabled {
            continue;
        }
        let src_out = node_latencies
            .get(&edge.from)
            .map(|n| n.output_latency)
            .map_or(0, |v| v);
        let dst_arr = node_latencies
            .get(&edge.to)
            .map(|n| n.arrival_latency)
            .map_or(0, |v| v);
        let delay = dst_arr.saturating_sub(src_out);
        raw_edge_delays.insert(edge.id, delay);
        naive_total_delay_samples = naive_total_delay_samples
            .checked_add(delay)
            .ok_or(PdcError::LatencyOverflow { node_id: edge.to })?;
    }

    if config.allocation_strategy == BufferAllocationStrategy::HoistedCommonPrefix {
        for (&src_id, out_list) in &outgoing_edges {
            if out_list.is_empty() {
                continue;
            }
            let mut min_delay: Option<u64> = None;
            for edge in out_list {
                let d = raw_edge_delays.get(&edge.id).copied().map_or(0, |v| v);
                min_delay = Some(match min_delay {
                    Some(prev) => prev.min(d),
                    None => d,
                });
            }
            let hoisted = min_delay.map_or(0, |v| v);
            if hoisted > 0 {
                if let Some(info) = node_latencies.get_mut(&src_id) {
                    info.hoisted_output_delay = hoisted;
                }
            }
        }
    }

    let mut edge_assignments: BTreeMap<AudioEdgeId, EdgeDelayAssignment> = BTreeMap::new();
    let mut shared_buffers: BTreeMap<AudioNodeId, SharedDelayBufferSpec> = BTreeMap::new();
    let mut optimized_total_buffer_samples: u64 = 0;
    let mut active_buffer_count: usize = 0;
    let mut total_memory_bytes: u64 = 0;

    let bytes_per_frame = u64::from(config.channel_count)
        .checked_mul(u64::from(config.bytes_per_sample))
        .ok_or_else(|| PdcError::InvalidConfig("单帧字节数计算溢出".to_string()))?;

    for (&src_id, out_list) in &outgoing_edges {
        let hoisted = node_latencies
            .get(&src_id)
            .map(|n| n.hoisted_output_delay)
            .map_or(0, |v| v);
        let mut positive_edges: Vec<AudioEdgeId> = Vec::new();
        let mut max_delay_for_source: u64 = 0;
        let mut sum_delay_for_source: u64 = 0;

        for edge in out_list {
            let required = raw_edge_delays.get(&edge.id).copied().map_or(0, |v| v);
            let residual = required.saturating_sub(hoisted);
            let group_src = if required > 0 { Some(src_id) } else { None };
            if required > 0 {
                positive_edges.push(edge.id);
                if required > max_delay_for_source {
                    max_delay_for_source = required;
                }
                sum_delay_for_source = sum_delay_for_source
                    .checked_add(required)
                    .ok_or(PdcError::LatencyOverflow { node_id: src_id })?;
            }
            edge_assignments.insert(
                edge.id,
                EdgeDelayAssignment {
                    edge_id: edge.id,
                    from: edge.from,
                    to: edge.to,
                    kind: edge.kind,
                    required_delay_samples: required,
                    residual_tap_delay_samples: residual,
                    buffer_group_source: group_src,
                },
            );
        }

        if !positive_edges.is_empty() {
            let capacity = match config.allocation_strategy {
                BufferAllocationStrategy::PerEdgeIndependent => sum_delay_for_source,
                BufferAllocationStrategy::SharedSourceMultiTap
                | BufferAllocationStrategy::HoistedCommonPrefix => max_delay_for_source,
            };
            let count_inc = match config.allocation_strategy {
                BufferAllocationStrategy::PerEdgeIndependent => positive_edges.len(),
                BufferAllocationStrategy::SharedSourceMultiTap
                | BufferAllocationStrategy::HoistedCommonPrefix => 1,
            };
            let headroom_total = match config.allocation_strategy {
                BufferAllocationStrategy::PerEdgeIndependent => config
                    .buffer_headroom_samples
                    .checked_mul(positive_edges.len() as u64)
                    .ok_or(PdcError::LatencyOverflow { node_id: src_id })?,
                BufferAllocationStrategy::SharedSourceMultiTap
                | BufferAllocationStrategy::HoistedCommonPrefix => config.buffer_headroom_samples,
            };
            let allocated = capacity
                .checked_add(headroom_total)
                .ok_or(PdcError::LatencyOverflow { node_id: src_id })?;
            let mem = allocated
                .checked_mul(bytes_per_frame)
                .ok_or(PdcError::LatencyOverflow { node_id: src_id })?;

            optimized_total_buffer_samples =
                optimized_total_buffer_samples
                    .checked_add(capacity)
                    .ok_or(PdcError::LatencyOverflow { node_id: src_id })?;
            active_buffer_count += count_inc;
            total_memory_bytes = total_memory_bytes
                .checked_add(mem)
                .ok_or(PdcError::LatencyOverflow { node_id: src_id })?;

            shared_buffers.insert(
                src_id,
                SharedDelayBufferSpec {
                    source_node: src_id,
                    capacity_samples: capacity,
                    allocated_with_headroom_samples: allocated,
                    memory_bytes: mem,
                    tap_edges: positive_edges,
                },
            );
        }
    }

    let saved_delay_samples =
        naive_total_delay_samples.saturating_sub(optimized_total_buffer_samples);

    Ok(PdcBalancePlan {
        topological_order,
        node_latencies,
        edge_assignments,
        shared_buffers,
        summary: MinimizedBufferSummary {
            strategy: config.allocation_strategy,
            naive_total_delay_samples,
            optimized_total_buffer_samples,
            saved_delay_samples,
            active_buffer_count,
            total_memory_bytes,
        },
        graph_total_latency,
        sink_nodes,
    })
}

pub fn verify_phase_alignment(
    graph: &AudioGraphSpec,
    plan: &PdcBalancePlan,
    bypass_policy: BypassLatencyPolicy,
    max_allowed_skew_samples: u64,
) -> Result<PhaseAlignmentReport, PdcError> {
    let topo = detect_cycle_and_topological_sort(graph)?;

    let mut incoming_edges: BTreeMap<AudioNodeId, Vec<&AudioEdgeSpec>> = BTreeMap::new();
    for &node_id in graph.nodes.keys() {
        incoming_edges.insert(node_id, Vec::new());
    }
    for edge in graph.edges.values() {
        if edge.enabled {
            if let Some(list) = incoming_edges.get_mut(&edge.to) {
                list.push(edge);
            }
        }
    }

    let mut issues: Vec<PhaseAlignmentIssue> = Vec::new();

    for &plan_edge_id in plan.edge_assignments.keys() {
        let valid_active = graph
            .edges
            .get(&plan_edge_id)
            .map(|e| e.enabled)
            .map_or(false, |v| v);
        if !valid_active {
            if let Some(assign) = plan.edge_assignments.get(&plan_edge_id) {
                issues.push(PhaseAlignmentIssue {
                    kind: PhaseIssueKind::UnknownPlanEdge,
                    target_node: assign.to,
                    edge_id: plan_edge_id,
                    target_arrival_samples: 0,
                    actual_arrival_samples: assign.required_delay_samples,
                    skew_samples: assign.required_delay_samples,
                    detail: format!("补偿方案包含未启用或不存在的路由边 {}", plan_edge_id.0),
                });
            }
        }
    }

    let mut actual_output_latency: BTreeMap<AudioNodeId, u64> = BTreeMap::new();
    let mut checked_convergence_nodes: usize = 0;
    let mut checked_bypass_edges: usize = 0;
    let mut checked_sidechain_edges: usize = 0;
    let mut max_observed_skew_samples: u64 = 0;

    for &node_id in &topo {
        let Some(node) = graph.nodes.get(&node_id) else {
            return Err(PdcError::UnknownNode(node_id));
        };
        let eff_intrinsic = node.effective_latency(bypass_policy);
        let in_list = incoming_edges
            .get(&node_id)
            .map(|v| v.as_slice())
            .map_or(&[][..], |v| v);

        if in_list.is_empty() {
            actual_output_latency.insert(node_id, eff_intrinsic);
            continue;
        }

        let mut edge_arrivals: Vec<(&AudioEdgeSpec, u64)> = Vec::with_capacity(in_list.len());
        let mut max_arrival: u64 = 0;

        for &edge in in_list {
            let src_out = actual_output_latency
                .get(&edge.from)
                .copied()
                .map_or(0, |v| v);
            let hoisted = plan
                .node_latencies
                .get(&edge.from)
                .map(|n| n.hoisted_output_delay)
                .map_or(0, |v| v);
            let assigned = match plan.edge_assignments.get(&edge.id) {
                Some(a) => a.residual_tap_delay_samples.saturating_add(hoisted),
                None => {
                    issues.push(PhaseAlignmentIssue {
                        kind: PhaseIssueKind::MissingEdgePlan,
                        target_node: node_id,
                        edge_id: edge.id,
                        target_arrival_samples: max_arrival,
                        actual_arrival_samples: src_out,
                        skew_samples: max_arrival.saturating_sub(src_out),
                        detail: format!("路由边 {} 缺少延迟补偿分配条目", edge.id.0),
                    });
                    0
                }
            };
            let arrival = src_out
                .checked_add(assigned)
                .ok_or(PdcError::LatencyOverflow { node_id })?;
            if arrival > max_arrival {
                max_arrival = arrival;
            }
            edge_arrivals.push((edge, arrival));
        }

        let is_convergence = in_list.len() >= 2;
        if is_convergence {
            checked_convergence_nodes += 1;
        }

        for &(edge, arrival) in &edge_arrivals {
            if edge.kind == AudioEdgeKind::BypassDry {
                checked_bypass_edges += 1;
            } else if edge.kind == AudioEdgeKind::SidechainKey {
                checked_sidechain_edges += 1;
            }

            let skew = max_arrival.saturating_sub(arrival);
            if skew > max_observed_skew_samples {
                max_observed_skew_samples = skew;
            }

            if skew > max_allowed_skew_samples {
                let (kind, detail) = match edge.kind {
                    AudioEdgeKind::BypassDry => (
                        PhaseIssueKind::BypassDrySkew,
                        format!(
                            "旁路干声路由边 {} 到达节点 {} 存在 {} 采样相位偏移",
                            edge.id.0, node_id.0, skew
                        ),
                    ),
                    AudioEdgeKind::SidechainKey => (
                        PhaseIssueKind::SidechainKeySkew,
                        format!(
                            "侧链键控路由边 {} 到达节点 {} 存在 {} 采样相位偏移",
                            edge.id.0, node_id.0, skew
                        ),
                    ),
                    AudioEdgeKind::MainSignal | AudioEdgeKind::SendBus => (
                        PhaseIssueKind::MultiBusConvergenceSkew,
                        format!(
                            "汇流路由边 {} 到达节点 {} 存在 {} 采样相位偏移",
                            edge.id.0, node_id.0, skew
                        ),
                    ),
                };

                issues.push(PhaseAlignmentIssue {
                    kind,
                    target_node: node_id,
                    edge_id: edge.id,
                    target_arrival_samples: max_arrival,
                    actual_arrival_samples: arrival,
                    skew_samples: skew,
                    detail,
                });
            }
        }

        let out_lat = max_arrival
            .checked_add(eff_intrinsic)
            .ok_or(PdcError::LatencyOverflow { node_id })?;
        actual_output_latency.insert(node_id, out_lat);
    }

    Ok(PhaseAlignmentReport {
        aligned: issues.is_empty(),
        checked_convergence_nodes,
        checked_bypass_edges,
        checked_sidechain_edges,
        max_observed_skew_samples,
        issues,
    })
}

pub fn plan_dynamic_latency_rebalance(
    previous_plan: &PdcBalancePlan,
    updated_graph: &AudioGraphSpec,
    planner_config: &PdcPlannerConfig,
    transition_config: &SmoothTransitionConfig,
) -> Result<LatencyTransitionPlan, PdcError> {
    transition_config.validate()?;
    let target_plan = compute_pdc_balance_plan(updated_graph, planner_config)?;

    let mut all_edge_ids: BTreeSet<AudioEdgeId> = BTreeSet::new();
    for &id in previous_plan.edge_assignments.keys() {
        all_edge_ids.insert(id);
    }
    for &id in target_plan.edge_assignments.keys() {
        all_edge_ids.insert(id);
    }

    let mut edge_deltas: Vec<EdgeDelayDelta> = Vec::new();
    let mut max_abs_edge_delta: u64 = 0;

    for edge_id in all_edge_ids {
        let old_d = previous_plan
            .edge_assignments
            .get(&edge_id)
            .map(|a| a.required_delay_samples)
            .map_or(0, |v| v);
        let new_d = target_plan
            .edge_assignments
            .get(&edge_id)
            .map(|a| a.required_delay_samples)
            .map_or(0, |v| v);
        if old_d != new_d {
            let abs_diff = old_d.abs_diff(new_d);
            if abs_diff > max_abs_edge_delta {
                max_abs_edge_delta = abs_diff;
            }
            let signed_delta = if new_d >= old_d {
                i64::try_from(abs_diff).map_or(i64::MAX, |v| v)
            } else {
                -i64::try_from(abs_diff).map_or(i64::MAX, |v| v)
            };
            edge_deltas.push(EdgeDelayDelta {
                edge_id,
                old_delay_samples: old_d,
                new_delay_samples: new_d,
                delta_samples: signed_delta,
                requires_crossfade: transition_config.strategy
                    != TransitionStrategy::BlockQuantizedStep,
            });
        }
    }

    let mut all_sources: BTreeSet<AudioNodeId> = BTreeSet::new();
    for &src in previous_plan.shared_buffers.keys() {
        all_sources.insert(src);
    }
    for &src in target_plan.shared_buffers.keys() {
        all_sources.insert(src);
    }

    let mut buffer_resizes: Vec<BufferResizeAction> = Vec::new();
    let mut glitch_free_in_place = true;

    for src in all_sources {
        let old_alloc = previous_plan
            .shared_buffers
            .get(&src)
            .map(|b| b.allocated_with_headroom_samples)
            .map_or(0, |v| v);
        let old_cap = previous_plan
            .shared_buffers
            .get(&src)
            .map(|b| b.capacity_samples)
            .map_or(0, |v| v);
        let new_cap = target_plan
            .shared_buffers
            .get(&src)
            .map(|b| b.capacity_samples)
            .map_or(0, |v| v);

        if old_cap != new_cap {
            let needs_realloc = new_cap > old_alloc;
            if needs_realloc {
                glitch_free_in_place = false;
            }
            buffer_resizes.push(BufferResizeAction {
                source_node: src,
                old_capacity_samples: old_cap,
                new_capacity_samples: new_cap,
                needs_background_reallocation: needs_realloc,
            });
        }
    }

    let transition_blocks = build_transition_schedule(
        previous_plan.graph_total_latency,
        target_plan.graph_total_latency,
        max_abs_edge_delta,
        transition_config,
    );
    let total_transition_blocks = transition_blocks.len() as u64;

    let global_abs = previous_plan
        .graph_total_latency
        .abs_diff(target_plan.graph_total_latency);
    let global_latency_delta =
        if target_plan.graph_total_latency >= previous_plan.graph_total_latency {
            i64::try_from(global_abs).map_or(i64::MAX, |v| v)
        } else {
            -i64::try_from(global_abs).map_or(i64::MAX, |v| v)
        };

    Ok(LatencyTransitionPlan {
        previous_total_latency: previous_plan.graph_total_latency,
        target_total_latency: target_plan.graph_total_latency,
        global_latency_delta,
        edge_deltas,
        buffer_resizes,
        transition_blocks,
        total_transition_blocks,
        glitch_free_in_place,
        target_plan,
    })
}

fn build_transition_schedule(
    old_total: u64,
    new_total: u64,
    max_abs_edge_delta: u64,
    config: &SmoothTransitionConfig,
) -> Vec<TransitionBlockStep> {
    if old_total == new_total && max_abs_edge_delta == 0 {
        return Vec::new();
    }

    let block_count: u64 = match config.strategy {
        TransitionStrategy::EqualPowerCrossfade | TransitionStrategy::LinearCrossfade => {
            if config.crossfade_samples == 0 {
                1
            } else {
                config
                    .crossfade_samples
                    .div_ceil(config.block_size_samples)
                    .max(1)
            }
        }
        TransitionStrategy::BlockQuantizedStep => {
            let max_delta = max_abs_edge_delta.max(old_total.abs_diff(new_total));
            max_delta.div_ceil(config.max_slew_samples_per_block).max(1)
        }
    };

    let mut steps: Vec<TransitionBlockStep> = Vec::with_capacity(block_count as usize);
    let mut current_delay = old_total;

    for idx in 0..block_count {
        let progress = (idx + 1) as f64 / block_count as f64;
        match config.strategy {
            TransitionStrategy::EqualPowerCrossfade => {
                let angle = progress * std::f64::consts::FRAC_PI_2;
                let new_bps =
                    ((angle.sin() * f64::from(GAIN_BPS_SCALE)).round() as u32).min(GAIN_BPS_SCALE);
                let old_bps =
                    ((angle.cos() * f64::from(GAIN_BPS_SCALE)).round() as u32).min(GAIN_BPS_SCALE);
                let interp = interpolate_u64(old_total, new_total, progress);
                steps.push(TransitionBlockStep {
                    block_index: idx,
                    old_tap_gain_bps: old_bps,
                    new_tap_gain_bps: new_bps,
                    interpolated_delay_samples: interp,
                    dual_tap_active: idx + 1 < block_count,
                });
            }
            TransitionStrategy::LinearCrossfade => {
                let new_bps =
                    ((progress * f64::from(GAIN_BPS_SCALE)).round() as u32).min(GAIN_BPS_SCALE);
                let old_bps = GAIN_BPS_SCALE.saturating_sub(new_bps);
                let interp = interpolate_u64(old_total, new_total, progress);
                steps.push(TransitionBlockStep {
                    block_index: idx,
                    old_tap_gain_bps: old_bps,
                    new_tap_gain_bps: new_bps,
                    interpolated_delay_samples: interp,
                    dual_tap_active: idx + 1 < block_count,
                });
            }
            TransitionStrategy::BlockQuantizedStep => {
                if current_delay < new_total {
                    let step = (new_total - current_delay).min(config.max_slew_samples_per_block);
                    current_delay += step;
                } else if current_delay > new_total {
                    let step = (current_delay - new_total).min(config.max_slew_samples_per_block);
                    current_delay -= step;
                }
                steps.push(TransitionBlockStep {
                    block_index: idx,
                    old_tap_gain_bps: 0,
                    new_tap_gain_bps: GAIN_BPS_SCALE,
                    interpolated_delay_samples: current_delay,
                    dual_tap_active: false,
                });
            }
        }
    }

    steps
}

fn interpolate_u64(start: u64, end: u64, progress: f64) -> u64 {
    if end >= start {
        let diff = (end - start) as f64;
        start.saturating_add((diff * progress).round() as u64)
    } else {
        let diff = (start - end) as f64;
        start.saturating_sub((diff * progress).round() as u64)
    }
}

pub fn collect_critical_latency_path(
    graph: &AudioGraphSpec,
    plan: &PdcBalancePlan,
    target_node: AudioNodeId,
) -> Result<Vec<AudioNodeId>, PdcError> {
    if !graph.nodes.contains_key(&target_node) {
        return Err(PdcError::UnknownNode(target_node));
    }

    let mut incoming: BTreeMap<AudioNodeId, Vec<AudioNodeId>> = BTreeMap::new();
    for edge in graph.edges.values() {
        if edge.enabled {
            incoming.entry(edge.to).or_default().push(edge.from);
        }
    }

    let mut path_rev: VecDeque<AudioNodeId> = VecDeque::new();
    let mut cursor = target_node;
    let mut visited: BTreeSet<AudioNodeId> = BTreeSet::new();

    while visited.insert(cursor) {
        path_rev.push_front(cursor);
        let Some(preds) = incoming.get(&cursor) else {
            break;
        };
        let mut best_pred: Option<(AudioNodeId, u64)> = None;
        for &pred in preds {
            let pred_out = plan
                .node_latencies
                .get(&pred)
                .map(|n| n.output_latency)
                .map_or(0, |v| v);
            let replace = match best_pred {
                None => true,
                Some((best_id, best_lat)) => {
                    pred_out > best_lat || (pred_out == best_lat && pred < best_id)
                }
            };
            if replace {
                best_pred = Some((pred, pred_out));
            }
        }
        match best_pred {
            Some((next_id, _)) => cursor = next_id,
            None => break,
        }
    }

    Ok(path_rev.into_iter().collect())
}

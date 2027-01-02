use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

const MAX_GRAPH_NODES: usize = 65_536;
const MAX_GRAPH_EDGES: usize = 262_144;
const MAX_EXACT_MIN_CUT_EDGES: usize = 12;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EdgeId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WaveIndex(pub usize);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WorkerLaneId(pub usize);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NodeKind {
    AudioInput,
    InstrumentGenerator,
    EffectProcessor,
    MixerBus,
    SidechainDetector,
    MeteringProbe,
    MasterOutput,
    HardwareSend,
}

impl NodeKind {
    pub fn is_sink(self) -> bool {
        matches!(self, Self::MasterOutput | Self::HardwareSend)
    }

    pub fn is_probe(self) -> bool {
        matches!(self, Self::MeteringProbe)
    }

    pub fn is_source_producer(self) -> bool {
        matches!(self, Self::AudioInput | Self::InstrumentGenerator)
    }

    pub fn canonical_rank(self) -> u8 {
        self as u8
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NodeRunState {
    Active,
    Muted,
    Bypassed,
    IdleSilent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EdgeKind {
    MainAudio,
    AuxSend,
    SidechainVirtual,
    ControlModulation,
    ExplicitFeedbackDelay,
}

impl EdgeKind {
    pub fn is_static_dag_edge(self) -> bool {
        !matches!(self, Self::ExplicitFeedbackDelay)
    }

    pub fn is_sidechain_virtual(self) -> bool {
        matches!(self, Self::SidechainVirtual)
    }

    pub fn default_cut_penalty(self) -> u64 {
        match self {
            Self::SidechainVirtual => 10,
            Self::ControlModulation => 20,
            Self::AuxSend => 40,
            Self::MainAudio => 100,
            Self::ExplicitFeedbackDelay => 0,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MainAudio => "主音频通路",
            Self::AuxSend => "辅助发送通路",
            Self::SidechainVirtual => "侧链虚依赖边",
            Self::ControlModulation => "控制调制边",
            Self::ExplicitFeedbackDelay => "显式延迟反馈边",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SidechainTapPoint {
    PreInsert,
    PostInsert,
    PreFader,
    PostFader,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FeedbackPolicy {
    StrictReject,
    DemoteSidechainOnly,
    AutoBreakMinCut,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CullReason {
    DisconnectedFromSink,
    SilentInputAndTailDrained,
    MutedTerminalBranch,
    BypassedDeadBranch,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GraphSpecError {
    DuplicateNodeId(NodeId),
    DuplicateEdgeId(EdgeId),
    MissingEndpoint {
        edge_id: EdgeId,
        node_id: NodeId,
    },
    SelfLoopForbidden {
        edge_id: EdgeId,
        node_id: NodeId,
    },
    InvalidParameter(String),
    InvalidSchedulerConfig(String),
    StaticFeedbackCycleDetected {
        scc_count: usize,
        cut_edge_count: usize,
        summary_zh: String,
    },
    InvariantVerificationFailed {
        violation_count: usize,
        first_message_zh: String,
    },
}

impl fmt::Display for GraphSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateNodeId(id) => write!(f, "节点标识重复：节点 {} 已存在", id.0),
            Self::DuplicateEdgeId(id) => write!(f, "连接边标识重复：边 {} 已存在", id.0),
            Self::MissingEndpoint { edge_id, node_id } => {
                write!(f, "连接边 {} 引用了不存在的节点 {}", edge_id.0, node_id.0)
            }
            Self::SelfLoopForbidden { edge_id, node_id } => {
                write!(
                    f,
                    "连接边 {} 在节点 {} 上形成零延迟自环，请改用显式反馈延迟边",
                    edge_id.0, node_id.0
                )
            }
            Self::InvalidParameter(msg) => write!(f, "图参数非法：{}", msg),
            Self::InvalidSchedulerConfig(msg) => write!(f, "调度器配置非法：{}", msg),
            Self::StaticFeedbackCycleDetected {
                scc_count,
                cut_edge_count,
                summary_zh,
            } => {
                write!(
                    f,
                    "检测到 {} 个静态反馈环分量（最小割边 {} 条）：{}",
                    scc_count, cut_edge_count, summary_zh
                )
            }
            Self::InvariantVerificationFailed {
                violation_count,
                first_message_zh,
            } => {
                write!(
                    f,
                    "执行计划不变量校验失败（共 {} 项）：{}",
                    violation_count, first_message_zh
                )
            }
        }
    }
}

impl std::error::Error for GraphSpecError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioNodeSpec {
    pub id: NodeId,
    pub name: String,
    pub kind: NodeKind,
    pub run_state: NodeRunState,
    pub input_channels: u16,
    pub output_channels: u16,
    pub estimated_dsp_us: u32,
    pub silent_blocks: u32,
    pub tail_samples_remaining: u64,
    pub priority_tier: u8,
    pub pin_to_main_thread: bool,
}

impl AudioNodeSpec {
    pub fn new(id: NodeId, name: impl Into<String>, kind: NodeKind) -> Self {
        Self {
            id,
            name: name.into(),
            kind,
            run_state: NodeRunState::Active,
            input_channels: if kind.is_source_producer() { 0 } else { 2 },
            output_channels: if kind.is_probe() { 0 } else { 2 },
            estimated_dsp_us: 100,
            silent_blocks: 0,
            tail_samples_remaining: 0,
            priority_tier: 10,
            pin_to_main_thread: kind.is_sink(),
        }
    }

    pub fn with_dsp_us(mut self, dsp_us: u32) -> Self {
        self.estimated_dsp_us = dsp_us;
        self
    }

    pub fn with_run_state(mut self, state: NodeRunState) -> Self {
        self.run_state = state;
        self
    }

    pub fn with_silence(mut self, silent_blocks: u32, tail_samples_remaining: u64) -> Self {
        self.silent_blocks = silent_blocks;
        self.tail_samples_remaining = tail_samples_remaining;
        self
    }

    pub fn with_channels(mut self, input_channels: u16, output_channels: u16) -> Self {
        self.input_channels = input_channels;
        self.output_channels = output_channels;
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioEdgeSpec {
    pub id: EdgeId,
    pub from: NodeId,
    pub to: NodeId,
    pub kind: EdgeKind,
    pub channel_width: u16,
    pub cut_weight: u64,
    pub sidechain_tap: Option<SidechainTapPoint>,
    pub allow_one_block_fallback: bool,
    pub delay_blocks: u32,
}

impl AudioEdgeSpec {
    pub fn audio(id: EdgeId, from: NodeId, to: NodeId, kind: EdgeKind) -> Self {
        Self {
            id,
            from,
            to,
            kind,
            channel_width: 2,
            cut_weight: kind.default_cut_penalty(),
            sidechain_tap: kind
                .is_sidechain_virtual()
                .then_some(SidechainTapPoint::PostFader),
            allow_one_block_fallback: matches!(
                kind,
                EdgeKind::SidechainVirtual | EdgeKind::AuxSend | EdgeKind::ControlModulation
            ),
            delay_blocks: u32::from(matches!(kind, EdgeKind::ExplicitFeedbackDelay)),
        }
    }

    pub fn sidechain(
        id: EdgeId,
        from: NodeId,
        to: NodeId,
        tap: SidechainTapPoint,
        allow_one_block_fallback: bool,
    ) -> Self {
        Self {
            id,
            from,
            to,
            kind: EdgeKind::SidechainVirtual,
            channel_width: 2,
            cut_weight: EdgeKind::SidechainVirtual.default_cut_penalty(),
            sidechain_tap: Some(tap),
            allow_one_block_fallback,
            delay_blocks: 0,
        }
    }

    pub fn with_cut_weight(mut self, weight: u64) -> Self {
        self.cut_weight = weight;
        self
    }

    pub fn with_fallback(mut self, allow: bool) -> Self {
        self.allow_one_block_fallback = allow;
        self
    }

    pub fn effective_cut_cost(&self) -> u64 {
        let base = if self.cut_weight == 0 {
            self.kind.default_cut_penalty().max(1)
        } else {
            self.cut_weight
        };
        base.saturating_add(if self.allow_one_block_fallback { 0 } else { 50 })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SchedulerConfig {
    pub max_workers: usize,
    pub idle_cull_threshold_blocks: u32,
    pub feedback_policy: FeedbackPolicy,
    pub max_cycles_to_diagnose: usize,
    pub enable_idle_culling: bool,
    pub preserve_metering_probes: bool,
    pub target_block_budget_us: u64,
}

impl Default for SchedulerConfig {
    fn default() -> Self {
        Self {
            max_workers: 4,
            idle_cull_threshold_blocks: 16,
            feedback_policy: FeedbackPolicy::StrictReject,
            max_cycles_to_diagnose: 16,
            enable_idle_culling: true,
            preserve_metering_probes: true,
            target_block_budget_us: 2_500,
        }
    }
}

impl SchedulerConfig {
    pub fn validate(&self) -> Result<(), GraphSpecError> {
        if self.max_workers == 0 || self.max_workers > 256 {
            return Err(GraphSpecError::InvalidSchedulerConfig(format!(
                "并行工作线程数 {} 超出允许范围 1..=256",
                self.max_workers
            )));
        }
        if self.max_cycles_to_diagnose == 0 || self.target_block_budget_us == 0 {
            return Err(GraphSpecError::InvalidSchedulerConfig(
                "最大环路诊断条数与时间预算均必须大于 0".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AudioGraphSpec {
    nodes: BTreeMap<NodeId, AudioNodeSpec>,
    edges: BTreeMap<EdgeId, AudioEdgeSpec>,
}

impl AudioGraphSpec {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn nodes(&self) -> &BTreeMap<NodeId, AudioNodeSpec> {
        &self.nodes
    }

    pub fn edges(&self) -> &BTreeMap<EdgeId, AudioEdgeSpec> {
        &self.edges
    }

    pub fn add_node(&mut self, node: AudioNodeSpec) -> Result<(), GraphSpecError> {
        if self.nodes.len() >= MAX_GRAPH_NODES {
            return Err(GraphSpecError::InvalidParameter(
                "节点数超过图容量上限".to_string(),
            ));
        }
        if self.nodes.contains_key(&node.id) {
            return Err(GraphSpecError::DuplicateNodeId(node.id));
        }
        if node.input_channels > 64 || node.output_channels > 64 {
            return Err(GraphSpecError::InvalidParameter(format!(
                "节点 {} 声道数超限",
                node.id.0
            )));
        }
        self.nodes.insert(node.id, node);
        Ok(())
    }

    pub fn add_edge(&mut self, edge: AudioEdgeSpec) -> Result<(), GraphSpecError> {
        if self.edges.len() >= MAX_GRAPH_EDGES {
            return Err(GraphSpecError::InvalidParameter(
                "连接边数超过图容量上限".to_string(),
            ));
        }
        if self.edges.contains_key(&edge.id) {
            return Err(GraphSpecError::DuplicateEdgeId(edge.id));
        }
        for endpoint in [edge.from, edge.to] {
            if !self.nodes.contains_key(&endpoint) {
                return Err(GraphSpecError::MissingEndpoint {
                    edge_id: edge.id,
                    node_id: endpoint,
                });
            }
        }
        if edge.channel_width == 0 || edge.channel_width > 64 {
            return Err(GraphSpecError::InvalidParameter(format!(
                "边 {} 声道宽非法",
                edge.id.0
            )));
        }
        if edge.kind.is_sidechain_virtual() && edge.sidechain_tap.is_none() {
            return Err(GraphSpecError::InvalidParameter(format!(
                "侧链边 {} 缺少抽头",
                edge.id.0
            )));
        }
        if matches!(edge.kind, EdgeKind::ExplicitFeedbackDelay) && edge.delay_blocks == 0 {
            return Err(GraphSpecError::InvalidParameter(format!(
                "反馈延迟边 {} 延迟块数非法",
                edge.id.0
            )));
        }
        if edge.from == edge.to && edge.kind.is_static_dag_edge() {
            return Err(GraphSpecError::SelfLoopForbidden {
                edge_id: edge.id,
                node_id: edge.from,
            });
        }
        self.edges.insert(edge.id, edge);
        Ok(())
    }

    pub fn remove_node(&mut self, node_id: NodeId) -> Option<AudioNodeSpec> {
        let removed = self.nodes.remove(&node_id)?;
        self.edges
            .retain(|_, e| e.from != node_id && e.to != node_id);
        Some(removed)
    }

    pub fn set_node_run_state(
        &mut self,
        node_id: NodeId,
        state: NodeRunState,
    ) -> Result<(), GraphSpecError> {
        let Some(node) = self.nodes.get_mut(&node_id) else {
            return Err(GraphSpecError::MissingEndpoint {
                edge_id: EdgeId(0),
                node_id,
            });
        };
        node.run_state = state;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StronglyConnectedComponent {
    pub nodes: Vec<NodeId>,
    pub internal_edges: Vec<EdgeId>,
    pub is_self_loop: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CutEdgeCandidate {
    pub edge_id: EdgeId,
    pub from: NodeId,
    pub to: NodeId,
    pub kind: EdgeKind,
    pub effective_cost: u64,
    pub can_demote_to_delay: bool,
    pub reason_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeedbackDiagnosis {
    pub has_cycles: bool,
    pub sccs: Vec<StronglyConnectedComponent>,
    pub sample_cycles: Vec<Vec<EdgeId>>,
    pub min_cut_edges: Vec<CutEdgeCandidate>,
    pub total_min_cut_cost: u64,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SidechainBinding {
    pub edge_id: EdgeId,
    pub source_node: NodeId,
    pub detector_node: NodeId,
    pub tap_point: SidechainTapPoint,
    pub demoted_to_delay: bool,
    pub delay_blocks: u32,
    pub channel_width: u16,
    pub status_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SidechainAnalysis {
    pub bindings: Vec<SidechainBinding>,
    pub active_virtual_count: usize,
    pub demoted_fallback_count: usize,
    pub tap_warnings_zh: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CulledNodeRecord {
    pub node_id: NodeId,
    pub reason: CullReason,
    pub saved_dsp_us: u32,
    pub detail_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdleCullingReport {
    pub active_nodes: BTreeSet<NodeId>,
    pub culled_nodes: BTreeMap<NodeId, CulledNodeRecord>,
    pub total_dsp_us: u64,
    pub active_dsp_us: u64,
    pub saved_dsp_us: u64,
    pub cull_ratio_bps: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkerLaneAssignment {
    pub lane_id: WorkerLaneId,
    pub nodes: Vec<NodeId>,
    pub total_dsp_us: u64,
    pub main_thread_only: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WavefrontStage {
    pub wave_index: WaveIndex,
    pub nodes: Vec<NodeId>,
    pub lanes: Vec<WorkerLaneAssignment>,
    pub stage_dsp_sum_us: u64,
    pub stage_makespan_us: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionPlan {
    pub topological_order: Vec<NodeId>,
    pub node_wave_map: BTreeMap<NodeId, WaveIndex>,
    pub node_exec_pos: BTreeMap<NodeId, usize>,
    pub wavefronts: Vec<WavefrontStage>,
    pub feedback_delay_breaks: Vec<CutEdgeCandidate>,
    pub sidechain_analysis: SidechainAnalysis,
    pub culling_report: IdleCullingReport,
    pub estimated_makespan_us: u64,
    pub total_active_dsp_us: u64,
    pub parallel_speedup_x100: u32,
    pub within_block_budget: bool,
    pub plan_fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvariantViolation {
    pub code: &'static str,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvariantCheckReport {
    pub passed: bool,
    pub checked_invariants: usize,
    pub violations: Vec<InvariantViolation>,
}

struct TarjanState {
    next_index: usize,
    indices: BTreeMap<NodeId, usize>,
    lowlinks: BTreeMap<NodeId, usize>,
    stack: Vec<NodeId>,
    on_stack: BTreeSet<NodeId>,
    raw_sccs: Vec<Vec<NodeId>>,
}

impl TarjanState {
    fn strong_connect(&mut self, v: NodeId, adj: &BTreeMap<NodeId, Vec<(NodeId, EdgeId)>>) {
        let idx = self.next_index;
        self.next_index += 1;
        self.indices.insert(v, idx);
        self.lowlinks.insert(v, idx);
        self.stack.push(v);
        self.on_stack.insert(v);
        if let Some(neighbors) = adj.get(&v) {
            for &(w, _) in neighbors {
                if !self.indices.contains_key(&w) {
                    self.strong_connect(w, adj);
                    let lw = self.lowlinks.get(&w).copied().unwrap_or(idx);
                    if let Some(lv) = self.lowlinks.get_mut(&v) {
                        *lv = (*lv).min(lw);
                    }
                } else if self.on_stack.contains(&w) {
                    let iw = self.indices.get(&w).copied().unwrap_or(idx);
                    if let Some(lv) = self.lowlinks.get_mut(&v) {
                        *lv = (*lv).min(iw);
                    }
                }
            }
        }
        if self.lowlinks.get(&v) == self.indices.get(&v) {
            let mut comp = Vec::new();
            while let Some(w) = self.stack.pop() {
                self.on_stack.remove(&w);
                comp.push(w);
                if w == v {
                    break;
                }
            }
            comp.sort();
            self.raw_sccs.push(comp);
        }
    }
}

fn build_static_adjacency(
    graph: &AudioGraphSpec,
    excluded_edges: &BTreeSet<EdgeId>,
    allowed_nodes: Option<&BTreeSet<NodeId>>,
) -> BTreeMap<NodeId, Vec<(NodeId, EdgeId)>> {
    let mut adj: BTreeMap<NodeId, Vec<(NodeId, EdgeId)>> = graph
        .nodes
        .keys()
        .copied()
        .filter(|nid| allowed_nodes.is_none_or(|a| a.contains(nid)))
        .map(|nid| (nid, Vec::new()))
        .collect();
    for edge in graph.edges.values() {
        if !edge.kind.is_static_dag_edge() || excluded_edges.contains(&edge.id) {
            continue;
        }
        if allowed_nodes.is_some_and(|a| !a.contains(&edge.from) || !a.contains(&edge.to)) {
            continue;
        }
        if let Some(list) = adj.get_mut(&edge.from) {
            list.push((edge.to, edge.id));
        }
    }
    for list in adj.values_mut() {
        list.sort();
    }
    adj
}

fn node_sort_key(graph: &AudioGraphSpec, id: NodeId) -> (u8, u8, NodeId) {
    graph
        .nodes
        .get(&id)
        .map(|n| (n.priority_tier, n.kind.canonical_rank(), id))
        .unwrap_or((u8::MAX, u8::MAX, id))
}

fn kahn_topological_layers(
    graph: &AudioGraphSpec,
    excluded_edges: &BTreeSet<EdgeId>,
    allowed_nodes: Option<&BTreeSet<NodeId>>,
) -> Result<(Vec<NodeId>, Vec<Vec<NodeId>>), GraphSpecError> {
    let adj = build_static_adjacency(graph, excluded_edges, allowed_nodes);
    let mut in_deg: BTreeMap<NodeId, usize> = adj.keys().map(|&nid| (nid, 0)).collect();
    for &(to, _) in adj.values().flatten() {
        *in_deg.entry(to).or_insert(0) += 1;
    }
    let mut ready: BTreeSet<(u8, u8, NodeId)> = in_deg
        .iter()
        .filter(|&(_, &deg)| deg == 0)
        .map(|(&nid, _)| node_sort_key(graph, nid))
        .collect();
    let mut topo = Vec::with_capacity(adj.len());
    let mut layers = Vec::new();
    while !ready.is_empty() {
        let wave: Vec<NodeId> = ready.iter().map(|&(_, _, id)| id).collect();
        ready.clear();
        let mut next_ready = BTreeSet::new();
        for &u in &wave {
            topo.push(u);
            if let Some(neighbors) = adj.get(&u) {
                for &(v, _) in neighbors {
                    if let Some(deg) = in_deg.get_mut(&v) {
                        *deg = deg.saturating_sub(1);
                        if *deg == 0 {
                            next_ready.insert(node_sort_key(graph, v));
                        }
                    }
                }
            }
        }
        layers.push(wave);
        ready = next_ready;
    }
    if topo.len() != adj.len() {
        return Err(GraphSpecError::StaticFeedbackCycleDetected {
            scc_count: 1,
            cut_edge_count: 1,
            summary_zh: "Kahn 拓扑排序未能覆盖全部节点，图中存在静态反馈环".to_string(),
        });
    }
    Ok((topo, layers))
}

fn find_cyclic_sccs(
    graph: &AudioGraphSpec,
    excluded: &BTreeSet<EdgeId>,
) -> Vec<StronglyConnectedComponent> {
    let adj = build_static_adjacency(graph, excluded, None);
    let mut st = TarjanState {
        next_index: 0,
        indices: BTreeMap::new(),
        lowlinks: BTreeMap::new(),
        stack: Vec::new(),
        on_stack: BTreeSet::new(),
        raw_sccs: Vec::new(),
    };
    for &nid in graph.nodes.keys() {
        if !st.indices.contains_key(&nid) {
            st.strong_connect(nid, &adj);
        }
    }
    let mut out = Vec::new();
    for comp in st.raw_sccs {
        let set: BTreeSet<NodeId> = comp.iter().copied().collect();
        let mut internal_edges: Vec<EdgeId> = graph
            .edges
            .values()
            .filter(|e| {
                e.kind.is_static_dag_edge()
                    && !excluded.contains(&e.id)
                    && set.contains(&e.from)
                    && set.contains(&e.to)
            })
            .map(|e| e.id)
            .collect();
        internal_edges.sort();
        let is_self_loop = comp.len() == 1 && !internal_edges.is_empty();
        if comp.len() > 1 || is_self_loop {
            out.push(StronglyConnectedComponent {
                nodes: comp,
                internal_edges,
                is_self_loop,
            });
        }
    }
    out.sort_by(|a, b| a.nodes.cmp(&b.nodes));
    out
}

fn find_shortest_cycle_in_scc(
    graph: &AudioGraphSpec,
    scc: &StronglyConnectedComponent,
    excluded: &BTreeSet<EdgeId>,
) -> Option<Vec<EdgeId>> {
    let allowed: BTreeSet<NodeId> = scc.nodes.iter().copied().collect();
    let adj = build_static_adjacency(graph, excluded, Some(&allowed));
    for &start in &scc.nodes {
        let mut parent: BTreeMap<NodeId, (NodeId, EdgeId)> = BTreeMap::new();
        let mut q = VecDeque::from([start]);
        while let Some(curr) = q.pop_front() {
            for &(next, eid) in adj.get(&curr).into_iter().flatten() {
                if next == start {
                    let mut path = vec![eid];
                    let mut cur = curr;
                    while cur != start {
                        if let Some(&(prev, peid)) = parent.get(&cur) {
                            path.push(peid);
                            cur = prev;
                        } else {
                            break;
                        }
                    }
                    path.reverse();
                    return Some(path);
                }
                if next != start && !parent.contains_key(&next) {
                    parent.insert(next, (curr, eid));
                    q.push_back(next);
                }
            }
        }
    }
    None
}

fn solve_min_cut_for_scc(graph: &AudioGraphSpec, scc: &StronglyConnectedComponent) -> Vec<EdgeId> {
    let allowed: BTreeSet<NodeId> = scc.nodes.iter().copied().collect();
    let mut edges_sorted: Vec<(u64, EdgeId)> = scc
        .internal_edges
        .iter()
        .filter_map(|&eid| graph.edges.get(&eid).map(|e| (e.effective_cut_cost(), eid)))
        .collect();
    edges_sorted.sort();
    if edges_sorted.len() <= MAX_EXACT_MIN_CUT_EDGES {
        let total_masks = 1usize << edges_sorted.len();
        let mut best: Option<(u64, usize, Vec<EdgeId>)> = None;
        for mask in 1..total_masks {
            let mut cost = 0u64;
            let mut removed = BTreeSet::new();
            for (bit, &(c, eid)) in edges_sorted.iter().enumerate() {
                if (mask & (1usize << bit)) != 0 {
                    cost = cost.saturating_add(c);
                    removed.insert(eid);
                }
            }
            if best
                .as_ref()
                .is_some_and(|b| cost > b.0 || (cost == b.0 && removed.len() > b.1))
            {
                continue;
            }
            if kahn_topological_layers(graph, &removed, Some(&allowed)).is_ok() {
                let cand = (cost, removed.len(), removed.into_iter().collect::<Vec<_>>());
                if best.as_ref().is_none_or(|b| cand < *b) {
                    best = Some(cand);
                }
            }
        }
        return best.map(|b| b.2).unwrap_or_default();
    }
    let mut chosen = BTreeSet::new();
    while let Some(cycle) = find_shortest_cycle_in_scc(graph, scc, &chosen) {
        if let Some((_, eid)) = cycle
            .iter()
            .filter_map(|&id| graph.edges.get(&id).map(|e| (e.effective_cut_cost(), id)))
            .min()
        {
            chosen.insert(eid);
        } else {
            break;
        }
    }
    chosen.into_iter().collect()
}

pub fn diagnose_static_feedback(graph: &AudioGraphSpec, max_cycles: usize) -> FeedbackDiagnosis {
    let empty = BTreeSet::new();
    let sccs = find_cyclic_sccs(graph, &empty);
    if sccs.is_empty() {
        return FeedbackDiagnosis {
            has_cycles: false,
            sccs,
            sample_cycles: Vec::new(),
            min_cut_edges: Vec::new(),
            total_min_cut_cost: 0,
            summary_zh: "音频路由图满足严格有向无环约束，未检测到静态反馈环".to_string(),
        };
    }
    let mut sample_cycles = Vec::new();
    let mut min_cut_edges = Vec::new();
    let mut total_min_cut_cost = 0u64;
    for scc in &sccs {
        if sample_cycles.len() < max_cycles {
            if let Some(cycle) = find_shortest_cycle_in_scc(graph, scc, &empty) {
                sample_cycles.push(cycle);
            }
        }
        for eid in solve_min_cut_for_scc(graph, scc) {
            if let Some(edge) = graph.edges.get(&eid) {
                let cost = edge.effective_cut_cost();
                total_min_cut_cost = total_min_cut_cost.saturating_add(cost);
                let action = if edge.allow_one_block_fallback {
                    "可降级为 1 块延迟反馈边"
                } else {
                    "需人工断开重构"
                };
                min_cut_edges.push(CutEdgeCandidate {
                    edge_id: edge.id,
                    from: edge.from,
                    to: edge.to,
                    kind: edge.kind,
                    effective_cost: cost,
                    can_demote_to_delay: edge.allow_one_block_fallback,
                    reason_zh: format!(
                        "{} {}（{} -> {}）为最小割边，{}",
                        edge.kind.label_zh(),
                        edge.id.0,
                        edge.from.0,
                        edge.to.0,
                        action
                    ),
                });
            }
        }
    }
    min_cut_edges.sort_by_key(|c| (c.effective_cost, c.edge_id));
    let summary_zh = format!(
        "发现 {} 个反馈强连通分量、{} 条代表环路，最小割集 {} 条边（总代价 {}）",
        sccs.len(),
        sample_cycles.len(),
        min_cut_edges.len(),
        total_min_cut_cost
    );
    FeedbackDiagnosis {
        has_cycles: true,
        sccs,
        sample_cycles,
        min_cut_edges,
        total_min_cut_cost,
        summary_zh,
    }
}

fn resolve_feedback_breaks(
    graph: &AudioGraphSpec,
    config: &SchedulerConfig,
) -> Result<(BTreeSet<EdgeId>, Vec<CutEdgeCandidate>), GraphSpecError> {
    let diag = diagnose_static_feedback(graph, config.max_cycles_to_diagnose);
    if !diag.has_cycles {
        return Ok((BTreeSet::new(), Vec::new()));
    }
    let mut demoted_ids = BTreeSet::new();
    let mut records = Vec::new();
    match config.feedback_policy {
        FeedbackPolicy::StrictReject => {
            return Err(GraphSpecError::StaticFeedbackCycleDetected {
                scc_count: diag.sccs.len(),
                cut_edge_count: diag.min_cut_edges.len(),
                summary_zh: diag.summary_zh,
            });
        }
        FeedbackPolicy::DemoteSidechainOnly => {
            for cand in &diag.min_cut_edges {
                if cand.kind.is_sidechain_virtual() && cand.can_demote_to_delay {
                    demoted_ids.insert(cand.edge_id);
                    records.push(cand.clone());
                }
            }
        }
        FeedbackPolicy::AutoBreakMinCut => {
            for cand in &diag.min_cut_edges {
                if !cand.can_demote_to_delay {
                    return Err(GraphSpecError::StaticFeedbackCycleDetected {
                        scc_count: diag.sccs.len(),
                        cut_edge_count: diag.min_cut_edges.len(),
                        summary_zh: format!("最小割边 {} 禁止自动延迟破环", cand.edge_id.0),
                    });
                }
                demoted_ids.insert(cand.edge_id);
                records.push(cand.clone());
            }
        }
    }
    if kahn_topological_layers(graph, &demoted_ids, None).is_err() {
        return Err(GraphSpecError::StaticFeedbackCycleDetected {
            scc_count: diag.sccs.len(),
            cut_edge_count: diag.min_cut_edges.len(),
            summary_zh: format!("按策略破环后仍存在残留环路：{}", diag.summary_zh),
        });
    }
    Ok((demoted_ids, records))
}

fn analyze_sidechains(
    graph: &AudioGraphSpec,
    demoted_edges: &BTreeSet<EdgeId>,
    active_nodes: &BTreeSet<NodeId>,
) -> SidechainAnalysis {
    let mut bindings = Vec::new();
    let mut active_virtual_count = 0usize;
    let mut demoted_fallback_count = 0usize;
    let mut tap_warnings_zh = Vec::new();
    for edge in graph
        .edges
        .values()
        .filter(|e| e.kind.is_sidechain_virtual())
    {
        let tap = edge.sidechain_tap.unwrap_or(SidechainTapPoint::PostFader);
        let is_demoted = demoted_edges.contains(&edge.id);
        let active = active_nodes.contains(&edge.from) && active_nodes.contains(&edge.to);
        if is_demoted {
            demoted_fallback_count += 1;
        } else if active {
            active_virtual_count += 1;
        }
        if let Some(src) = graph.nodes.get(&edge.from) {
            if src.output_channels > 0 && edge.channel_width > src.output_channels {
                tap_warnings_zh.push(format!(
                    "侧链边 {} 请求 {} 声道，超出源节点 {} 输出声道数 {}",
                    edge.id.0, edge.channel_width, src.id.0, src.output_channels
                ));
            }
        }
        let status_zh = if !active {
            "关联节点已剪枝休眠"
        } else if is_demoted {
            "已降级为 1 块延迟侧链回退边"
        } else {
            "零延迟侧链虚依赖生效"
        };
        bindings.push(SidechainBinding {
            edge_id: edge.id,
            source_node: edge.from,
            detector_node: edge.to,
            tap_point: tap,
            demoted_to_delay: is_demoted,
            delay_blocks: u32::from(is_demoted),
            channel_width: edge.channel_width,
            status_zh: status_zh.to_string(),
        });
    }
    SidechainAnalysis {
        bindings,
        active_virtual_count,
        demoted_fallback_count,
        tap_warnings_zh,
    }
}

fn compute_idle_culling(
    graph: &AudioGraphSpec,
    config: &SchedulerConfig,
    demoted_edges: &BTreeSet<EdgeId>,
    full_topo_order: &[NodeId],
) -> IdleCullingReport {
    let total_dsp_us: u64 = graph
        .nodes
        .values()
        .map(|n| u64::from(n.estimated_dsp_us))
        .sum();
    if !config.enable_idle_culling {
        return IdleCullingReport {
            active_nodes: graph.nodes.keys().copied().collect(),
            culled_nodes: BTreeMap::new(),
            total_dsp_us,
            active_dsp_us: total_dsp_us,
            saved_dsp_us: 0,
            cull_ratio_bps: 0,
        };
    }
    let mut rev_adj: BTreeMap<NodeId, Vec<NodeId>> = BTreeMap::new();
    let mut fwd_in: BTreeMap<NodeId, Vec<&AudioEdgeSpec>> = BTreeMap::new();
    for edge in graph.edges.values() {
        rev_adj.entry(edge.to).or_default().push(edge.from);
        if edge.kind.is_static_dag_edge() && !demoted_edges.contains(&edge.id) {
            fwd_in.entry(edge.to).or_default().push(edge);
        }
    }
    let mut reachable = BTreeSet::new();
    let mut q = VecDeque::new();
    for node in graph.nodes.values() {
        if (node.kind.is_sink() || (config.preserve_metering_probes && node.kind.is_probe()))
            && reachable.insert(node.id)
        {
            q.push_back(node.id);
        }
    }
    while let Some(curr) = q.pop_front() {
        for &p in rev_adj.get(&curr).into_iter().flatten() {
            if reachable.insert(p) {
                q.push_back(p);
            }
        }
    }
    let mut live_signal: BTreeMap<NodeId, bool> = BTreeMap::new();
    let mut culled_nodes = BTreeMap::new();
    let mut active_nodes = BTreeSet::new();
    for &nid in full_topo_order {
        let Some(node) = graph.nodes.get(&nid) else {
            continue;
        };
        let is_anchor =
            node.kind.is_sink() || (config.preserve_metering_probes && node.kind.is_probe());
        let has_in = fwd_in.get(&nid).is_some_and(|es| {
            es.iter()
                .any(|e| live_signal.get(&e.from).copied().unwrap_or(false))
        });
        let has_tail = node.tail_samples_remaining > 0;
        let reason = if !reachable.contains(&nid) {
            Some(CullReason::DisconnectedFromSink)
        } else if is_anchor {
            None
        } else {
            match node.run_state {
                NodeRunState::Muted if !has_tail => Some(CullReason::MutedTerminalBranch),
                NodeRunState::Bypassed if !has_in => Some(CullReason::BypassedDeadBranch),
                NodeRunState::IdleSilent if !has_in && !has_tail => {
                    Some(CullReason::SilentInputAndTailDrained)
                }
                NodeRunState::Active => {
                    let alive = if node.kind.is_source_producer() {
                        node.silent_blocks < config.idle_cull_threshold_blocks || has_tail
                    } else {
                        has_in || has_tail
                    };
                    (!alive).then_some(CullReason::SilentInputAndTailDrained)
                }
                _ => None,
            }
        };
        if let Some(r) = reason {
            live_signal.insert(nid, false);
            culled_nodes.insert(
                nid,
                CulledNodeRecord {
                    node_id: nid,
                    reason: r,
                    saved_dsp_us: node.estimated_dsp_us,
                    detail_zh: format!("节点 {} 已执行静默剪枝", nid.0),
                },
            );
        } else {
            live_signal.insert(nid, true);
            active_nodes.insert(nid);
        }
    }
    let mut wake_q: VecDeque<NodeId> = graph
        .edges
        .values()
        .filter(|e| {
            e.kind.is_sidechain_virtual()
                && !demoted_edges.contains(&e.id)
                && active_nodes.contains(&e.to)
                && !active_nodes.contains(&e.from)
                && reachable.contains(&e.from)
                && graph.nodes.get(&e.from).is_some_and(|n| {
                    n.run_state != NodeRunState::Muted
                        || !matches!(e.sidechain_tap, Some(SidechainTapPoint::PostFader))
                })
        })
        .map(|e| e.from)
        .collect();
    while let Some(wid) = wake_q.pop_front() {
        if active_nodes.insert(wid) {
            culled_nodes.remove(&wid);
            for e in fwd_in.get(&wid).into_iter().flatten() {
                if !active_nodes.contains(&e.from) && reachable.contains(&e.from) {
                    wake_q.push_back(e.from);
                }
            }
        }
    }
    let active_dsp_us: u64 = active_nodes
        .iter()
        .filter_map(|id| graph.nodes.get(id))
        .map(|n| u64::from(n.estimated_dsp_us))
        .sum();
    let saved_dsp_us = total_dsp_us.saturating_sub(active_dsp_us);
    let cull_ratio_bps = if total_dsp_us == 0 {
        0
    } else {
        ((saved_dsp_us.saturating_mul(10_000)) / total_dsp_us) as u32
    };
    IdleCullingReport {
        active_nodes,
        culled_nodes,
        total_dsp_us,
        active_dsp_us,
        saved_dsp_us,
        cull_ratio_bps,
    }
}

fn schedule_wavefront_stage(
    graph: &AudioGraphSpec,
    wave_index: WaveIndex,
    wave_nodes: &[NodeId],
    max_workers: usize,
) -> WavefrontStage {
    let mut main_pinned = Vec::new();
    let mut pool = Vec::new();
    for &nid in wave_nodes {
        let dsp = graph
            .nodes
            .get(&nid)
            .map(|n| u64::from(n.estimated_dsp_us))
            .unwrap_or(0);
        if graph.nodes.get(&nid).is_some_and(|n| n.pin_to_main_thread) {
            main_pinned.push((nid, dsp));
        } else {
            pool.push((nid, dsp));
        }
    }
    pool.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let lane_count = max_workers.max(1);
    let mut lane_loads = vec![0u64; lane_count];
    let mut lane_nodes: Vec<Vec<NodeId>> = vec![Vec::new(); lane_count];
    for &(nid, dsp) in &main_pinned {
        lane_nodes[0].push(nid);
        lane_loads[0] = lane_loads[0].saturating_add(dsp);
    }
    let start_lane = usize::from(!main_pinned.is_empty() && lane_count > 1);
    for (nid, dsp) in pool {
        let best = (start_lane..lane_count)
            .min_by_key(|&i| (lane_loads[i], i))
            .unwrap_or(start_lane);
        lane_nodes[best].push(nid);
        lane_loads[best] = lane_loads[best].saturating_add(dsp);
    }
    let mut lanes = Vec::new();
    let mut stage_dsp_sum_us = 0u64;
    let mut stage_makespan_us = 0u64;
    for (idx, nodes) in lane_nodes.into_iter().enumerate() {
        if nodes.is_empty() {
            continue;
        }
        let load = lane_loads[idx];
        stage_dsp_sum_us = stage_dsp_sum_us.saturating_add(load);
        stage_makespan_us = stage_makespan_us.max(load);
        lanes.push(WorkerLaneAssignment {
            lane_id: WorkerLaneId(idx),
            nodes,
            total_dsp_us: load,
            main_thread_only: idx == 0 && !main_pinned.is_empty(),
        });
    }
    WavefrontStage {
        wave_index,
        nodes: wave_nodes.to_vec(),
        lanes,
        stage_dsp_sum_us,
        stage_makespan_us,
    }
}

fn compute_plan_fingerprint(
    topo_order: &[NodeId],
    wavefronts: &[WavefrontStage],
    breaks: &[CutEdgeCandidate],
) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    let mut mix = |v: u64| {
        for b in v.to_le_bytes() {
            hash ^= u64::from(b);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
    };
    mix(topo_order.len() as u64);
    for nid in topo_order {
        mix(nid.0);
    }
    for wf in wavefronts {
        mix(wf.wave_index.0 as u64);
        for lane in &wf.lanes {
            mix(lane.lane_id.0 as u64);
            for nid in &lane.nodes {
                mix(nid.0);
            }
        }
    }
    for br in breaks {
        mix(br.edge_id.0);
    }
    hash
}

pub fn compile_audio_graph_plan(
    graph: &AudioGraphSpec,
    config: &SchedulerConfig,
) -> Result<ExecutionPlan, GraphSpecError> {
    config.validate()?;
    let (demoted_edges, feedback_delay_breaks) = resolve_feedback_breaks(graph, config)?;
    let (full_topo, _) = kahn_topological_layers(graph, &demoted_edges, None)?;
    let culling_report = compute_idle_culling(graph, config, &demoted_edges, &full_topo);
    let sidechain_analysis =
        analyze_sidechains(graph, &demoted_edges, &culling_report.active_nodes);
    let (active_topo, active_layers) =
        kahn_topological_layers(graph, &demoted_edges, Some(&culling_report.active_nodes))?;
    let node_exec_pos: BTreeMap<NodeId, usize> = active_topo
        .iter()
        .enumerate()
        .map(|(p, &n)| (n, p))
        .collect();
    let mut node_wave_map = BTreeMap::new();
    let mut wavefronts = Vec::with_capacity(active_layers.len());
    let mut estimated_makespan_us = 0u64;
    let mut total_active_dsp_us = 0u64;
    for (idx, layer_nodes) in active_layers.iter().enumerate() {
        let wave_idx = WaveIndex(idx);
        for &nid in layer_nodes {
            node_wave_map.insert(nid, wave_idx);
        }
        let stage = schedule_wavefront_stage(graph, wave_idx, layer_nodes, config.max_workers);
        estimated_makespan_us = estimated_makespan_us.saturating_add(stage.stage_makespan_us);
        total_active_dsp_us = total_active_dsp_us.saturating_add(stage.stage_dsp_sum_us);
        wavefronts.push(stage);
    }
    let parallel_speedup_x100 = if estimated_makespan_us == 0 {
        100
    } else {
        ((total_active_dsp_us.saturating_mul(100)) / estimated_makespan_us) as u32
    };
    let plan_fingerprint =
        compute_plan_fingerprint(&active_topo, &wavefronts, &feedback_delay_breaks);
    let plan = ExecutionPlan {
        topological_order: active_topo,
        node_wave_map,
        node_exec_pos,
        wavefronts,
        feedback_delay_breaks,
        sidechain_analysis,
        culling_report,
        estimated_makespan_us,
        total_active_dsp_us,
        parallel_speedup_x100,
        within_block_budget: estimated_makespan_us <= config.target_block_budget_us,
        plan_fingerprint,
    };
    let inv = verify_execution_plan_invariants(graph, config, &plan);
    if !inv.passed {
        let first_message_zh = inv
            .violations
            .first()
            .map(|v| v.message_zh.clone())
            .unwrap_or_else(|| "未知不变量违规".to_string());
        return Err(GraphSpecError::InvariantVerificationFailed {
            violation_count: inv.violations.len(),
            first_message_zh,
        });
    }
    Ok(plan)
}

pub fn verify_execution_plan_invariants(
    graph: &AudioGraphSpec,
    config: &SchedulerConfig,
    plan: &ExecutionPlan,
) -> InvariantCheckReport {
    let mut violations = Vec::new();
    let mut push = |code: &'static str, message_zh: String| {
        violations.push(InvariantViolation { code, message_zh })
    };
    let demoted: BTreeSet<EdgeId> = plan
        .feedback_delay_breaks
        .iter()
        .map(|b| b.edge_id)
        .collect();
    let mut seen_topo = BTreeSet::new();
    for &nid in &plan.topological_order {
        if !seen_topo.insert(nid) || !plan.culling_report.active_nodes.contains(&nid) {
            push(
                "INV_TOPO_MEMBERSHIP",
                format!("拓扑序节点 {} 重复或已被剪枝", nid.0),
            );
        }
    }
    if seen_topo.len() != plan.culling_report.active_nodes.len() {
        push(
            "INV_ACTIVE_COUNT_MISMATCH",
            "拓扑序列节点数与活跃节点集合不一致".to_string(),
        );
    }
    for edge in graph
        .edges
        .values()
        .filter(|e| e.kind.is_static_dag_edge() && !demoted.contains(&e.id))
    {
        if plan.culling_report.active_nodes.contains(&edge.from)
            && plan.culling_report.active_nodes.contains(&edge.to)
        {
            if plan.node_exec_pos.get(&edge.from) >= plan.node_exec_pos.get(&edge.to) {
                push(
                    "INV_TOPO_PRECEDENCE",
                    format!("依赖边 {} 违反拓扑先后序", edge.id.0),
                );
            }
            if plan.node_wave_map.get(&edge.from) >= plan.node_wave_map.get(&edge.to) {
                push(
                    "INV_WAVEFRONT_INDEPENDENCE",
                    format!("依赖边 {} 违反波次严格递增", edge.id.0),
                );
            }
        }
    }
    let mut seen_lanes = BTreeSet::new();
    for stage in &plan.wavefronts {
        let mut stage_nodes = BTreeSet::new();
        for lane in &stage.lanes {
            if lane.lane_id.0 >= config.max_workers {
                push(
                    "INV_WORKER_LANE_OVERFLOW",
                    format!(
                        "波次 {} 通道 {} 超出线程上限",
                        stage.wave_index.0, lane.lane_id.0
                    ),
                );
            }
            for &nid in &lane.nodes {
                if !stage_nodes.insert(nid) || !seen_lanes.insert(nid) {
                    push(
                        "INV_DUP_LANE_NODE",
                        format!("节点 {} 在波次通道中重复调度", nid.0),
                    );
                }
                if graph.nodes.get(&nid).is_some_and(|n| n.pin_to_main_thread)
                    && lane.lane_id.0 != 0
                {
                    push(
                        "INV_MAIN_THREAD_PIN_BROKEN",
                        format!("主线程节点 {} 未调度在 0 号通道", nid.0),
                    );
                }
            }
        }
        if stage_nodes.len() != stage.nodes.len() {
            push(
                "INV_STAGE_LANE_COVERAGE",
                format!("波次 {} 通道覆盖数不匹配", stage.wave_index.0),
            );
        }
    }
    if seen_lanes.len() != plan.topological_order.len() {
        push(
            "INV_GLOBAL_LANE_COVERAGE",
            "全局波次通道覆盖数与拓扑序列不一致".to_string(),
        );
    }
    for node in graph.nodes.values().filter(|n| n.kind.is_sink()) {
        if !plan.culling_report.active_nodes.contains(&node.id) {
            push(
                "INV_SINK_CULLED",
                format!("主输出节点 {} 被错误剪枝", node.id.0),
            );
        }
    }
    if compute_plan_fingerprint(
        &plan.topological_order,
        &plan.wavefronts,
        &plan.feedback_delay_breaks,
    ) != plan.plan_fingerprint
    {
        push(
            "INV_FINGERPRINT_TAMPERED",
            "执行计划确定性指纹校验失败".to_string(),
        );
    }
    InvariantCheckReport {
        passed: violations.is_empty(),
        checked_invariants: 6,
        violations,
    }
}

#[cfg(test)]
mod tests;

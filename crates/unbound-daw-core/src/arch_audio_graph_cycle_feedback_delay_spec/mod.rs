use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const SYNTHETIC_DELAY_NODE_ID_BASE: u32 = 1_000_000;
const MIN_POSITIVE_DB_FLOOR: f64 = 1.0e-12;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x00000100000001b3;

#[derive(Debug, Clone, PartialEq)]
pub enum GraphCycleSpecError {
    InvalidConfig(String),
    GraphStructureError(String),
    ReservedSyntheticNodeId {
        node_id: u32,
        reserved_base: u32,
    },
    InvalidGainValue {
        entity_label: String,
        value: f64,
    },
    StrictDagCycleDetected {
        scc_count: usize,
        sample_nodes: Vec<u32>,
    },
    UnannotatedFeedbackCycle {
        scc_id: u32,
        member_nodes: Vec<u32>,
    },
}

impl fmt::Display for GraphCycleSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(m) => write!(f, "配置参数非法：{}", m),
            Self::GraphStructureError(m) => write!(f, "音频路由图异常：{}", m),
            Self::ReservedSyntheticNodeId {
                node_id,
                reserved_base,
            } => {
                write!(f, "节点 {} 落入保留号段（>={}）", node_id, reserved_base)
            }
            Self::InvalidGainValue {
                entity_label,
                value,
            } => {
                write!(f, "{} 增益 {:?} 非法", entity_label, value)
            }
            Self::StrictDagCycleDetected {
                scc_count,
                sample_nodes,
            } => {
                write!(
                    f,
                    "严格无环图模式禁止反馈环，分量数 {}，节点：{:?}",
                    scc_count, sample_nodes
                )
            }
            Self::UnannotatedFeedbackCycle {
                scc_id,
                member_nodes,
            } => {
                write!(
                    f,
                    "强连通分量 {} 存在未标注回边环路：{:?}",
                    scc_id, member_nodes
                )
            }
        }
    }
}

impl Error for GraphCycleSpecError {}

fn gerr(msg: String) -> GraphCycleSpecError {
    GraphCycleSpecError::GraphStructureError(msg)
}

fn cerr(msg: &str) -> GraphCycleSpecError {
    GraphCycleSpecError::InvalidConfig(String::from(msg))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Critical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiagnosticCode {
    SelfLoopDetected,
    FeedbackCycleDetected,
    ImplicitBlockDelayInserted,
    StaticLoopGainNearUnity,
    StaticLoopGainExceeded,
    PdcExemptionApplied,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphCycleDiagnostic {
    pub code: DiagnosticCode,
    pub severity: DiagnosticSeverity,
    pub scc_id: Option<u32>,
    pub message: String,
}

fn add_diag(
    out: &mut Vec<GraphCycleDiagnostic>,
    code: DiagnosticCode,
    severity: DiagnosticSeverity,
    scc_id: Option<u32>,
    message: String,
) {
    out.push(GraphCycleDiagnostic {
        code,
        severity,
        scc_id,
        message,
    });
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FeedbackRoutingMode {
    StrictDag,
    AllowImplicitBlockDelay,
    RequireExplicitFeedbackEdge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BackEdgeSelectionPolicy {
    DeterministicLexicographic,
    LowestGainFirst,
    PreferExplicitFeedbackEdges,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BreakerProtectionConfig {
    pub max_static_loop_gain_linear: f64,
    pub peak_trip_threshold_linear: f64,
    pub soft_clip_ceiling_linear: f64,
    pub consecutive_overload_blocks_to_trip: u32,
    pub hold_blocks_before_recovery: u32,
    pub recovery_ramp_blocks: u32,
    pub dc_offset_trip_threshold: f64,
    pub trip_on_non_finite: bool,
    pub zero_delay_buffer_on_trip: bool,
}

impl Default for BreakerProtectionConfig {
    fn default() -> Self {
        Self {
            max_static_loop_gain_linear: 0.98,
            peak_trip_threshold_linear: 2.0,
            soft_clip_ceiling_linear: 1.0,
            consecutive_overload_blocks_to_trip: 2,
            hold_blocks_before_recovery: 8,
            recovery_ramp_blocks: 4,
            dc_offset_trip_threshold: 0.5,
            trip_on_non_finite: true,
            zero_delay_buffer_on_trip: true,
        }
    }
}

impl BreakerProtectionConfig {
    pub fn validate(&self) -> Result<(), GraphCycleSpecError> {
        let vals = [
            self.max_static_loop_gain_linear,
            self.peak_trip_threshold_linear,
            self.soft_clip_ceiling_linear,
            self.dc_offset_trip_threshold,
        ];
        if vals.iter().any(|v| !v.is_finite() || *v <= 0.0) {
            return Err(cerr("熔断阈值参数须为有限正数"));
        }
        if self.soft_clip_ceiling_linear > self.peak_trip_threshold_linear {
            return Err(cerr("软削波天花板不得高于峰值熔断阈值"));
        }
        if self.consecutive_overload_blocks_to_trip == 0 || self.recovery_ramp_blocks == 0 {
            return Err(cerr("连续超限块数与恢复斜坡块数须大于零"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GraphCycleSpecConfig {
    pub routing_mode: FeedbackRoutingMode,
    pub back_edge_policy: BackEdgeSelectionPolicy,
    pub block_size_samples: usize,
    pub sample_rate_hz: u32,
    pub max_nodes: usize,
    pub max_edges: usize,
    pub max_scc_depth: usize,
    pub pdc_max_compensation_samples: u64,
    pub breaker: BreakerProtectionConfig,
}

impl Default for GraphCycleSpecConfig {
    fn default() -> Self {
        Self {
            routing_mode: FeedbackRoutingMode::AllowImplicitBlockDelay,
            back_edge_policy: BackEdgeSelectionPolicy::PreferExplicitFeedbackEdges,
            block_size_samples: 256,
            sample_rate_hz: 48_000,
            max_nodes: 2048,
            max_edges: 8192,
            max_scc_depth: 256,
            pdc_max_compensation_samples: 96_000,
            breaker: BreakerProtectionConfig::default(),
        }
    }
}

impl GraphCycleSpecConfig {
    pub fn validate(&self) -> Result<(), GraphCycleSpecError> {
        if !(16..=16384).contains(&self.block_size_samples) {
            return Err(cerr("音频块大小超出 16..=16384 范围"));
        }
        if !(8_000..=384_000).contains(&self.sample_rate_hz) {
            return Err(cerr("采样率超出 8000..=384000 Hz 范围"));
        }
        if self.max_nodes == 0 || self.max_edges == 0 || self.max_scc_depth == 0 {
            return Err(cerr("图容量与深度上限须大于零"));
        }
        self.breaker.validate()
    }

    pub fn block_duration_ms(&self) -> f64 {
        (self.block_size_samples as f64) * 1000.0 / (self.sample_rate_hz as f64)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AudioNodeKind {
    InputTrack,
    Instrument,
    EffectInsert,
    SendBus,
    ReturnBus,
    GroupBus,
    MasterOut,
    ImplicitFeedbackDelay,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioGraphNode {
    pub node_id: u32,
    pub label: String,
    pub kind: AudioNodeKind,
    pub internal_latency_samples: u64,
    pub gain_linear: f64,
    pub bypassed: bool,
    pub pdc_exempt_requested: bool,
}

impl AudioGraphNode {
    pub fn new(node_id: u32, label: impl Into<String>, kind: AudioNodeKind) -> Self {
        Self {
            node_id,
            label: label.into(),
            kind,
            internal_latency_samples: 0,
            gain_linear: 1.0,
            bypassed: false,
            pdc_exempt_requested: false,
        }
    }

    pub fn with_latency_samples(mut self, samples: u64) -> Self {
        self.internal_latency_samples = samples;
        self
    }

    pub fn with_gain_linear(mut self, gain: f64) -> Self {
        self.gain_linear = gain;
        self
    }

    pub fn effective_gain(&self) -> f64 {
        if self.bypassed { 1.0 } else { self.gain_linear }
    }

    pub fn effective_latency_samples(&self) -> u64 {
        if self.bypassed {
            0
        } else {
            self.internal_latency_samples
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AudioEdgeKind {
    MainSignal,
    AuxSend,
    Sidechain,
    ExplicitFeedback,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioGraphEdge {
    pub edge_id: u32,
    pub from_node: u32,
    pub to_node: u32,
    pub kind: AudioEdgeKind,
    pub gain_linear: f64,
    pub muted: bool,
    pub allow_feedback: bool,
}

impl AudioGraphEdge {
    pub fn new(edge_id: u32, from_node: u32, to_node: u32, kind: AudioEdgeKind) -> Self {
        Self {
            edge_id,
            from_node,
            to_node,
            kind,
            gain_linear: 1.0,
            muted: false,
            allow_feedback: kind == AudioEdgeKind::ExplicitFeedback,
        }
    }

    pub fn with_gain_linear(mut self, gain: f64) -> Self {
        self.gain_linear = gain;
        self
    }

    pub fn effective_gain(&self) -> f64 {
        if self.muted { 0.0 } else { self.gain_linear }
    }

    pub fn is_explicit_feedback(&self) -> bool {
        self.allow_feedback || self.kind == AudioEdgeKind::ExplicitFeedback
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct AudioRoutingGraph {
    nodes: BTreeMap<u32, AudioGraphNode>,
    edges: BTreeMap<u32, AudioGraphEdge>,
}

impl AudioRoutingGraph {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_node(&mut self, node: AudioGraphNode) -> Result<(), GraphCycleSpecError> {
        if node.node_id >= SYNTHETIC_DELAY_NODE_ID_BASE {
            return Err(GraphCycleSpecError::ReservedSyntheticNodeId {
                node_id: node.node_id,
                reserved_base: SYNTHETIC_DELAY_NODE_ID_BASE,
            });
        }
        if self.nodes.contains_key(&node.node_id) {
            return Err(gerr(format!("节点 {} 重复", node.node_id)));
        }
        if !node.gain_linear.is_finite() || node.gain_linear < 0.0 {
            return Err(GraphCycleSpecError::InvalidGainValue {
                entity_label: format!("节点 {}", node.node_id),
                value: node.gain_linear,
            });
        }
        self.nodes.insert(node.node_id, node);
        Ok(())
    }

    pub fn add_edge(&mut self, edge: AudioGraphEdge) -> Result<(), GraphCycleSpecError> {
        if self.edges.contains_key(&edge.edge_id) {
            return Err(gerr(format!("边 {} 重复", edge.edge_id)));
        }
        if !self.nodes.contains_key(&edge.from_node) || !self.nodes.contains_key(&edge.to_node) {
            return Err(gerr(format!("边 {} 端点不存在", edge.edge_id)));
        }
        if !edge.gain_linear.is_finite() || edge.gain_linear < 0.0 {
            return Err(GraphCycleSpecError::InvalidGainValue {
                entity_label: format!("边 {}", edge.edge_id),
                value: edge.gain_linear,
            });
        }
        self.edges.insert(edge.edge_id, edge);
        Ok(())
    }

    pub fn nodes(&self) -> &BTreeMap<u32, AudioGraphNode> {
        &self.nodes
    }

    pub fn edges(&self) -> &BTreeMap<u32, AudioGraphEdge> {
        &self.edges
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StronglyConnectedComponent {
    pub scc_id: u32,
    pub member_nodes: Vec<u32>,
    pub internal_edges: Vec<u32>,
    pub is_cyclic: bool,
    pub is_self_loop: bool,
    pub max_loop_gain_linear: f64,
    pub max_loop_gain_db: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TarjanSccReport {
    pub components: Vec<StronglyConnectedComponent>,
    pub cyclic_component_ids: Vec<u32>,
    pub node_to_scc: BTreeMap<u32, u32>,
    pub total_cyclic_nodes: usize,
    pub total_cyclic_edges: usize,
}

#[derive(Default)]
struct TarjanState {
    next_idx: u32,
    indices: BTreeMap<u32, u32>,
    lowlinks: BTreeMap<u32, u32>,
    on_stack: BTreeSet<u32>,
    stack: Vec<u32>,
    comps: Vec<Vec<u32>>,
}

impl TarjanState {
    fn visit(&mut self, v: u32, adj: &BTreeMap<u32, Vec<u32>>) {
        let idx = self.next_idx;
        self.next_idx = self.next_idx.saturating_add(1);
        self.indices.insert(v, idx);
        self.lowlinks.insert(v, idx);
        self.stack.push(v);
        self.on_stack.insert(v);

        for &w in adj.get(&v).map_or(&[][..], Vec::as_slice) {
            let cand = if !self.indices.contains_key(&w) {
                self.visit(w, adj);
                self.lowlinks.get(&w).copied()
            } else if self.on_stack.contains(&w) {
                self.indices.get(&w).copied()
            } else {
                None
            };
            if let (Some(c), Some(cur)) = (cand, self.lowlinks.get_mut(&v)) {
                *cur = (*cur).min(c);
            }
        }

        if self.lowlinks.get(&v).copied() == Some(idx) {
            let mut comp = Vec::new();
            while let Some(w) = self.stack.pop() {
                self.on_stack.remove(&w);
                comp.push(w);
                if w == v {
                    break;
                }
            }
            comp.sort_unstable();
            self.comps.push(comp);
        }
    }
}

pub fn linear_to_db(linear: f64) -> f64 {
    if !linear.is_finite() || linear <= MIN_POSITIVE_DB_FLOOR {
        -240.0
    } else {
        20.0 * linear.log10()
    }
}

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() {
        0.0
    } else {
        10.0_f64.powf(db / 20.0)
    }
}

fn estimate_scc_max_loop_gain(graph: &AudioRoutingGraph, members: &[u32], edges: &[u32]) -> f64 {
    let mut out: BTreeMap<u32, Vec<(u32, f64)>> =
        members.iter().map(|&id| (id, Vec::new())).collect();
    let mut max_g = 0.0_f64;
    for &eid in edges {
        let Some(e) = graph.edges().get(&eid).filter(|e| !e.muted) else {
            continue;
        };
        let g = graph
            .nodes()
            .get(&e.from_node)
            .map_or(1.0, AudioGraphNode::effective_gain)
            * e.effective_gain();
        if e.from_node == e.to_node {
            max_g = max_g.max(g);
        }
        if let Some(list) = out.get_mut(&e.from_node) {
            list.push((e.to_node, g));
        }
    }
    for &start in members {
        let mut best: BTreeMap<u32, f64> = BTreeMap::from([(start, 1.0)]);
        for _ in 0..members.len().min(16) {
            let mut next: BTreeMap<u32, f64> = BTreeMap::new();
            for (&u, &acc) in &best {
                if acc <= 0.0 {
                    continue;
                }
                for &(v, eg) in out.get(&u).map_or(&[][..], Vec::as_slice) {
                    let cand = acc * eg;
                    if v == start {
                        max_g = max_g.max(cand);
                    } else if cand > next.get(&v).copied().map_or(0.0, |x| x) {
                        next.insert(v, cand);
                    }
                }
            }
            if next.is_empty() {
                break;
            }
            best = next;
        }
    }
    max_g
}

pub fn analyze_tarjan_scc(graph: &AudioRoutingGraph) -> TarjanSccReport {
    analyze_scc_excluding(graph, &BTreeSet::new())
}

fn analyze_scc_excluding(graph: &AudioRoutingGraph, excluded: &BTreeSet<u32>) -> TarjanSccReport {
    let mut adj: BTreeMap<u32, Vec<u32>> =
        graph.nodes().keys().map(|&id| (id, Vec::new())).collect();
    for e in graph
        .edges()
        .values()
        .filter(|e| !e.muted && !excluded.contains(&e.edge_id))
    {
        if let Some(list) = adj.get_mut(&e.from_node) {
            list.push(e.to_node);
        }
    }
    for list in adj.values_mut() {
        list.sort_unstable();
        list.dedup();
    }
    let mut st = TarjanState::default();
    for &nid in graph.nodes().keys() {
        if !st.indices.contains_key(&nid) {
            st.visit(nid, &adj);
        }
    }
    st.comps.sort();

    let mut components = Vec::new();
    let mut cyclic_component_ids = Vec::new();
    let mut node_to_scc = BTreeMap::new();
    let (mut total_cyclic_nodes, mut total_cyclic_edges) = (0usize, 0usize);

    for (idx, member_nodes) in st.comps.into_iter().enumerate() {
        let scc_id = (idx as u32).saturating_add(1);
        let mset: BTreeSet<u32> = member_nodes.iter().copied().collect();
        for &nid in &member_nodes {
            node_to_scc.insert(nid, scc_id);
        }
        let mut internal_edges: Vec<u32> = graph
            .edges()
            .values()
            .filter(|e| {
                !e.muted
                    && !excluded.contains(&e.edge_id)
                    && mset.contains(&e.from_node)
                    && mset.contains(&e.to_node)
            })
            .map(|e| e.edge_id)
            .collect();
        internal_edges.sort_unstable();
        let has_self = internal_edges
            .iter()
            .filter_map(|id| graph.edges().get(id))
            .any(|e| e.from_node == e.to_node);
        let is_cyclic = member_nodes.len() > 1 || has_self;
        let gain = if is_cyclic {
            estimate_scc_max_loop_gain(graph, &member_nodes, &internal_edges)
        } else {
            0.0
        };
        if is_cyclic {
            cyclic_component_ids.push(scc_id);
            total_cyclic_nodes += member_nodes.len();
            total_cyclic_edges += internal_edges.len();
        }
        components.push(StronglyConnectedComponent {
            scc_id,
            is_self_loop: member_nodes.len() == 1 && has_self,
            member_nodes,
            internal_edges,
            is_cyclic,
            max_loop_gain_linear: gain,
            max_loop_gain_db: linear_to_db(gain),
        });
    }
    TarjanSccReport {
        components,
        cyclic_component_ids,
        node_to_scc,
        total_cyclic_nodes,
        total_cyclic_edges,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PdcExemptionReason {
    ImplicitFeedbackDelayNode,
    FeedbackBackEdge,
    CyclicSccMember,
    UserRequestedExemption,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdcExemptionRecord {
    pub entity_id: u32,
    pub is_edge: bool,
    pub reason: PdcExemptionReason,
    pub nominal_latency_samples: u64,
    pub compensated_samples: u64,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdcNodeSchedule {
    pub node_id: u32,
    pub internal_latency_samples: u64,
    pub cumulative_input_latency_samples: u64,
    pub compensation_delay_samples: u64,
    pub total_output_latency_samples: u64,
    pub pdc_exempt: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ImplicitDelayNodePlan {
    pub synthetic_node_id: u32,
    pub replaced_edge_id: u32,
    pub source_node_id: u32,
    pub target_node_id: u32,
    pub scc_id: u32,
    pub delay_samples: usize,
    pub edge_gain_linear: f64,
    pub scc_max_loop_gain_linear: f64,
    pub pdc_exempt: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StaticLoopGainAlert {
    pub scc_id: u32,
    pub max_loop_gain_linear: f64,
    pub max_loop_gain_db: f64,
    pub threshold_linear: f64,
    pub threshold_db: f64,
    pub exceeds_threshold: bool,
    pub recommended_attenuation_linear: f64,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompiledAudioGraphPlan {
    pub routing_mode: FeedbackRoutingMode,
    pub back_edge_policy: BackEdgeSelectionPolicy,
    pub block_size_samples: usize,
    pub sample_rate_hz: u32,
    pub scc_report: TarjanSccReport,
    pub broken_back_edges: Vec<u32>,
    pub implicit_delay_nodes: Vec<ImplicitDelayNodePlan>,
    pub topological_order: Vec<u32>,
    pub pdc_schedules: BTreeMap<u32, PdcNodeSchedule>,
    pub pdc_exemptions: Vec<PdcExemptionRecord>,
    pub max_forward_latency_samples: u64,
    pub static_loop_gain_alerts: Vec<StaticLoopGainAlert>,
    pub diagnostics: Vec<GraphCycleDiagnostic>,
    pub plan_fingerprint: u64,
}

impl CompiledAudioGraphPlan {
    pub fn has_feedback_cycles(&self) -> bool {
        !self.scc_report.cyclic_component_ids.is_empty()
    }

    pub fn has_critical_gain_alerts(&self) -> bool {
        self.static_loop_gain_alerts
            .iter()
            .any(|a| a.exceeds_threshold)
    }

    pub fn is_node_pdc_exempt(&self, node_id: u32) -> bool {
        self.pdc_schedules.get(&node_id).map_or_else(
            || {
                self.implicit_delay_nodes
                    .iter()
                    .any(|n| n.synthetic_node_id == node_id && n.pdc_exempt)
            },
            |s| s.pdc_exempt,
        )
    }
}

fn pick_back_edge(
    graph: &AudioRoutingGraph,
    scc: &StronglyConnectedComponent,
    policy: BackEdgeSelectionPolicy,
    req_explicit: bool,
) -> Option<u32> {
    let mut cands: Vec<&AudioGraphEdge> = scc
        .internal_edges
        .iter()
        .filter_map(|id| graph.edges().get(id))
        .filter(|e| !e.muted && (!req_explicit || e.is_explicit_feedback()))
        .collect();
    cands.sort_by(|a, b| match policy {
        BackEdgeSelectionPolicy::DeterministicLexicographic => u8::from(a.from_node < a.to_node)
            .cmp(&u8::from(b.from_node < b.to_node))
            .then_with(|| a.edge_id.cmp(&b.edge_id)),
        BackEdgeSelectionPolicy::LowestGainFirst => a
            .effective_gain()
            .total_cmp(&b.effective_gain())
            .then_with(|| a.edge_id.cmp(&b.edge_id)),
        BackEdgeSelectionPolicy::PreferExplicitFeedbackEdges => u8::from(!a.is_explicit_feedback())
            .cmp(&u8::from(!b.is_explicit_feedback()))
            .then_with(|| u8::from(a.from_node < a.to_node).cmp(&u8::from(b.from_node < b.to_node)))
            .then_with(|| a.effective_gain().total_cmp(&b.effective_gain()))
            .then_with(|| a.edge_id.cmp(&b.edge_id)),
    });
    cands.first().map(|e| e.edge_id)
}

fn kahn_topo_order(
    graph: &AudioRoutingGraph,
    excluded: &BTreeSet<u32>,
) -> Result<Vec<u32>, GraphCycleSpecError> {
    let mut in_deg: BTreeMap<u32, usize> = graph.nodes().keys().map(|&id| (id, 0)).collect();
    let mut out: BTreeMap<u32, Vec<u32>> =
        graph.nodes().keys().map(|&id| (id, Vec::new())).collect();
    for e in graph
        .edges()
        .values()
        .filter(|e| !e.muted && !excluded.contains(&e.edge_id))
    {
        if let Some(list) = out.get_mut(&e.from_node) {
            list.push(e.to_node);
        }
        if let Some(d) = in_deg.get_mut(&e.to_node) {
            *d += 1;
        }
    }
    for list in out.values_mut() {
        list.sort_unstable();
    }
    let mut ready: BTreeSet<u32> = in_deg
        .iter()
        .filter(|&(_, &d)| d == 0)
        .map(|(&id, _)| id)
        .collect();
    let mut order = Vec::with_capacity(graph.nodes().len());
    while let Some(u) = ready.pop_first() {
        order.push(u);
        for &v in out.get(&u).map_or(&[][..], Vec::as_slice) {
            if let Some(d) = in_deg.get_mut(&v) {
                *d = d.saturating_sub(1);
                if *d == 0 {
                    ready.insert(v);
                }
            }
        }
    }
    if order.len() != graph.nodes().len() {
        return Err(gerr(String::from("破环后前向拓扑排序仍存在环路")));
    }
    Ok(order)
}

fn compute_pdc(
    graph: &AudioRoutingGraph,
    cfg: &GraphCycleSpecConfig,
    topo: &[u32],
    excluded: &BTreeSet<u32>,
    cyclic_nodes: &BTreeSet<u32>,
    delays: &[ImplicitDelayNodePlan],
) -> Result<(BTreeMap<u32, PdcNodeSchedule>, Vec<PdcExemptionRecord>, u64), GraphCycleSpecError> {
    let mut inc: BTreeMap<u32, Vec<u32>> =
        graph.nodes().keys().map(|&id| (id, Vec::new())).collect();
    for e in graph
        .edges()
        .values()
        .filter(|e| !e.muted && !excluded.contains(&e.edge_id))
    {
        if let Some(list) = inc.get_mut(&e.to_node) {
            list.push(e.from_node);
        }
    }
    let mut out_lat: BTreeMap<u32, u64> = BTreeMap::new();
    let mut schedules = BTreeMap::new();
    let mut exemptions = Vec::new();
    let mut max_fwd = 0u64;

    for &nid in topo {
        let Some(node) = graph.nodes().get(&nid) else {
            continue;
        };
        let is_cyc = cyclic_nodes.contains(&nid);
        let exempt = is_cyc || node.pdc_exempt_requested;
        let lat = node.effective_latency_samples();
        let pmax = inc.get(&nid).map_or(0, |ps| {
            ps.iter()
                .filter_map(|p| out_lat.get(p).copied())
                .fold(0, u64::max)
        });
        let total = if exempt {
            pmax
        } else {
            pmax.saturating_add(lat)
        };
        max_fwd = max_fwd.max(total);
        out_lat.insert(nid, total);
        schedules.insert(
            nid,
            PdcNodeSchedule {
                node_id: nid,
                internal_latency_samples: lat,
                cumulative_input_latency_samples: pmax,
                compensation_delay_samples: 0,
                total_output_latency_samples: total,
                pdc_exempt: exempt,
            },
        );
        if is_cyc || node.pdc_exempt_requested {
            let (reason, desc) = if is_cyc {
                (
                    PdcExemptionReason::CyclicSccMember,
                    format!("反馈分量节点 {} 豁免延迟补偿", nid),
                )
            } else {
                (
                    PdcExemptionReason::UserRequestedExemption,
                    format!("节点 {} 按用户请求豁免延迟补偿", nid),
                )
            };
            exemptions.push(PdcExemptionRecord {
                entity_id: nid,
                is_edge: false,
                reason,
                nominal_latency_samples: lat,
                compensated_samples: 0,
                description: desc,
            });
        }
    }

    for (&nid, s) in &mut schedules {
        if !s.pdc_exempt {
            let req = max_fwd.saturating_sub(s.total_output_latency_samples);
            if req > cfg.pdc_max_compensation_samples {
                return Err(gerr(format!("节点 {} 补偿延迟 {} 超限", nid, req)));
            }
            s.compensation_delay_samples = req;
        }
    }
    for dn in delays {
        let d = dn.delay_samples as u64;
        for (id, is_edge, reason, desc) in [
            (
                dn.replaced_edge_id,
                true,
                PdcExemptionReason::FeedbackBackEdge,
                format!("回边 {} 豁免延迟补偿", dn.replaced_edge_id),
            ),
            (
                dn.synthetic_node_id,
                false,
                PdcExemptionReason::ImplicitFeedbackDelayNode,
                format!("隐式延迟节点 {} 豁免延迟补偿", dn.synthetic_node_id),
            ),
        ] {
            exemptions.push(PdcExemptionRecord {
                entity_id: id,
                is_edge,
                reason,
                nominal_latency_samples: d,
                compensated_samples: 0,
                description: desc,
            });
        }
    }
    Ok((schedules, exemptions, max_fwd))
}

fn fnv1a(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(FNV1A_PRIME);
    }
}

fn plan_fingerprint(
    cfg: &GraphCycleSpecConfig,
    broken: &[u32],
    topo: &[u32],
    delays: &[ImplicitDelayNodePlan],
    max_fwd: u64,
) -> u64 {
    let mut h = FNV1A_OFFSET_BASIS;
    fnv1a(&mut h, &(cfg.routing_mode as u32).to_le_bytes());
    fnv1a(&mut h, &(cfg.back_edge_policy as u32).to_le_bytes());
    fnv1a(&mut h, &(cfg.block_size_samples as u64).to_le_bytes());
    fnv1a(&mut h, &cfg.sample_rate_hz.to_le_bytes());
    fnv1a(&mut h, &max_fwd.to_le_bytes());
    for &x in broken.iter().chain(topo.iter()) {
        fnv1a(&mut h, &x.to_le_bytes());
    }
    for dn in delays {
        fnv1a(&mut h, &dn.synthetic_node_id.to_le_bytes());
        fnv1a(&mut h, &dn.replaced_edge_id.to_le_bytes());
    }
    h
}

pub fn compile_audio_graph_plan(
    graph: &AudioRoutingGraph,
    config: &GraphCycleSpecConfig,
) -> Result<CompiledAudioGraphPlan, GraphCycleSpecError> {
    config.validate()?;
    if graph.nodes().len() > config.max_nodes || graph.edges().len() > config.max_edges {
        return Err(cerr("音频图节点或路由边数量超出上限"));
    }
    let initial_scc = analyze_tarjan_scc(graph);
    let mut diagnostics = Vec::new();
    let mut alerts = Vec::new();
    let mut cyclic_nodes = BTreeSet::new();

    for c in initial_scc.components.iter().filter(|c| c.is_cyclic) {
        if c.member_nodes.len() > config.max_scc_depth {
            return Err(gerr(format!("分量 {} 规模超限", c.scc_id)));
        }
        cyclic_nodes.extend(c.member_nodes.iter().copied());
        let (code, sev, msg) = if c.is_self_loop {
            (
                DiagnosticCode::SelfLoopDetected,
                DiagnosticSeverity::Warning,
                format!("节点 {:?} 存在自反馈环", c.member_nodes),
            )
        } else {
            (
                DiagnosticCode::FeedbackCycleDetected,
                DiagnosticSeverity::Info,
                format!("分量 {} 含 {} 个循环节点", c.scc_id, c.member_nodes.len()),
            )
        };
        add_diag(&mut diagnostics, code, sev, Some(c.scc_id), msg);
    }

    if config.routing_mode == FeedbackRoutingMode::StrictDag
        && !initial_scc.cyclic_component_ids.is_empty()
    {
        return Err(GraphCycleSpecError::StrictDagCycleDetected {
            scc_count: initial_scc.cyclic_component_ids.len(),
            sample_nodes: cyclic_nodes.iter().copied().take(8).collect(),
        });
    }

    let mut excluded = BTreeSet::new();
    let mut broken_back_edges = Vec::new();
    let mut implicit_delay_nodes = Vec::new();
    let mut next_syn_id = SYNTHETIC_DELAY_NODE_ID_BASE;
    let req_explicit = config.routing_mode == FeedbackRoutingMode::RequireExplicitFeedbackEdge;

    loop {
        let cur = analyze_scc_excluding(graph, &excluded);
        if cur.cyclic_component_ids.is_empty() {
            break;
        }
        let mut broke = false;
        for c in cur.components.iter().filter(|c| c.is_cyclic) {
            let Some(eid) = pick_back_edge(graph, c, config.back_edge_policy, req_explicit) else {
                return Err(GraphCycleSpecError::UnannotatedFeedbackCycle {
                    scc_id: c.scc_id,
                    member_nodes: c.member_nodes.clone(),
                });
            };
            if excluded.insert(eid) {
                broke = true;
                broken_back_edges.push(eid);
                if let Some(edge) = graph.edges().get(&eid) {
                    let orig_scc = initial_scc
                        .node_to_scc
                        .get(&edge.from_node)
                        .copied()
                        .map_or(c.scc_id, |id| id);
                    let orig_gain = initial_scc
                        .components
                        .iter()
                        .find(|x| x.scc_id == orig_scc)
                        .map_or(c.max_loop_gain_linear, |x| x.max_loop_gain_linear);
                    let syn_id = next_syn_id;
                    next_syn_id = next_syn_id.saturating_add(1);
                    implicit_delay_nodes.push(ImplicitDelayNodePlan {
                        synthetic_node_id: syn_id,
                        replaced_edge_id: eid,
                        source_node_id: edge.from_node,
                        target_node_id: edge.to_node,
                        scc_id: orig_scc,
                        delay_samples: config.block_size_samples,
                        edge_gain_linear: edge.effective_gain(),
                        scc_max_loop_gain_linear: orig_gain,
                        pdc_exempt: true,
                    });
                    let msg = format!(
                        "回边 {} 插入单块延迟节点 {}（{:.2} ms）",
                        eid,
                        syn_id,
                        config.block_duration_ms()
                    );
                    add_diag(
                        &mut diagnostics,
                        DiagnosticCode::ImplicitBlockDelayInserted,
                        DiagnosticSeverity::Info,
                        Some(orig_scc),
                        msg,
                    );
                }
            }
        }
        if !broke {
            break;
        }
    }

    let thr = config.breaker.max_static_loop_gain_linear;
    let thr_db = linear_to_db(thr);
    for c in initial_scc
        .components
        .iter()
        .filter(|c| c.is_cyclic && c.max_loop_gain_linear >= thr * 0.90)
    {
        let g = c.max_loop_gain_linear;
        let exceeds = g > thr;
        let rec = if exceeds && g > 0.0 {
            (thr / g).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let msg = if exceeds {
            format!(
                "分量 {} 静态环路增益 {:.3} 超过安全上限 {:.3}，建议衰减 {:.3}",
                c.scc_id, g, thr, rec
            )
        } else {
            format!(
                "分量 {} 静态环路增益 {:.3} 接近阈值 {:.3}",
                c.scc_id, g, thr
            )
        };
        alerts.push(StaticLoopGainAlert {
            scc_id: c.scc_id,
            max_loop_gain_linear: g,
            max_loop_gain_db: c.max_loop_gain_db,
            threshold_linear: thr,
            threshold_db: thr_db,
            exceeds_threshold: exceeds,
            recommended_attenuation_linear: rec,
            message: msg.clone(),
        });
        let (code, sev) = if exceeds {
            (
                DiagnosticCode::StaticLoopGainExceeded,
                DiagnosticSeverity::Critical,
            )
        } else {
            (
                DiagnosticCode::StaticLoopGainNearUnity,
                DiagnosticSeverity::Warning,
            )
        };
        add_diag(&mut diagnostics, code, sev, Some(c.scc_id), msg);
    }

    let topological_order = kahn_topo_order(graph, &excluded)?;
    let (pdc_schedules, pdc_exemptions, max_forward_latency_samples) = compute_pdc(
        graph,
        config,
        &topological_order,
        &excluded,
        &cyclic_nodes,
        &implicit_delay_nodes,
    )?;
    if !pdc_exemptions.is_empty() {
        let msg = format!("已应用 {} 项延迟补偿豁免标注", pdc_exemptions.len());
        add_diag(
            &mut diagnostics,
            DiagnosticCode::PdcExemptionApplied,
            DiagnosticSeverity::Info,
            None,
            msg,
        );
    }
    let fp = plan_fingerprint(
        config,
        &broken_back_edges,
        &topological_order,
        &implicit_delay_nodes,
        max_forward_latency_samples,
    );
    Ok(CompiledAudioGraphPlan {
        routing_mode: config.routing_mode,
        back_edge_policy: config.back_edge_policy,
        block_size_samples: config.block_size_samples,
        sample_rate_hz: config.sample_rate_hz,
        scc_report: initial_scc,
        broken_back_edges,
        implicit_delay_nodes,
        topological_order,
        pdc_schedules,
        pdc_exemptions,
        max_forward_latency_samples,
        static_loop_gain_alerts: alerts,
        diagnostics,
        plan_fingerprint: fp,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LoopBreakerState {
    Closed,
    Attenuating,
    Tripped,
    Recovering,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BreakerTripReason {
    NonFiniteSampleDetected,
    PeakLevelExceeded,
    StaticLoopGainExceeded,
    DcOffsetExceeded,
    ManualEmergencyMute,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BlockSafetyMetrics {
    pub block_index: u64,
    pub input_peak_linear: f64,
    pub output_peak_linear: f64,
    pub input_peak_db: f64,
    pub output_peak_db: f64,
    pub dc_offset_abs: f64,
    pub non_finite_count: usize,
    pub applied_gain_linear: f64,
    pub state: LoopBreakerState,
    pub trip_reason: Option<BreakerTripReason>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FeedbackDelayBuffer {
    pub synthetic_node_id: u32,
    pub block_size_samples: usize,
    delayed_block: Vec<f64>,
    pub cleared_count: u64,
}

impl FeedbackDelayBuffer {
    pub fn clear_to_silence(&mut self) {
        self.delayed_block.fill(0.0);
        self.cleared_count = self.cleared_count.saturating_add(1);
    }

    pub fn swap_block(&mut self, mut next_block: Vec<f64>) -> Vec<f64> {
        core::mem::swap(&mut self.delayed_block, &mut next_block);
        next_block
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FeedbackLoopBreaker {
    pub synthetic_node_id: u32,
    pub scc_id: u32,
    pub config: BreakerProtectionConfig,
    pub static_loop_gain_linear: f64,
    pub state: LoopBreakerState,
    pub block_index: u64,
    pub overload_streak: u32,
    pub hold_remaining_blocks: u32,
    pub recovery_progress_blocks: u32,
    pub trip_count: u64,
    pub total_non_finite_sanitized: u64,
    pub last_trip_reason: Option<BreakerTripReason>,
}

impl FeedbackLoopBreaker {
    pub fn new(
        synthetic_node_id: u32,
        scc_id: u32,
        static_loop_gain_linear: f64,
        config: BreakerProtectionConfig,
    ) -> Self {
        let mut br = Self {
            synthetic_node_id,
            scc_id,
            config,
            static_loop_gain_linear,
            state: LoopBreakerState::Closed,
            block_index: 0,
            overload_streak: 0,
            hold_remaining_blocks: 0,
            recovery_progress_blocks: 0,
            trip_count: 0,
            total_non_finite_sanitized: 0,
            last_trip_reason: None,
        };
        if static_loop_gain_linear > br.config.max_static_loop_gain_linear {
            br.trip(BreakerTripReason::StaticLoopGainExceeded);
        }
        br
    }

    fn trip(&mut self, reason: BreakerTripReason) {
        self.state = LoopBreakerState::Tripped;
        self.overload_streak = 0;
        self.hold_remaining_blocks = self.config.hold_blocks_before_recovery;
        self.recovery_progress_blocks = 0;
        self.trip_count = self.trip_count.saturating_add(1);
        self.last_trip_reason = Some(reason);
    }

    pub fn manual_reset(&mut self) {
        self.state = LoopBreakerState::Closed;
        self.overload_streak = 0;
        self.hold_remaining_blocks = 0;
        self.recovery_progress_blocks = 0;
        self.last_trip_reason = None;
    }

    fn evaluate_block(&mut self, incoming: &[f64]) -> (Vec<f64>, BlockSafetyMetrics, bool) {
        self.block_index = self.block_index.saturating_add(1);
        let (mut non_finite, mut input_peak, mut sum) = (0usize, 0.0_f64, 0.0_f64);
        let mut buf = Vec::with_capacity(incoming.len());
        for &s in incoming {
            if !s.is_finite() {
                non_finite += 1;
                buf.push(0.0);
            } else {
                input_peak = input_peak.max(s.abs());
                sum += s;
                buf.push(s);
            }
        }
        self.total_non_finite_sanitized = self
            .total_non_finite_sanitized
            .saturating_add(non_finite as u64);
        let dc = if incoming.is_empty() {
            0.0
        } else {
            (sum / (incoming.len() as f64)).abs()
        };
        let ceil = self.config.soft_clip_ceiling_linear;
        let mut clear = false;
        let trip_reason = if self.config.trip_on_non_finite && non_finite > 0 {
            Some(BreakerTripReason::NonFiniteSampleDetected)
        } else if dc > self.config.dc_offset_trip_threshold {
            Some(BreakerTripReason::DcOffsetExceeded)
        } else if input_peak > self.config.peak_trip_threshold_linear {
            self.overload_streak = self.overload_streak.saturating_add(1);
            (self.overload_streak >= self.config.consecutive_overload_blocks_to_trip)
                .then_some(BreakerTripReason::PeakLevelExceeded)
        } else {
            self.overload_streak = 0;
            None
        };
        let gain = if let Some(reason) = trip_reason {
            self.trip(reason);
            clear = self.config.zero_delay_buffer_on_trip;
            0.0
        } else if input_peak > self.config.peak_trip_threshold_linear {
            self.state = LoopBreakerState::Attenuating;
            ceil / input_peak
        } else {
            match self.state {
                LoopBreakerState::Tripped => {
                    if self.hold_remaining_blocks > 0 {
                        self.hold_remaining_blocks -= 1;
                        0.0
                    } else if self.static_loop_gain_linear
                        <= self.config.max_static_loop_gain_linear
                    {
                        self.state = LoopBreakerState::Recovering;
                        self.recovery_progress_blocks = 1;
                        1.0 / (self.config.recovery_ramp_blocks as f64)
                    } else {
                        0.0
                    }
                }
                LoopBreakerState::Recovering => {
                    self.recovery_progress_blocks = self.recovery_progress_blocks.saturating_add(1);
                    if self.recovery_progress_blocks >= self.config.recovery_ramp_blocks {
                        self.state = LoopBreakerState::Closed;
                        self.recovery_progress_blocks = 0;
                        1.0
                    } else {
                        (self.recovery_progress_blocks as f64)
                            / (self.config.recovery_ramp_blocks as f64)
                    }
                }
                LoopBreakerState::Attenuating | LoopBreakerState::Closed => {
                    if input_peak > ceil {
                        self.state = LoopBreakerState::Attenuating;
                        ceil / input_peak
                    } else {
                        self.state = LoopBreakerState::Closed;
                        1.0
                    }
                }
            }
        };

        let mut out_peak = 0.0_f64;
        for s in &mut buf {
            let v = ((*s) * gain).clamp(-ceil, ceil);
            out_peak = out_peak.max(v.abs());
            *s = v;
        }
        let metrics = BlockSafetyMetrics {
            block_index: self.block_index,
            input_peak_linear: input_peak,
            output_peak_linear: out_peak,
            input_peak_db: linear_to_db(input_peak),
            output_peak_db: linear_to_db(out_peak),
            dc_offset_abs: dc,
            non_finite_count: non_finite,
            applied_gain_linear: gain,
            state: self.state,
            trip_reason: (self.state == LoopBreakerState::Tripped)
                .then_some(self.last_trip_reason)
                .flatten(),
        };
        (buf, metrics, clear)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RuntimeProtectionSummary {
    pub total_delay_nodes: usize,
    pub tripped_nodes: usize,
    pub attenuating_nodes: usize,
    pub recovering_nodes: usize,
    pub closed_nodes: usize,
    pub cumulative_trips: u64,
    pub cumulative_non_finite_sanitized: u64,
    pub cumulative_buffer_clears: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FeedbackLoopRuntime {
    pub block_size_samples: usize,
    nodes: BTreeMap<u32, (FeedbackDelayBuffer, FeedbackLoopBreaker)>,
}

impl FeedbackLoopRuntime {
    pub fn from_compiled_plan(
        plan: &CompiledAudioGraphPlan,
        cfg: &BreakerProtectionConfig,
    ) -> Result<Self, GraphCycleSpecError> {
        cfg.validate()?;
        let mut nodes = BTreeMap::new();
        for dn in &plan.implicit_delay_nodes {
            let buf = FeedbackDelayBuffer {
                synthetic_node_id: dn.synthetic_node_id,
                block_size_samples: dn.delay_samples,
                delayed_block: vec![0.0; dn.delay_samples],
                cleared_count: 0,
            };
            let br = FeedbackLoopBreaker::new(
                dn.synthetic_node_id,
                dn.scc_id,
                dn.scc_max_loop_gain_linear,
                cfg.clone(),
            );
            nodes.insert(dn.synthetic_node_id, (buf, br));
        }
        Ok(Self {
            block_size_samples: plan.block_size_samples,
            nodes,
        })
    }

    pub fn process_feedback_block(
        &mut self,
        id: u32,
        incoming: &[f64],
    ) -> Result<(Vec<f64>, BlockSafetyMetrics), GraphCycleSpecError> {
        let Some((buffer, breaker)) = self.nodes.get_mut(&id) else {
            return Err(gerr(format!("未找到延迟节点 {}", id)));
        };
        if incoming.len() != buffer.block_size_samples {
            return Err(gerr(format!("节点 {} 块长不匹配", id)));
        }
        let (next_block, metrics, clear) = breaker.evaluate_block(incoming);
        if clear {
            buffer.clear_to_silence();
            return Ok((vec![0.0; buffer.block_size_samples], metrics));
        }
        Ok((buffer.swap_block(next_block), metrics))
    }

    pub fn manual_reset_node(&mut self, id: u32) -> Result<(), GraphCycleSpecError> {
        let Some((_, br)) = self.nodes.get_mut(&id) else {
            return Err(gerr(format!("未找到熔断器 {}", id)));
        };
        br.manual_reset();
        Ok(())
    }

    pub fn summary(&self) -> RuntimeProtectionSummary {
        let mut s = RuntimeProtectionSummary {
            total_delay_nodes: self.nodes.len(),
            ..Default::default()
        };
        for (buf, br) in self.nodes.values() {
            match br.state {
                LoopBreakerState::Tripped => s.tripped_nodes += 1,
                LoopBreakerState::Attenuating => s.attenuating_nodes += 1,
                LoopBreakerState::Recovering => s.recovering_nodes += 1,
                LoopBreakerState::Closed => s.closed_nodes += 1,
            }
            s.cumulative_trips = s.cumulative_trips.saturating_add(br.trip_count);
            s.cumulative_non_finite_sanitized = s
                .cumulative_non_finite_sanitized
                .saturating_add(br.total_non_finite_sanitized);
            s.cumulative_buffer_clears =
                s.cumulative_buffer_clears.saturating_add(buf.cleared_count);
        }
        s
    }
}

#[cfg(test)]
mod tests;

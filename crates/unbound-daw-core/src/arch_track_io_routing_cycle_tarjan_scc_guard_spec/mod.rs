use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackNodeId(u64);

impl TrackNodeId {
    pub fn new(raw: u64) -> Self {
        Self(raw)
    }

    pub fn get(self) -> u64 {
        self.0
    }
}

impl fmt::Display for TrackNodeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "轨道#{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RouteEdgeId(u64);

impl RouteEdgeId {
    pub fn new(raw: u64) -> Self {
        Self(raw)
    }

    pub fn get(self) -> u64 {
        self.0
    }
}

impl fmt::Display for RouteEdgeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "路由边#{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TrackNodeKind {
    Audio,
    Midi,
    Instrument,
    AuxBus,
    GroupFolder,
    Vca,
    Master,
    HardwareIo,
}

impl TrackNodeKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Audio => "音频轨",
            Self::Midi => "MIDI轨",
            Self::Instrument => "乐器轨",
            Self::AuxBus => "辅助总线",
            Self::GroupFolder => "编组文件夹",
            Self::Vca => "VCA控制轨",
            Self::Master => "主输出总线",
            Self::HardwareIo => "硬件接口",
        }
    }

    fn code(self) -> u8 {
        match self {
            Self::Audio => 1,
            Self::Midi => 2,
            Self::Instrument => 3,
            Self::AuxBus => 4,
            Self::GroupFolder => 5,
            Self::Vca => 6,
            Self::Master => 7,
            Self::HardwareIo => 8,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RouteKind {
    MainOutput,
    SendPreFader,
    SendPostFader,
    SidechainKey,
    BusInsert,
    HardwareLoopback,
    MonitorCue,
}

impl RouteKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MainOutput => "主输出路由",
            Self::SendPreFader => "推子前发送",
            Self::SendPostFader => "推子后发送",
            Self::SidechainKey => "侧链触发键",
            Self::BusInsert => "总线插入",
            Self::HardwareLoopback => "硬件回环",
            Self::MonitorCue => "监听提示发送",
        }
    }

    fn break_rank(self) -> u8 {
        match self {
            Self::MonitorCue => 0,
            Self::SidechainKey => 1,
            Self::SendPostFader => 2,
            Self::SendPreFader => 3,
            Self::BusInsert => 4,
            Self::HardwareLoopback => 5,
            Self::MainOutput => 6,
        }
    }

    fn code(self) -> u8 {
        match self {
            Self::MainOutput => 1,
            Self::SendPreFader => 2,
            Self::SendPostFader => 3,
            Self::SidechainKey => 4,
            Self::BusInsert => 5,
            Self::HardwareLoopback => 6,
            Self::MonitorCue => 7,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FeedbackPolicy {
    StrictlyForbidden,
    AllowHardwareLoopbackOnly,
    AllowExplicitDelayedFeedback,
}

impl FeedbackPolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::StrictlyForbidden => "严禁任何反馈环路",
            Self::AllowHardwareLoopbackOnly => "仅允许硬件回环",
            Self::AllowExplicitDelayedFeedback => "允许显式延迟反馈",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BreakEdgeStrategy {
    LowestPriorityFirst,
    SidechainBeforeAudio,
    NewestEdgeFirst,
    HighestLatencyFirst,
    HighestGainFirst,
}

impl BreakEdgeStrategy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::LowestPriorityFirst => "优先断开低优先级边",
            Self::SidechainBeforeAudio => "优先断开侧链与辅助发送边",
            Self::NewestEdgeFirst => "优先断开最新修订边",
            Self::HighestLatencyFirst => "优先断开高延迟边",
            Self::HighestGainFirst => "优先断开高增益边",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SeverityLevel {
    Info,
    Warning,
    Critical,
}

impl SeverityLevel {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Info => "提示",
            Self::Warning => "警告",
            Self::Critical => "严重",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CycleClassification {
    SelfLoop,
    SimpleDirectCycle,
    MultiNodeStronglyConnectedCluster,
    FeedbackBridge,
}

impl CycleClassification {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::SelfLoop => "自环",
            Self::SimpleDirectCycle => "二元直连环",
            Self::MultiNodeStronglyConnectedCluster => "多元强连通簇",
            Self::FeedbackBridge => "延迟反馈桥环",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuardDecision {
    Allowed,
    AllowedWithFeedbackWarning,
    RejectedSelfLoop,
    RejectedCycleDetected,
    RejectedDuplicateEdge,
    RejectedMissingNode,
    RejectedNodeLimit,
    RejectedEdgeLimit,
    RejectedInvalidPolicy,
}

impl GuardDecision {
    pub fn is_allowed(&self) -> bool {
        matches!(self, Self::Allowed | Self::AllowedWithFeedbackWarning)
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Allowed => "允许接入",
            Self::AllowedWithFeedbackWarning => "允许接入（含延迟反馈告警）",
            Self::RejectedSelfLoop => "拒绝：检测到自环",
            Self::RejectedCycleDetected => "拒绝：检测到路由环路",
            Self::RejectedDuplicateEdge => "拒绝：路由边标识重复",
            Self::RejectedMissingNode => "拒绝：端点轨道不存在",
            Self::RejectedNodeLimit => "拒绝：轨道节点数量超出上限",
            Self::RejectedEdgeLimit => "拒绝：路由边数量超出上限",
            Self::RejectedInvalidPolicy => "拒绝：不满足反馈策略约束",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum RoutingGuardError {
    EmptyNodeName,
    NodeAlreadyExists(TrackNodeId),
    NodeNotFound(TrackNodeId),
    EdgeAlreadyExists(RouteEdgeId),
    EdgeNotFound(RouteEdgeId),
    NodeCapacityExceeded {
        current: usize,
        limit: usize,
    },
    EdgeCapacityExceeded {
        current: usize,
        limit: usize,
    },
    InvalidGainDb(f64),
    SelfLoopForbidden(TrackNodeId),
    CycleDetected {
        component_size: usize,
        nodes: Vec<TrackNodeId>,
    },
    InvalidFeedbackDelay {
        delay_samples: u32,
        min_required: u32,
    },
    InvalidConfig(String),
    GraphStateCorrupted(String),
}

impl fmt::Display for RoutingGuardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyNodeName => write!(f, "轨道节点名称不能为空"),
            Self::NodeAlreadyExists(id) => write!(f, "轨道节点已存在：{}", id),
            Self::NodeNotFound(id) => write!(f, "未找到轨道节点：{}", id),
            Self::EdgeAlreadyExists(id) => write!(f, "路由边已存在：{}", id),
            Self::EdgeNotFound(id) => write!(f, "未找到路由边：{}", id),
            Self::NodeCapacityExceeded { current, limit } => {
                write!(
                    f,
                    "轨道节点数量超出上限（当前 {}，上限 {}）",
                    current, limit
                )
            }
            Self::EdgeCapacityExceeded { current, limit } => {
                write!(f, "路由边数量超出上限（当前 {}，上限 {}）", current, limit)
            }
            Self::InvalidGainDb(gain) => write!(f, "路由增益分贝值无效：{}", gain),
            Self::SelfLoopForbidden(id) => write!(f, "禁止创建自环路由：{}", id),
            Self::CycleDetected {
                component_size,
                nodes,
            } => {
                let mut labels = Vec::with_capacity(nodes.len());
                for node in nodes {
                    labels.push(node.to_string());
                }
                write!(
                    f,
                    "检测到规模为 {} 的路由强连通环路：[{}]",
                    component_size,
                    labels.join(" -> ")
                )
            }
            Self::InvalidFeedbackDelay {
                delay_samples,
                min_required,
            } => write!(
                f,
                "延迟反馈采样数不足（当前 {}，最低要求 {}）",
                delay_samples, min_required
            ),
            Self::InvalidConfig(msg) => write!(f, "防护配置无效：{}", msg),
            Self::GraphStateCorrupted(msg) => write!(f, "路由图状态异常：{}", msg),
        }
    }
}

impl Error for RoutingGuardError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TarjanGuardConfig {
    pub max_nodes: usize,
    pub max_edges: usize,
    pub feedback_policy: FeedbackPolicy,
    pub min_feedback_delay_samples: u32,
    pub break_strategy: BreakEdgeStrategy,
    pub max_scc_report_count: usize,
    pub allow_parallel_edges: bool,
    pub default_max_topological_depth: usize,
}

impl Default for TarjanGuardConfig {
    fn default() -> Self {
        Self {
            max_nodes: 4096,
            max_edges: 16384,
            feedback_policy: FeedbackPolicy::StrictlyForbidden,
            min_feedback_delay_samples: 64,
            break_strategy: BreakEdgeStrategy::SidechainBeforeAudio,
            max_scc_report_count: 128,
            allow_parallel_edges: true,
            default_max_topological_depth: 512,
        }
    }
}

impl TarjanGuardConfig {
    pub fn validate(&self) -> Result<(), RoutingGuardError> {
        if self.max_nodes == 0 {
            return Err(RoutingGuardError::InvalidConfig(
                "节点容量上限必须大于 0".to_string(),
            ));
        }
        if self.max_edges == 0 {
            return Err(RoutingGuardError::InvalidConfig(
                "路由边容量上限必须大于 0".to_string(),
            ));
        }
        if self.max_scc_report_count == 0 {
            return Err(RoutingGuardError::InvalidConfig(
                "强连通分量报告数量上限必须大于 0".to_string(),
            ));
        }
        if self.default_max_topological_depth == 0 {
            return Err(RoutingGuardError::InvalidConfig(
                "拓扑最大深度阈值必须大于 0".to_string(),
            ));
        }
        if self.feedback_policy == FeedbackPolicy::AllowExplicitDelayedFeedback
            && self.min_feedback_delay_samples == 0
        {
            return Err(RoutingGuardError::InvalidConfig(
                "允许延迟反馈时最低延迟采样数必须大于 0".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackNode {
    pub id: TrackNodeId,
    pub name: String,
    pub kind: TrackNodeKind,
    pub bypassed: bool,
    pub muted: bool,
    pub latency_samples: u32,
    pub priority: i32,
}

impl TrackNode {
    pub fn new(
        id: TrackNodeId,
        name: impl Into<String>,
        kind: TrackNodeKind,
    ) -> Result<Self, RoutingGuardError> {
        let owned = name.into();
        if owned.trim().is_empty() {
            return Err(RoutingGuardError::EmptyNodeName);
        }
        Ok(Self {
            id,
            name: owned,
            kind,
            bypassed: false,
            muted: false,
            latency_samples: 0,
            priority: 100,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RouteEdge {
    pub id: RouteEdgeId,
    pub from: TrackNodeId,
    pub to: TrackNodeId,
    pub kind: RouteKind,
    pub gain_db: f64,
    pub delay_samples: u32,
    pub enabled: bool,
    pub explicit_feedback_allowed: bool,
    pub revision: u64,
    pub priority: i32,
}

impl RouteEdge {
    pub fn new(id: RouteEdgeId, from: TrackNodeId, to: TrackNodeId, kind: RouteKind) -> Self {
        Self {
            id,
            from,
            to,
            kind,
            gain_db: 0.0,
            delay_samples: 0,
            enabled: true,
            explicit_feedback_allowed: false,
            revision: 1,
            priority: 100,
        }
    }

    pub fn with_gain_db(mut self, gain_db: f64) -> Result<Self, RoutingGuardError> {
        validate_gain_db(gain_db)?;
        self.gain_db = gain_db;
        Ok(self)
    }

    pub fn with_delay_samples(mut self, delay_samples: u32) -> Self {
        self.delay_samples = delay_samples;
        self
    }

    pub fn with_explicit_feedback(mut self, allowed: bool) -> Self {
        self.explicit_feedback_allowed = allowed;
        self
    }

    pub fn with_priority(mut self, priority: i32) -> Self {
        self.priority = priority;
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SccComponent {
    pub index: usize,
    pub nodes: Vec<TrackNodeId>,
    pub internal_edge_ids: Vec<RouteEdgeId>,
    pub has_self_loop: bool,
    pub is_cyclic: bool,
    pub classification: Option<CycleClassification>,
    pub severity: SeverityLevel,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CycleDiagnostic {
    pub component_index: usize,
    pub classification: CycleClassification,
    pub severity: SeverityLevel,
    pub nodes: Vec<TrackNodeId>,
    pub edges: Vec<RouteEdgeId>,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BreakEdgeRecommendation {
    pub component_index: usize,
    pub strategy: BreakEdgeStrategy,
    pub edges_to_disable: Vec<RouteEdgeId>,
    pub rationale_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TarjanSccResult {
    pub components: Vec<SccComponent>,
    pub cyclic_components: Vec<CycleDiagnostic>,
    pub condensed_topo_order: Vec<usize>,
    pub max_topological_depth: usize,
    pub has_cycles: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EdgePreflightOutcome {
    pub edge_id: RouteEdgeId,
    pub decision: GuardDecision,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchPreflightReport {
    pub outcomes: Vec<EdgePreflightOutcome>,
    pub allowed_count: usize,
    pub rejected_count: usize,
    pub warning_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutoBreakReport {
    pub disabled_edge_ids: Vec<RouteEdgeId>,
    pub resolved_component_count: usize,
    pub remaining_cycle_count: usize,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphAuditReport {
    pub node_count: usize,
    pub edge_count: usize,
    pub enabled_edge_count: usize,
    pub scc_count: usize,
    pub cyclic_scc_count: usize,
    pub self_loop_count: usize,
    pub orphan_node_ids: Vec<TrackNodeId>,
    pub dangling_edge_ids: Vec<RouteEdgeId>,
    pub max_topological_depth: usize,
    pub topology_fingerprint: u64,
    pub is_clean_dag: bool,
}

impl GraphAuditReport {
    pub fn render_summary_zh(&self) -> String {
        let status = if self.is_clean_dag {
            "健康（无环有向图）"
        } else {
            "异常（存在环路或悬挂边）"
        };
        format!(
            "路由拓扑审计：{} | 轨道={} | 路由边={}（启用={}） | 强连通分量={}（含环={}，自环={}） | 孤立轨={} | 悬挂边={} | 最大深度={} | 指纹=0x{:016x}",
            status,
            self.node_count,
            self.edge_count,
            self.enabled_edge_count,
            self.scc_count,
            self.cyclic_scc_count,
            self.self_loop_count,
            self.orphan_node_ids.len(),
            self.dangling_edge_ids.len(),
            self.max_topological_depth,
            self.topology_fingerprint
        )
    }
}

struct TarjanFrame {
    node: TrackNodeId,
    next_neighbor_idx: usize,
}

pub struct TrackRoutingGuard {
    config: TarjanGuardConfig,
    nodes: BTreeMap<TrackNodeId, TrackNode>,
    edges: BTreeMap<RouteEdgeId, RouteEdge>,
    outgoing: BTreeMap<TrackNodeId, BTreeSet<RouteEdgeId>>,
    incoming: BTreeMap<TrackNodeId, BTreeSet<RouteEdgeId>>,
    next_revision: u64,
}

impl TrackRoutingGuard {
    pub fn new(config: TarjanGuardConfig) -> Result<Self, RoutingGuardError> {
        config.validate()?;
        Ok(Self {
            config,
            nodes: BTreeMap::new(),
            edges: BTreeMap::new(),
            outgoing: BTreeMap::new(),
            incoming: BTreeMap::new(),
            next_revision: 1,
        })
    }

    pub fn config(&self) -> &TarjanGuardConfig {
        &self.config
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    pub fn edge_count(&self) -> usize {
        self.edges.len()
    }

    pub fn get_node(&self, id: TrackNodeId) -> Option<&TrackNode> {
        self.nodes.get(&id)
    }

    pub fn get_edge(&self, id: RouteEdgeId) -> Option<&RouteEdge> {
        self.edges.get(&id)
    }

    pub fn add_node(&mut self, node: TrackNode) -> Result<(), RoutingGuardError> {
        if node.name.trim().is_empty() {
            return Err(RoutingGuardError::EmptyNodeName);
        }
        if self.nodes.contains_key(&node.id) {
            return Err(RoutingGuardError::NodeAlreadyExists(node.id));
        }
        if self.nodes.len() >= self.config.max_nodes {
            return Err(RoutingGuardError::NodeCapacityExceeded {
                current: self.nodes.len(),
                limit: self.config.max_nodes,
            });
        }
        let id = node.id;
        self.nodes.insert(id, node);
        self.outgoing.entry(id).or_default();
        self.incoming.entry(id).or_default();
        Ok(())
    }

    pub fn remove_node(&mut self, id: TrackNodeId) -> Result<Vec<RouteEdgeId>, RoutingGuardError> {
        if self.nodes.remove(&id).is_none() {
            return Err(RoutingGuardError::NodeNotFound(id));
        }
        let mut to_remove = BTreeSet::new();
        if let Some(out_set) = self.outgoing.remove(&id) {
            for edge_id in out_set {
                to_remove.insert(edge_id);
            }
        }
        if let Some(in_set) = self.incoming.remove(&id) {
            for edge_id in in_set {
                to_remove.insert(edge_id);
            }
        }
        let mut removed_ids = Vec::with_capacity(to_remove.len());
        for edge_id in to_remove {
            if let Some(edge) = self.edges.remove(&edge_id) {
                if let Some(src_out) = self.outgoing.get_mut(&edge.from) {
                    src_out.remove(&edge_id);
                }
                if let Some(dst_in) = self.incoming.get_mut(&edge.to) {
                    dst_in.remove(&edge_id);
                }
                removed_ids.push(edge_id);
            }
        }
        Ok(removed_ids)
    }

    pub fn set_node_bypassed(
        &mut self,
        id: TrackNodeId,
        bypassed: bool,
    ) -> Result<(), RoutingGuardError> {
        let node = self
            .nodes
            .get_mut(&id)
            .ok_or(RoutingGuardError::NodeNotFound(id))?;
        node.bypassed = bypassed;
        Ok(())
    }

    pub fn set_node_muted(
        &mut self,
        id: TrackNodeId,
        muted: bool,
    ) -> Result<(), RoutingGuardError> {
        let node = self
            .nodes
            .get_mut(&id)
            .ok_or(RoutingGuardError::NodeNotFound(id))?;
        node.muted = muted;
        Ok(())
    }

    pub fn try_add_edge(
        &mut self,
        mut edge: RouteEdge,
    ) -> Result<GuardDecision, RoutingGuardError> {
        validate_gain_db(edge.gain_db)?;
        if !self.nodes.contains_key(&edge.from) {
            return Err(RoutingGuardError::NodeNotFound(edge.from));
        }
        if !self.nodes.contains_key(&edge.to) {
            return Err(RoutingGuardError::NodeNotFound(edge.to));
        }
        if self.edges.contains_key(&edge.id) {
            return Err(RoutingGuardError::EdgeAlreadyExists(edge.id));
        }
        if self.edges.len() >= self.config.max_edges {
            return Err(RoutingGuardError::EdgeCapacityExceeded {
                current: self.edges.len(),
                limit: self.config.max_edges,
            });
        }
        if !self.config.allow_parallel_edges
            && self
                .edges
                .values()
                .any(|existing| existing.from == edge.from && existing.to == edge.to)
        {
            return Err(RoutingGuardError::InvalidConfig(format!(
                "当前策略禁止在 {} 与 {} 之间添加平行路由边",
                edge.from, edge.to
            )));
        }

        let decision = self.check_feedback_allowance(&edge)?;
        edge.revision = self.next_revision;
        let edge_id = edge.id;
        let from = edge.from;
        let to = edge.to;

        if edge.enabled && decision != GuardDecision::AllowedWithFeedbackWarning {
            if from == to {
                return Err(RoutingGuardError::SelfLoopForbidden(from));
            }
            if self.would_create_cycle(from, to) {
                let mut sim_nodes = self.nodes.clone();
                let mut sim_edges = self.edges.clone();
                sim_edges.insert(edge_id, edge);
                let result =
                    run_tarjan_on_snapshot(&mut sim_nodes, &sim_edges, &self.config, false);
                if let Some(first_cycle) = result.cyclic_components.first() {
                    return Err(RoutingGuardError::CycleDetected {
                        component_size: first_cycle.nodes.len(),
                        nodes: first_cycle.nodes.clone(),
                    });
                }
                return Err(RoutingGuardError::CycleDetected {
                    component_size: 2,
                    nodes: vec![from, to],
                });
            }
        }

        self.next_revision = self.next_revision.saturating_add(1);
        self.edges.insert(edge_id, edge);
        self.outgoing.entry(from).or_default().insert(edge_id);
        self.incoming.entry(to).or_default().insert(edge_id);
        Ok(decision)
    }

    pub fn force_add_edge_for_audit(
        &mut self,
        mut edge: RouteEdge,
    ) -> Result<(), RoutingGuardError> {
        validate_gain_db(edge.gain_db)?;
        if !self.nodes.contains_key(&edge.from) {
            return Err(RoutingGuardError::NodeNotFound(edge.from));
        }
        if !self.nodes.contains_key(&edge.to) {
            return Err(RoutingGuardError::NodeNotFound(edge.to));
        }
        if self.edges.contains_key(&edge.id) {
            return Err(RoutingGuardError::EdgeAlreadyExists(edge.id));
        }
        if self.edges.len() >= self.config.max_edges {
            return Err(RoutingGuardError::EdgeCapacityExceeded {
                current: self.edges.len(),
                limit: self.config.max_edges,
            });
        }
        edge.revision = self.next_revision;
        self.next_revision = self.next_revision.saturating_add(1);
        let id = edge.id;
        let from = edge.from;
        let to = edge.to;
        self.edges.insert(id, edge);
        self.outgoing.entry(from).or_default().insert(id);
        self.incoming.entry(to).or_default().insert(id);
        Ok(())
    }

    pub fn remove_edge(&mut self, id: RouteEdgeId) -> Result<RouteEdge, RoutingGuardError> {
        let edge = self
            .edges
            .remove(&id)
            .ok_or(RoutingGuardError::EdgeNotFound(id))?;
        if let Some(src_out) = self.outgoing.get_mut(&edge.from) {
            src_out.remove(&id);
        }
        if let Some(dst_in) = self.incoming.get_mut(&edge.to) {
            dst_in.remove(&id);
        }
        Ok(edge)
    }

    pub fn set_edge_enabled(
        &mut self,
        id: RouteEdgeId,
        enabled: bool,
    ) -> Result<(), RoutingGuardError> {
        let (from, to, was_enabled, is_delayed_feedback) = {
            let edge = self
                .edges
                .get(&id)
                .ok_or(RoutingGuardError::EdgeNotFound(id))?;
            (
                edge.from,
                edge.to,
                edge.enabled,
                self.is_edge_policy_exempt(edge),
            )
        };
        if enabled && !was_enabled && !is_delayed_feedback {
            if from == to {
                return Err(RoutingGuardError::SelfLoopForbidden(from));
            }
            if self.would_create_cycle(from, to) {
                return Err(RoutingGuardError::CycleDetected {
                    component_size: 2,
                    nodes: vec![from, to],
                });
            }
        }
        if let Some(edge) = self.edges.get_mut(&id) {
            edge.enabled = enabled;
        }
        Ok(())
    }

    pub fn update_edge_delay(
        &mut self,
        id: RouteEdgeId,
        delay_samples: u32,
    ) -> Result<(), RoutingGuardError> {
        let edge = self
            .edges
            .get_mut(&id)
            .ok_or(RoutingGuardError::EdgeNotFound(id))?;
        if self.config.feedback_policy == FeedbackPolicy::AllowExplicitDelayedFeedback
            && edge.explicit_feedback_allowed
            && delay_samples < self.config.min_feedback_delay_samples
        {
            return Err(RoutingGuardError::InvalidFeedbackDelay {
                delay_samples,
                min_required: self.config.min_feedback_delay_samples,
            });
        }
        edge.delay_samples = delay_samples;
        Ok(())
    }

    pub fn analyze_scc(&self, include_disabled: bool) -> TarjanSccResult {
        let mut nodes_copy = self.nodes.clone();
        run_tarjan_on_snapshot(&mut nodes_copy, &self.edges, &self.config, include_disabled)
    }

    pub fn plan_cycle_breaks(&self) -> Vec<BreakEdgeRecommendation> {
        let scc_result = self.analyze_scc(false);
        let mut plans = Vec::new();
        for diag in &scc_result.cyclic_components {
            let Some(comp) = scc_result.components.get(diag.component_index) else {
                continue;
            };
            let mut active_edges = BTreeSet::new();
            for edge_id in &comp.internal_edge_ids {
                if let Some(edge) = self.edges.get(edge_id)
                    && edge.enabled
                {
                    active_edges.insert(*edge_id);
                }
            }
            let mut disabled = Vec::new();
            let mut guard_steps = 0usize;
            while guard_steps <= active_edges.len() {
                guard_steps = guard_steps.saturating_add(1);
                if !subgraph_has_cycle(&comp.nodes, &active_edges, &self.edges) {
                    break;
                }
                let mut candidates = Vec::new();
                for edge_id in &active_edges {
                    if let Some(edge) = self.edges.get(edge_id) {
                        candidates.push(edge);
                    }
                }
                candidates
                    .sort_by(|a, b| compare_break_candidate(a, b, self.config.break_strategy));
                let Some(chosen) = candidates.first() else {
                    break;
                };
                let chosen_id = chosen.id;
                active_edges.remove(&chosen_id);
                disabled.push(chosen_id);
            }
            if !disabled.is_empty() {
                plans.push(BreakEdgeRecommendation {
                    component_index: diag.component_index,
                    strategy: self.config.break_strategy,
                    rationale_zh: format!(
                        "按「{}」策略为 {} 断开 {} 条路由边以恢复无环拓扑",
                        self.config.break_strategy.label_zh(),
                        diag.classification.label_zh(),
                        disabled.len()
                    ),
                    edges_to_disable: disabled,
                });
            }
        }
        plans
    }

    pub fn apply_auto_break_cycles(&mut self) -> AutoBreakReport {
        let plans = self.plan_cycle_breaks();
        let resolved_component_count = plans.len();
        let mut disabled_edge_ids = Vec::new();
        for plan in plans {
            for edge_id in plan.edges_to_disable {
                if let Some(edge) = self.edges.get_mut(&edge_id)
                    && edge.enabled
                {
                    edge.enabled = false;
                    disabled_edge_ids.push(edge_id);
                }
            }
        }
        let after = self.analyze_scc(false);
        let remaining_cycle_count = after.cyclic_components.len();
        let summary_zh = if remaining_cycle_count == 0 {
            format!(
                "已自动解除 {} 个环路分量，停用 {} 条路由边，当前路由图已恢复无环状态",
                resolved_component_count,
                disabled_edge_ids.len()
            )
        } else {
            format!(
                "已停用 {} 条路由边，仍有 {} 个环路分量待人工处理",
                disabled_edge_ids.len(),
                remaining_cycle_count
            )
        };
        AutoBreakReport {
            disabled_edge_ids,
            resolved_component_count,
            remaining_cycle_count,
            summary_zh,
        }
    }

    pub fn preflight_batch(&self, candidates: &[RouteEdge]) -> BatchPreflightReport {
        let mut sim = Self {
            config: self.config.clone(),
            nodes: self.nodes.clone(),
            edges: self.edges.clone(),
            outgoing: self.outgoing.clone(),
            incoming: self.incoming.clone(),
            next_revision: self.next_revision,
        };
        let mut outcomes = Vec::with_capacity(candidates.len());
        let mut allowed_count = 0usize;
        let mut rejected_count = 0usize;
        let mut warning_count = 0usize;
        for candidate in candidates {
            let edge_id = candidate.id;
            match sim.try_add_edge(candidate.clone()) {
                Ok(decision) => {
                    allowed_count = allowed_count.saturating_add(1);
                    if decision == GuardDecision::AllowedWithFeedbackWarning {
                        warning_count = warning_count.saturating_add(1);
                    }
                    outcomes.push(EdgePreflightOutcome {
                        edge_id,
                        message_zh: decision.label_zh().to_string(),
                        decision,
                    });
                }
                Err(err) => {
                    rejected_count = rejected_count.saturating_add(1);
                    let decision = match err {
                        RoutingGuardError::SelfLoopForbidden(_) => GuardDecision::RejectedSelfLoop,
                        RoutingGuardError::CycleDetected { .. } => {
                            GuardDecision::RejectedCycleDetected
                        }
                        RoutingGuardError::EdgeAlreadyExists(_) => {
                            GuardDecision::RejectedDuplicateEdge
                        }
                        RoutingGuardError::NodeNotFound(_) => GuardDecision::RejectedMissingNode,
                        RoutingGuardError::NodeCapacityExceeded { .. } => {
                            GuardDecision::RejectedNodeLimit
                        }
                        RoutingGuardError::EdgeCapacityExceeded { .. } => {
                            GuardDecision::RejectedEdgeLimit
                        }
                        _ => GuardDecision::RejectedInvalidPolicy,
                    };
                    outcomes.push(EdgePreflightOutcome {
                        edge_id,
                        decision,
                        message_zh: err.to_string(),
                    });
                }
            }
        }
        BatchPreflightReport {
            outcomes,
            allowed_count,
            rejected_count,
            warning_count,
        }
    }

    pub fn topological_process_order(&self) -> Result<Vec<TrackNodeId>, RoutingGuardError> {
        let scc_result = self.analyze_scc(false);
        if let Some(first_cycle) = scc_result.cyclic_components.first() {
            return Err(RoutingGuardError::CycleDetected {
                component_size: first_cycle.nodes.len(),
                nodes: first_cycle.nodes.clone(),
            });
        }
        let mut order = Vec::with_capacity(self.nodes.len());
        for comp_idx in scc_result.condensed_topo_order {
            if let Some(comp) = scc_result.components.get(comp_idx) {
                for node_id in &comp.nodes {
                    order.push(*node_id);
                }
            }
        }
        Ok(order)
    }

    pub fn compute_topology_fingerprint(&self) -> u64 {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        fn mix_u64(hash: &mut u64, val: u64) {
            for b in val.to_le_bytes() {
                *hash ^= u64::from(b);
                *hash = hash.wrapping_mul(0x0100_0000_01b3);
            }
        }
        fn mix_u8(hash: &mut u64, val: u8) {
            *hash ^= u64::from(val);
            *hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
        mix_u64(&mut hash, self.nodes.len() as u64);
        for node in self.nodes.values() {
            mix_u64(&mut hash, node.id.get());
            mix_u8(&mut hash, node.kind.code());
            mix_u8(&mut hash, u8::from(node.bypassed));
            mix_u8(&mut hash, u8::from(node.muted));
            mix_u64(&mut hash, u64::from(node.latency_samples));
        }
        mix_u64(&mut hash, self.edges.len() as u64);
        for edge in self.edges.values() {
            mix_u64(&mut hash, edge.id.get());
            mix_u64(&mut hash, edge.from.get());
            mix_u64(&mut hash, edge.to.get());
            mix_u8(&mut hash, edge.kind.code());
            mix_u8(&mut hash, u8::from(edge.enabled));
            mix_u64(&mut hash, u64::from(edge.delay_samples));
        }
        hash
    }

    pub fn audit_invariants(&self) -> GraphAuditReport {
        let scc_result = self.analyze_scc(false);
        let mut dangling_edge_ids = Vec::new();
        let mut enabled_edge_count = 0usize;
        let mut self_loop_count = 0usize;
        let mut connected_nodes = BTreeSet::new();
        for edge in self.edges.values() {
            if !self.nodes.contains_key(&edge.from) || !self.nodes.contains_key(&edge.to) {
                dangling_edge_ids.push(edge.id);
            }
            if edge.enabled {
                enabled_edge_count = enabled_edge_count.saturating_add(1);
                if edge.from == edge.to {
                    self_loop_count = self_loop_count.saturating_add(1);
                }
                connected_nodes.insert(edge.from);
                connected_nodes.insert(edge.to);
            }
        }
        let mut orphan_node_ids = Vec::new();
        for node_id in self.nodes.keys() {
            if !connected_nodes.contains(node_id) {
                orphan_node_ids.push(*node_id);
            }
        }
        let cyclic_scc_count = scc_result.cyclic_components.len();
        let is_clean_dag = dangling_edge_ids.is_empty() && cyclic_scc_count == 0;
        GraphAuditReport {
            node_count: self.nodes.len(),
            edge_count: self.edges.len(),
            enabled_edge_count,
            scc_count: scc_result.components.len(),
            cyclic_scc_count,
            self_loop_count,
            orphan_node_ids,
            dangling_edge_ids,
            max_topological_depth: scc_result.max_topological_depth,
            topology_fingerprint: self.compute_topology_fingerprint(),
            is_clean_dag,
        }
    }

    fn is_edge_policy_exempt(&self, edge: &RouteEdge) -> bool {
        match self.config.feedback_policy {
            FeedbackPolicy::StrictlyForbidden => false,
            FeedbackPolicy::AllowHardwareLoopbackOnly => edge.kind == RouteKind::HardwareLoopback,
            FeedbackPolicy::AllowExplicitDelayedFeedback => {
                edge.explicit_feedback_allowed
                    && edge.delay_samples >= self.config.min_feedback_delay_samples
            }
        }
    }

    fn check_feedback_allowance(
        &self,
        edge: &RouteEdge,
    ) -> Result<GuardDecision, RoutingGuardError> {
        if !edge.enabled {
            return Ok(GuardDecision::Allowed);
        }
        match self.config.feedback_policy {
            FeedbackPolicy::StrictlyForbidden => {
                if edge.from == edge.to {
                    return Err(RoutingGuardError::SelfLoopForbidden(edge.from));
                }
                Ok(GuardDecision::Allowed)
            }
            FeedbackPolicy::AllowHardwareLoopbackOnly => {
                if edge.kind == RouteKind::HardwareLoopback {
                    return Ok(GuardDecision::AllowedWithFeedbackWarning);
                }
                if edge.from == edge.to {
                    return Err(RoutingGuardError::SelfLoopForbidden(edge.from));
                }
                Ok(GuardDecision::Allowed)
            }
            FeedbackPolicy::AllowExplicitDelayedFeedback => {
                if edge.explicit_feedback_allowed {
                    if edge.delay_samples < self.config.min_feedback_delay_samples {
                        return Err(RoutingGuardError::InvalidFeedbackDelay {
                            delay_samples: edge.delay_samples,
                            min_required: self.config.min_feedback_delay_samples,
                        });
                    }
                    return Ok(GuardDecision::AllowedWithFeedbackWarning);
                }
                if edge.from == edge.to {
                    return Err(RoutingGuardError::SelfLoopForbidden(edge.from));
                }
                Ok(GuardDecision::Allowed)
            }
        }
    }

    fn would_create_cycle(&self, from: TrackNodeId, to: TrackNodeId) -> bool {
        let mut visited = BTreeSet::new();
        let mut stack = vec![to];
        while let Some(current) = stack.pop() {
            if current == from {
                return true;
            }
            if !visited.insert(current) {
                continue;
            }
            if let Some(edge_ids) = self.outgoing.get(&current) {
                for edge_id in edge_ids {
                    if let Some(edge) = self.edges.get(edge_id)
                        && edge.enabled
                        && !self.is_edge_policy_exempt(edge)
                    {
                        stack.push(edge.to);
                    }
                }
            }
        }
        false
    }
}

fn validate_gain_db(gain_db: f64) -> Result<(), RoutingGuardError> {
    if !gain_db.is_finite() || !(-144.0..=24.0).contains(&gain_db) {
        return Err(RoutingGuardError::InvalidGainDb(gain_db));
    }
    Ok(())
}

fn compare_break_candidate(
    a: &RouteEdge,
    b: &RouteEdge,
    strategy: BreakEdgeStrategy,
) -> core::cmp::Ordering {
    match strategy {
        BreakEdgeStrategy::LowestPriorityFirst => a
            .priority
            .cmp(&b.priority)
            .then_with(|| a.kind.break_rank().cmp(&b.kind.break_rank()))
            .then_with(|| a.id.cmp(&b.id)),
        BreakEdgeStrategy::SidechainBeforeAudio => a
            .kind
            .break_rank()
            .cmp(&b.kind.break_rank())
            .then_with(|| a.priority.cmp(&b.priority))
            .then_with(|| a.id.cmp(&b.id)),
        BreakEdgeStrategy::NewestEdgeFirst => {
            b.revision.cmp(&a.revision).then_with(|| a.id.cmp(&b.id))
        }
        BreakEdgeStrategy::HighestLatencyFirst => b
            .delay_samples
            .cmp(&a.delay_samples)
            .then_with(|| a.kind.break_rank().cmp(&b.kind.break_rank()))
            .then_with(|| a.id.cmp(&b.id)),
        BreakEdgeStrategy::HighestGainFirst => b
            .gain_db
            .total_cmp(&a.gain_db)
            .then_with(|| a.kind.break_rank().cmp(&b.kind.break_rank()))
            .then_with(|| a.id.cmp(&b.id)),
    }
}

fn subgraph_has_cycle(
    nodes: &[TrackNodeId],
    active_edge_ids: &BTreeSet<RouteEdgeId>,
    all_edges: &BTreeMap<RouteEdgeId, RouteEdge>,
) -> bool {
    let node_set: BTreeSet<TrackNodeId> = nodes.iter().copied().collect();
    let mut adj: BTreeMap<TrackNodeId, Vec<TrackNodeId>> = BTreeMap::new();
    let mut indegree: BTreeMap<TrackNodeId, usize> = BTreeMap::new();
    for node_id in &node_set {
        adj.insert(*node_id, Vec::new());
        indegree.insert(*node_id, 0);
    }
    for edge_id in active_edge_ids {
        if let Some(edge) = all_edges.get(edge_id)
            && node_set.contains(&edge.from)
            && node_set.contains(&edge.to)
        {
            if edge.from == edge.to {
                return true;
            }
            adj.entry(edge.from).or_default().push(edge.to);
            if let Some(entry) = indegree.get_mut(&edge.to) {
                *entry = entry.saturating_add(1);
            }
        }
    }
    let mut queue = Vec::new();
    for (node_id, deg) in &indegree {
        if *deg == 0 {
            queue.push(*node_id);
        }
    }
    let mut processed = 0usize;
    while let Some(u) = queue.pop() {
        processed = processed.saturating_add(1);
        if let Some(neighbors) = adj.get(&u) {
            for v in neighbors {
                if let Some(deg) = indegree.get_mut(v) {
                    *deg = deg.saturating_sub(1);
                    if *deg == 0 {
                        queue.push(*v);
                    }
                }
            }
        }
    }
    processed != node_set.len()
}

fn run_tarjan_on_snapshot(
    nodes: &mut BTreeMap<TrackNodeId, TrackNode>,
    edges: &BTreeMap<RouteEdgeId, RouteEdge>,
    config: &TarjanGuardConfig,
    include_disabled: bool,
) -> TarjanSccResult {
    let mut adj: BTreeMap<TrackNodeId, Vec<TrackNodeId>> = BTreeMap::new();
    for node_id in nodes.keys() {
        adj.insert(*node_id, Vec::new());
    }
    for edge in edges.values() {
        if !include_disabled && !edge.enabled {
            continue;
        }
        if nodes.contains_key(&edge.from) && nodes.contains_key(&edge.to) {
            adj.entry(edge.from).or_default().push(edge.to);
        }
    }
    for neighbors in adj.values_mut() {
        neighbors.sort();
        neighbors.dedup();
    }

    let mut next_index = 0usize;
    let mut indices: BTreeMap<TrackNodeId, usize> = BTreeMap::new();
    let mut lowlink: BTreeMap<TrackNodeId, usize> = BTreeMap::new();
    let mut on_stack: BTreeSet<TrackNodeId> = BTreeSet::new();
    let mut tarjan_stack: Vec<TrackNodeId> = Vec::new();
    let mut call_stack: Vec<TarjanFrame> = Vec::new();
    let mut raw_components: Vec<Vec<TrackNodeId>> = Vec::new();

    let all_node_ids: Vec<TrackNodeId> = nodes.keys().copied().collect();
    for start in all_node_ids {
        if indices.contains_key(&start) {
            continue;
        }
        indices.insert(start, next_index);
        lowlink.insert(start, next_index);
        next_index = next_index.saturating_add(1);
        tarjan_stack.push(start);
        on_stack.insert(start);
        call_stack.push(TarjanFrame {
            node: start,
            next_neighbor_idx: 0,
        });

        while let Some(frame) = call_stack.last_mut() {
            let v = frame.node;
            let neighbor_opt = adj
                .get(&v)
                .and_then(|list| list.get(frame.next_neighbor_idx).copied());
            if let Some(w) = neighbor_opt {
                frame.next_neighbor_idx = frame.next_neighbor_idx.saturating_add(1);
                if !indices.contains_key(&w) {
                    indices.insert(w, next_index);
                    lowlink.insert(w, next_index);
                    next_index = next_index.saturating_add(1);
                    tarjan_stack.push(w);
                    on_stack.insert(w);
                    call_stack.push(TarjanFrame {
                        node: w,
                        next_neighbor_idx: 0,
                    });
                } else if on_stack.contains(&w) {
                    let w_idx = indices.get(&w).copied().unwrap_or(usize::MAX);
                    let v_low = lowlink.get(&v).copied().unwrap_or(usize::MAX);
                    if w_idx < v_low {
                        lowlink.insert(v, w_idx);
                    }
                }
            } else {
                call_stack.pop();
                let v_low = lowlink.get(&v).copied().unwrap_or(usize::MAX);
                let v_idx = indices.get(&v).copied().unwrap_or(usize::MAX);
                if let Some(parent) = call_stack.last() {
                    let p_low = lowlink.get(&parent.node).copied().unwrap_or(usize::MAX);
                    if v_low < p_low {
                        lowlink.insert(parent.node, v_low);
                    }
                }
                if v_low == v_idx {
                    let mut comp = Vec::new();
                    while let Some(w) = tarjan_stack.pop() {
                        on_stack.remove(&w);
                        comp.push(w);
                        if w == v {
                            break;
                        }
                    }
                    comp.sort();
                    raw_components.push(comp);
                }
            }
        }
    }

    let mut node_to_comp: BTreeMap<TrackNodeId, usize> = BTreeMap::new();
    for (idx, comp) in raw_components.iter().enumerate() {
        for node_id in comp {
            node_to_comp.insert(*node_id, idx);
        }
    }

    let mut comp_internal_edges: Vec<Vec<RouteEdgeId>> = vec![Vec::new(); raw_components.len()];
    let mut comp_self_loop: Vec<bool> = vec![false; raw_components.len()];
    let mut comp_has_delayed_feedback: Vec<bool> = vec![false; raw_components.len()];
    let mut condensed_adj: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
    let mut condensed_indeg: BTreeMap<usize, usize> = BTreeMap::new();
    for idx in 0..raw_components.len() {
        condensed_adj.insert(idx, BTreeSet::new());
        condensed_indeg.insert(idx, 0);
    }

    for edge in edges.values() {
        if !include_disabled && !edge.enabled {
            continue;
        }
        let (Some(&u_comp), Some(&v_comp)) =
            (node_to_comp.get(&edge.from), node_to_comp.get(&edge.to))
        else {
            continue;
        };
        if u_comp == v_comp {
            if let Some(list) = comp_internal_edges.get_mut(u_comp) {
                list.push(edge.id);
            }
            if edge.from == edge.to {
                comp_self_loop[u_comp] = true;
            }
            if edge.explicit_feedback_allowed
                && edge.delay_samples >= config.min_feedback_delay_samples
            {
                comp_has_delayed_feedback[u_comp] = true;
            }
        } else {
            let inserted = condensed_adj.entry(u_comp).or_default().insert(v_comp);
            if inserted && let Some(deg) = condensed_indeg.get_mut(&v_comp) {
                *deg = deg.saturating_add(1);
            }
        }
    }

    let mut components = Vec::with_capacity(raw_components.len());
    let mut cyclic_components = Vec::new();
    for (idx, comp_nodes) in raw_components.into_iter().enumerate() {
        let internal_edge_ids = comp_internal_edges.get(idx).cloned().unwrap_or_default();
        let has_self_loop = comp_self_loop.get(idx).copied().unwrap_or(false);
        let is_cyclic = comp_nodes.len() > 1 || has_self_loop;
        let has_delayed_fb = comp_has_delayed_feedback.get(idx).copied().unwrap_or(false);
        let (classification, severity) = if !is_cyclic {
            (None, SeverityLevel::Info)
        } else if has_delayed_fb
            && config.feedback_policy == FeedbackPolicy::AllowExplicitDelayedFeedback
        {
            (
                Some(CycleClassification::FeedbackBridge),
                SeverityLevel::Warning,
            )
        } else if comp_nodes.len() == 1 && has_self_loop {
            (Some(CycleClassification::SelfLoop), SeverityLevel::Critical)
        } else if comp_nodes.len() == 2 {
            (
                Some(CycleClassification::SimpleDirectCycle),
                SeverityLevel::Critical,
            )
        } else {
            (
                Some(CycleClassification::MultiNodeStronglyConnectedCluster),
                SeverityLevel::Critical,
            )
        };
        if let Some(cls) = classification
            && cyclic_components.len() < config.max_scc_report_count
        {
            let mut node_labels = Vec::with_capacity(comp_nodes.len());
            for id in &comp_nodes {
                node_labels.push(id.to_string());
            }
            let message_zh = format!(
                "检测到{}（分量#{}，节点数={}，内部边数={}）：[{}]",
                cls.label_zh(),
                idx,
                comp_nodes.len(),
                internal_edge_ids.len(),
                node_labels.join(" -> ")
            );
            cyclic_components.push(CycleDiagnostic {
                component_index: idx,
                classification: cls,
                severity,
                nodes: comp_nodes.clone(),
                edges: internal_edge_ids.clone(),
                message_zh,
            });
        }
        components.push(SccComponent {
            index: idx,
            nodes: comp_nodes,
            internal_edge_ids,
            has_self_loop,
            is_cyclic,
            classification,
            severity,
        });
    }

    let mut ready = BTreeSet::new();
    for (&idx, &deg) in &condensed_indeg {
        if deg == 0 {
            ready.insert(idx);
        }
    }
    let mut condensed_topo_order = Vec::with_capacity(components.len());
    let mut depth_map: BTreeMap<usize, usize> = BTreeMap::new();
    while let Some(u) = ready.pop_first() {
        condensed_topo_order.push(u);
        let base_depth = depth_map.get(&u).copied().unwrap_or(0);
        if let Some(neighbors) = condensed_adj.get(&u) {
            for &v in neighbors {
                let candidate_depth = base_depth.saturating_add(1);
                let prev = depth_map.get(&v).copied().unwrap_or(0);
                if candidate_depth > prev {
                    depth_map.insert(v, candidate_depth);
                }
                if let Some(deg) = condensed_indeg.get_mut(&v) {
                    *deg = deg.saturating_sub(1);
                    if *deg == 0 {
                        ready.insert(v);
                    }
                }
            }
        }
    }
    let max_topological_depth = depth_map.values().copied().max().unwrap_or(0);
    let has_cycles = !cyclic_components.is_empty();

    TarjanSccResult {
        components,
        cyclic_components,
        condensed_topo_order,
        max_topological_depth,
        has_cycles,
    }
}

#[cfg(test)]
mod tests;

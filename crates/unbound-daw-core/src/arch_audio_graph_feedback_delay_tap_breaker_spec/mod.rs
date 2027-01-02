use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_BLOCK_SIZE_SAMPLES: u32 = 256;
const MIN_BLOCK_SIZE_SAMPLES: u32 = 1;
const MAX_BLOCK_SIZE_SAMPLES: u32 = 65_536;
const DEFAULT_SAMPLE_RATE_HZ: u32 = 48_000;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 768_000;
const DEFAULT_MAX_SINGLE_EDGE_GAIN: f64 = 0.95;
const DEFAULT_MAX_LOOP_ROUNDTRIP_GAIN: f64 = 0.98;
const DEFAULT_SOFT_CLIP_CEILING: f64 = 1.0;
const DEFAULT_MAX_INSERTED_TAPS: usize = 64;
const DEFAULT_LATENCY_WARNING_SAMPLES: u32 = 4_096;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;
const GAIN_EPSILON: f64 = 1.0e-9;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct AudioNodeId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct RoutingEdgeId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct FeedbackTapId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AudioNodeKind {
    HardwareInput,
    FeedbackTapRead,
    Track,
    EffectInsert,
    SidechainDetector,
    AuxBus,
    MasterBus,
    FeedbackTapWrite,
    HardwareOutput,
}

impl AudioNodeKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::HardwareInput => "硬件输入",
            Self::FeedbackTapRead => "反馈延迟抽头读取端",
            Self::Track => "音轨",
            Self::EffectInsert => "插入效果器",
            Self::SidechainDetector => "侧链检测器",
            Self::AuxBus => "辅助母线",
            Self::MasterBus => "主输出母线",
            Self::FeedbackTapWrite => "反馈延迟抽头写入端",
            Self::HardwareOutput => "硬件输出",
        }
    }

    pub fn schedule_priority(self) -> u8 {
        match self {
            Self::HardwareInput => 0,
            Self::FeedbackTapRead => 1,
            Self::Track => 2,
            Self::EffectInsert => 3,
            Self::SidechainDetector => 4,
            Self::AuxBus => 5,
            Self::MasterBus => 6,
            Self::FeedbackTapWrite => 7,
            Self::HardwareOutput => 8,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RoutingEdgeKind {
    MainSignal,
    GroupBus,
    MonitorTap,
    AuxSend,
    SidechainKey,
    FeedbackTapReturn,
}

impl RoutingEdgeKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MainSignal => "主信号路由",
            Self::GroupBus => "编组母线路由",
            Self::MonitorTap => "监听抽头路由",
            Self::AuxSend => "辅助发送路由",
            Self::SidechainKey => "侧链键控路由",
            Self::FeedbackTapReturn => "单块延迟抽头回流路由",
        }
    }

    pub fn cut_priority(self) -> u8 {
        match self {
            Self::SidechainKey => 5,
            Self::AuxSend => 4,
            Self::MonitorTap => 3,
            Self::GroupBus => 2,
            Self::MainSignal => 1,
            Self::FeedbackTapReturn => 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Critical,
}

impl DiagnosticSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Info => "提示",
            Self::Warning => "警告",
            Self::Critical => "严重",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiagnosticCode {
    FeedbackCycleDetected,
    SelfLoopBroken,
    BackEdgeBrokenWithDelayTap,
    FeedbackGainClamped,
    LoopRoundtripGainClamped,
    DcBlockerRecommended,
    LatencyBudgetExceeded,
    IsolatedNodeDetected,
}

impl DiagnosticCode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::FeedbackCycleDetected => "检测到反馈环",
            Self::SelfLoopBroken => "已断开自环反馈",
            Self::BackEdgeBrokenWithDelayTap => "已插入单块延迟抽头断环",
            Self::FeedbackGainClamped => "反馈单边增益已钳位保护",
            Self::LoopRoundtripGainClamped => "反馈环路总增益已衰减保护",
            Self::DcBlockerRecommended => "反馈环路已启用直流阻断保护",
            Self::LatencyBudgetExceeded => "关键路径总延迟超出告警阈值",
            Self::IsolatedNodeDetected => "检测到孤立音频节点",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BreakerDiagnostic {
    pub severity: DiagnosticSeverity,
    pub code: DiagnosticCode,
    pub node_id: Option<AudioNodeId>,
    pub edge_id: Option<RoutingEdgeId>,
    pub tap_id: Option<FeedbackTapId>,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum FeedbackBreakerError {
    InvalidBlockSize {
        block_size_samples: u32,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidSafetyPolicy {
        detail: String,
    },
    DuplicateNodeId {
        node_id: AudioNodeId,
    },
    DuplicateEdgeId {
        edge_id: RoutingEdgeId,
    },
    MissingNodeReference {
        edge_id: RoutingEdgeId,
        node_id: AudioNodeId,
        is_source: bool,
    },
    InvalidChannelCount {
        node_id: AudioNodeId,
        channels: u16,
    },
    InvalidEdgeGain {
        edge_id: RoutingEdgeId,
        gain_linear: f64,
    },
    FeedbackGainExceedsSafetyLimit {
        edge_id: RoutingEdgeId,
        actual_gain_linear: f64,
        max_allowed_gain_linear: f64,
    },
    LoopRoundtripGainExceedsSafetyLimit {
        scc_index: usize,
        roundtrip_gain_linear: f64,
        max_allowed_gain_linear: f64,
    },
    MaxTapCountExceeded {
        required_taps: usize,
        max_allowed_taps: usize,
    },
    IdSpaceExhausted {
        entity: &'static str,
    },
    ResidualCycleAfterBreaking {
        remaining_nodes: Vec<AudioNodeId>,
    },
}

impl fmt::Display for FeedbackBreakerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidBlockSize { block_size_samples } => write!(
                f,
                "音频块大小无效：{} 采样，必须在 {} 至 {} 之间",
                block_size_samples, MIN_BLOCK_SIZE_SAMPLES, MAX_BLOCK_SIZE_SAMPLES
            ),
            Self::InvalidSampleRate { sample_rate_hz } => write!(
                f,
                "采样率无效：{} 赫兹，必须在 {} 至 {} 之间",
                sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ
            ),
            Self::InvalidSafetyPolicy { detail } => {
                write!(f, "反馈安全策略配置无效：{}", detail)
            }
            Self::DuplicateNodeId { node_id } => {
                write!(f, "音频处理图中存在重复节点编号：{}", node_id.0)
            }
            Self::DuplicateEdgeId { edge_id } => {
                write!(f, "音频处理图中存在重复路由边编号：{}", edge_id.0)
            }
            Self::MissingNodeReference {
                edge_id,
                node_id,
                is_source,
            } => {
                let endpoint = if *is_source {
                    "源节点"
                } else {
                    "目标节点"
                };
                write!(
                    f,
                    "路由边 {} 引用了不存在的{}：{}",
                    edge_id.0, endpoint, node_id.0
                )
            }
            Self::InvalidChannelCount { node_id, channels } => write!(
                f,
                "节点 {} 的声道数无效：{}，至少需要 1 个声道",
                node_id.0, channels
            ),
            Self::InvalidEdgeGain {
                edge_id,
                gain_linear,
            } => write!(
                f,
                "路由边 {} 的线性增益无效：{}，必须为有限非负数",
                edge_id.0, gain_linear
            ),
            Self::FeedbackGainExceedsSafetyLimit {
                edge_id,
                actual_gain_linear,
                max_allowed_gain_linear,
            } => write!(
                f,
                "反馈路由边 {} 的增益 {:.4} 超出单边安全上限 {:.4}，且策略禁止自动钳位",
                edge_id.0, actual_gain_linear, max_allowed_gain_linear
            ),
            Self::LoopRoundtripGainExceedsSafetyLimit {
                scc_index,
                roundtrip_gain_linear,
                max_allowed_gain_linear,
            } => write!(
                f,
                "强连通分量 {} 的反馈环路总增益 {:.4} 超出安全上限 {:.4}，且策略禁止自动衰减",
                scc_index, roundtrip_gain_linear, max_allowed_gain_linear
            ),
            Self::MaxTapCountExceeded {
                required_taps,
                max_allowed_taps,
            } => write!(
                f,
                "所需单块延迟抽头数量 {} 超出配置上限 {}",
                required_taps, max_allowed_taps
            ),
            Self::IdSpaceExhausted { entity } => {
                write!(f, "无法为{}分配新的唯一编号，编号空间已耗尽", entity)
            }
            Self::ResidualCycleAfterBreaking { remaining_nodes } => write!(
                f,
                "单块延迟断环后仍检测到残留环路，未完成拓扑排序的节点数：{}",
                remaining_nodes.len()
            ),
        }
    }
}

impl Error for FeedbackBreakerError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioNodeSpec {
    pub id: AudioNodeId,
    pub name: String,
    pub kind: AudioNodeKind,
    pub latency_samples: u32,
    pub channels: u16,
    pub bypassed: bool,
}

impl AudioNodeSpec {
    pub fn effective_latency_samples(&self) -> u32 {
        if self.bypassed {
            0
        } else {
            self.latency_samples
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoutingEdgeSpec {
    pub id: RoutingEdgeId,
    pub from: AudioNodeId,
    pub to: AudioNodeId,
    pub kind: RoutingEdgeKind,
    pub gain_linear: f64,
    pub pre_fader: bool,
    pub enabled: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct AudioRoutingGraph {
    pub nodes: BTreeMap<AudioNodeId, AudioNodeSpec>,
    pub edges: BTreeMap<RoutingEdgeId, RoutingEdgeSpec>,
}

impl AudioRoutingGraph {
    pub fn new() -> Self {
        Self {
            nodes: BTreeMap::new(),
            edges: BTreeMap::new(),
        }
    }

    pub fn add_node(&mut self, node: AudioNodeSpec) -> Result<(), FeedbackBreakerError> {
        if node.channels == 0 {
            return Err(FeedbackBreakerError::InvalidChannelCount {
                node_id: node.id,
                channels: node.channels,
            });
        }
        if self.nodes.contains_key(&node.id) {
            return Err(FeedbackBreakerError::DuplicateNodeId { node_id: node.id });
        }
        self.nodes.insert(node.id, node);
        Ok(())
    }

    pub fn add_edge(&mut self, edge: RoutingEdgeSpec) -> Result<(), FeedbackBreakerError> {
        if !edge.gain_linear.is_finite() || edge.gain_linear < 0.0 {
            return Err(FeedbackBreakerError::InvalidEdgeGain {
                edge_id: edge.id,
                gain_linear: edge.gain_linear,
            });
        }
        if self.edges.contains_key(&edge.id) {
            return Err(FeedbackBreakerError::DuplicateEdgeId { edge_id: edge.id });
        }
        if !self.nodes.contains_key(&edge.from) {
            return Err(FeedbackBreakerError::MissingNodeReference {
                edge_id: edge.id,
                node_id: edge.from,
                is_source: true,
            });
        }
        if !self.nodes.contains_key(&edge.to) {
            return Err(FeedbackBreakerError::MissingNodeReference {
                edge_id: edge.id,
                node_id: edge.to,
                is_source: false,
            });
        }
        self.edges.insert(edge.id, edge);
        Ok(())
    }

    pub fn validate(&self) -> Result<(), FeedbackBreakerError> {
        for (node_id, node) in &self.nodes {
            if node.channels == 0 {
                return Err(FeedbackBreakerError::InvalidChannelCount {
                    node_id: *node_id,
                    channels: node.channels,
                });
            }
        }
        for (edge_id, edge) in &self.edges {
            if !edge.gain_linear.is_finite() || edge.gain_linear < 0.0 {
                return Err(FeedbackBreakerError::InvalidEdgeGain {
                    edge_id: *edge_id,
                    gain_linear: edge.gain_linear,
                });
            }
            if !self.nodes.contains_key(&edge.from) {
                return Err(FeedbackBreakerError::MissingNodeReference {
                    edge_id: *edge_id,
                    node_id: edge.from,
                    is_source: true,
                });
            }
            if !self.nodes.contains_key(&edge.to) {
                return Err(FeedbackBreakerError::MissingNodeReference {
                    edge_id: *edge_id,
                    node_id: edge.to,
                    is_source: false,
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FeedbackSafetyPolicy {
    pub max_single_edge_gain_linear: f64,
    pub max_loop_roundtrip_gain_linear: f64,
    pub auto_clamp_gain: bool,
    pub require_dc_blocker_in_loop: bool,
    pub soft_clip_ceiling_linear: f64,
}

impl Default for FeedbackSafetyPolicy {
    fn default() -> Self {
        Self {
            max_single_edge_gain_linear: DEFAULT_MAX_SINGLE_EDGE_GAIN,
            max_loop_roundtrip_gain_linear: DEFAULT_MAX_LOOP_ROUNDTRIP_GAIN,
            auto_clamp_gain: true,
            require_dc_blocker_in_loop: true,
            soft_clip_ceiling_linear: DEFAULT_SOFT_CLIP_CEILING,
        }
    }
}

impl FeedbackSafetyPolicy {
    pub fn validate(&self) -> Result<(), FeedbackBreakerError> {
        if !self.max_single_edge_gain_linear.is_finite()
            || self.max_single_edge_gain_linear <= 0.0
            || self.max_single_edge_gain_linear > 1.0
        {
            return Err(FeedbackBreakerError::InvalidSafetyPolicy {
                detail: "单边反馈增益上限必须位于 (0.0, 1.0] 区间内".to_string(),
            });
        }
        if !self.max_loop_roundtrip_gain_linear.is_finite()
            || self.max_loop_roundtrip_gain_linear <= 0.0
            || self.max_loop_roundtrip_gain_linear >= 1.0
        {
            return Err(FeedbackBreakerError::InvalidSafetyPolicy {
                detail: "环路总增益安全上限必须严格位于 (0.0, 1.0) 区间内以防止发散自激"
                    .to_string(),
            });
        }
        if !self.soft_clip_ceiling_linear.is_finite() || self.soft_clip_ceiling_linear <= 0.0 {
            return Err(FeedbackBreakerError::InvalidSafetyPolicy {
                detail: "软削波限幅门限必须为正有限值".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FeedbackBreakerConfig {
    pub block_size_samples: u32,
    pub sample_rate_hz: u32,
    pub max_inserted_taps: usize,
    pub latency_warning_threshold_samples: u32,
    pub prefer_aux_and_sidechain_cuts: bool,
    pub safety_policy: FeedbackSafetyPolicy,
}

impl Default for FeedbackBreakerConfig {
    fn default() -> Self {
        Self {
            block_size_samples: DEFAULT_BLOCK_SIZE_SAMPLES,
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            max_inserted_taps: DEFAULT_MAX_INSERTED_TAPS,
            latency_warning_threshold_samples: DEFAULT_LATENCY_WARNING_SAMPLES,
            prefer_aux_and_sidechain_cuts: true,
            safety_policy: FeedbackSafetyPolicy::default(),
        }
    }
}

impl FeedbackBreakerConfig {
    pub fn validate(&self) -> Result<(), FeedbackBreakerError> {
        if self.block_size_samples < MIN_BLOCK_SIZE_SAMPLES
            || self.block_size_samples > MAX_BLOCK_SIZE_SAMPLES
        {
            return Err(FeedbackBreakerError::InvalidBlockSize {
                block_size_samples: self.block_size_samples,
            });
        }
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(FeedbackBreakerError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        self.safety_policy.validate()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StronglyConnectedComponent {
    pub index: usize,
    pub nodes: Vec<AudioNodeId>,
    pub internal_edges: Vec<RoutingEdgeId>,
    pub has_feedback_cycle: bool,
    pub is_self_loop: bool,
    pub max_observed_roundtrip_gain: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FeedbackDelayTapSpec {
    pub tap_id: FeedbackTapId,
    pub replaced_edge_id: RoutingEdgeId,
    pub source_node: AudioNodeId,
    pub target_node: AudioNodeId,
    pub write_node_id: AudioNodeId,
    pub read_node_id: AudioNodeId,
    pub write_edge_id: RoutingEdgeId,
    pub read_edge_id: RoutingEdgeId,
    pub original_edge_kind: RoutingEdgeKind,
    pub delay_samples: u32,
    pub channels: u16,
    pub original_gain_linear: f64,
    pub effective_gain_linear: f64,
    pub gain_was_clamped: bool,
    pub dc_blocker_enabled: bool,
    pub soft_clip_ceiling_linear: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BrokenGraphEdge {
    pub id: RoutingEdgeId,
    pub from: AudioNodeId,
    pub to: AudioNodeId,
    pub kind: RoutingEdgeKind,
    pub gain_linear: f64,
    pub originates_from_tap: Option<FeedbackTapId>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BrokenAudioGraph {
    pub nodes: BTreeMap<AudioNodeId, AudioNodeSpec>,
    pub edges: BTreeMap<RoutingEdgeId, BrokenGraphEdge>,
    pub inserted_write_nodes: BTreeSet<AudioNodeId>,
    pub inserted_read_nodes: BTreeSet<AudioNodeId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EdgeDelayCompensation {
    pub edge_id: RoutingEdgeId,
    pub from: AudioNodeId,
    pub to: AudioNodeId,
    pub upstream_arrival_samples: u32,
    pub required_compensation_samples: u32,
    pub involves_feedback_tap: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeLatencyAudit {
    pub node_id: AudioNodeId,
    pub own_latency_samples: u32,
    pub arrival_latency_samples: u32,
    pub output_latency_samples: u32,
    pub max_input_compensation_samples: u32,
    pub receives_feedback_tap: bool,
    pub feedback_tap_delay_samples: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LatencyCompensationReport {
    pub block_size_samples: u32,
    pub sample_rate_hz: u32,
    pub critical_path_latency_samples: u32,
    pub critical_path_latency_ms: f64,
    pub total_feedback_tap_delay_samples: u32,
    pub node_audits: BTreeMap<AudioNodeId, NodeLatencyAudit>,
    pub edge_compensations: Vec<EdgeDelayCompensation>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FeedbackBreakerPlan {
    pub sccs: Vec<StronglyConnectedComponent>,
    pub feedback_scc_count: usize,
    pub selected_back_edges: Vec<RoutingEdgeId>,
    pub delay_taps: Vec<FeedbackDelayTapSpec>,
    pub broken_graph: BrokenAudioGraph,
    pub execution_order: Vec<AudioNodeId>,
    pub latency_report: LatencyCompensationReport,
    pub diagnostics: Vec<BreakerDiagnostic>,
    pub deterministic_digest: u64,
}

pub fn default_config() -> FeedbackBreakerConfig {
    FeedbackBreakerConfig::default()
}

pub fn detect_strongly_connected_components(
    graph: &AudioRoutingGraph,
) -> Vec<StronglyConnectedComponent> {
    let mut adjacency: BTreeMap<AudioNodeId, Vec<AudioNodeId>> = BTreeMap::new();
    for node_id in graph.nodes.keys() {
        adjacency.insert(*node_id, Vec::new());
    }
    for edge in graph.edges.values() {
        if !edge.enabled {
            continue;
        }
        if let Some(neighbors) = adjacency.get_mut(&edge.from) {
            neighbors.push(edge.to);
        }
    }
    for neighbors in adjacency.values_mut() {
        neighbors.sort();
        neighbors.dedup();
    }

    let mut next_index: usize = 0;
    let mut indices: BTreeMap<AudioNodeId, usize> = BTreeMap::new();
    let mut lowlinks: BTreeMap<AudioNodeId, usize> = BTreeMap::new();
    let mut tarjan_stack: Vec<AudioNodeId> = Vec::new();
    let mut on_stack: BTreeSet<AudioNodeId> = BTreeSet::new();
    let mut raw_components: Vec<Vec<AudioNodeId>> = Vec::new();

    for start_node in graph.nodes.keys().copied() {
        if indices.contains_key(&start_node) {
            continue;
        }
        let mut call_stack: Vec<(AudioNodeId, usize)> = vec![(start_node, 0)];
        indices.insert(start_node, next_index);
        lowlinks.insert(start_node, next_index);
        next_index += 1;
        tarjan_stack.push(start_node);
        on_stack.insert(start_node);

        while let Some((current, neighbor_pos)) = call_stack.pop() {
            let neighbors = adjacency.get(&current).map_or(&[][..], Vec::as_slice);
            if neighbor_pos < neighbors.len() {
                call_stack.push((current, neighbor_pos + 1));
                let target = neighbors[neighbor_pos];
                if !indices.contains_key(&target) {
                    indices.insert(target, next_index);
                    lowlinks.insert(target, next_index);
                    next_index += 1;
                    tarjan_stack.push(target);
                    on_stack.insert(target);
                    call_stack.push((target, 0));
                } else if on_stack.contains(&target) {
                    let target_index = indices.get(&target).map_or(usize::MAX, |v| *v);
                    let cur_low = lowlinks.get(&current).map_or(usize::MAX, |v| *v);
                    if target_index < cur_low {
                        lowlinks.insert(current, target_index);
                    }
                }
            } else {
                let cur_low = lowlinks.get(&current).map_or(usize::MAX, |v| *v);
                let cur_index = indices.get(&current).map_or(usize::MAX, |v| *v);
                if let Some((parent, _)) = call_stack.last().copied() {
                    let parent_low = lowlinks.get(&parent).map_or(usize::MAX, |v| *v);
                    if cur_low < parent_low {
                        lowlinks.insert(parent, cur_low);
                    }
                }
                if cur_low == cur_index {
                    let mut component = Vec::new();
                    while let Some(member) = tarjan_stack.pop() {
                        on_stack.remove(&member);
                        component.push(member);
                        if member == current {
                            break;
                        }
                    }
                    component.sort();
                    raw_components.push(component);
                }
            }
        }
    }

    raw_components.sort_by_key(|comp| comp.first().map_or(AudioNodeId(u32::MAX), |v| *v));

    let mut result = Vec::with_capacity(raw_components.len());
    for (scc_index, nodes) in raw_components.into_iter().enumerate() {
        let member_set: BTreeSet<AudioNodeId> = nodes.iter().copied().collect();
        let mut internal_edges = Vec::new();
        let mut has_self_loop = false;
        for edge in graph.edges.values() {
            if !edge.enabled {
                continue;
            }
            if member_set.contains(&edge.from) && member_set.contains(&edge.to) {
                internal_edges.push(edge.id);
                if edge.from == edge.to {
                    has_self_loop = true;
                }
            }
        }
        internal_edges.sort();
        let is_self_loop = nodes.len() == 1 && has_self_loop;
        let has_feedback_cycle = nodes.len() > 1 || is_self_loop;
        let max_observed_roundtrip_gain = if has_feedback_cycle {
            estimate_max_roundtrip_gain(graph, &nodes, &internal_edges)
        } else {
            0.0
        };
        result.push(StronglyConnectedComponent {
            index: scc_index,
            nodes,
            internal_edges,
            has_feedback_cycle,
            is_self_loop,
            max_observed_roundtrip_gain,
        });
    }
    result
}

fn estimate_max_roundtrip_gain(
    graph: &AudioRoutingGraph,
    scc_nodes: &[AudioNodeId],
    internal_edges: &[RoutingEdgeId],
) -> f64 {
    let mut adj: BTreeMap<AudioNodeId, Vec<(AudioNodeId, f64)>> = BTreeMap::new();
    for node_id in scc_nodes {
        adj.insert(*node_id, Vec::new());
    }
    for edge_id in internal_edges {
        if let Some(edge) = graph.edges.get(edge_id) {
            if let Some(list) = adj.get_mut(&edge.from) {
                list.push((edge.to, edge.gain_linear));
            }
        }
    }

    let mut max_cycle_gain = 0.0_f64;
    let max_depth = scc_nodes.len().min(16);

    for &start in scc_nodes {
        let mut best_gain_to: BTreeMap<AudioNodeId, f64> = BTreeMap::new();
        best_gain_to.insert(start, 1.0);
        for _step in 0..max_depth {
            let mut next_layer: BTreeMap<AudioNodeId, f64> = BTreeMap::new();
            for (u, cur_gain) in &best_gain_to {
                if *cur_gain <= 0.0 {
                    continue;
                }
                if let Some(edges) = adj.get(u) {
                    for &(v, edge_gain) in edges {
                        let candidate = cur_gain * edge_gain;
                        if v == start {
                            if candidate > max_cycle_gain {
                                max_cycle_gain = candidate;
                            }
                        } else {
                            let entry = next_layer.entry(v).or_insert(0.0);
                            if candidate > *entry {
                                *entry = candidate;
                            }
                        }
                    }
                }
            }
            if next_layer.is_empty() {
                break;
            }
            best_gain_to = next_layer;
        }
    }

    max_cycle_gain
}

fn subgraph_has_cycle(
    nodes: &[AudioNodeId],
    active_edges: &BTreeSet<RoutingEdgeId>,
    graph: &AudioRoutingGraph,
) -> bool {
    let mut in_degree: BTreeMap<AudioNodeId, usize> = BTreeMap::new();
    let mut adj: BTreeMap<AudioNodeId, Vec<AudioNodeId>> = BTreeMap::new();
    for &node in nodes {
        in_degree.insert(node, 0);
        adj.insert(node, Vec::new());
    }
    for edge_id in active_edges {
        if let Some(edge) = graph.edges.get(edge_id) {
            if edge.from == edge.to {
                return true;
            }
            if let Some(neighbors) = adj.get_mut(&edge.from) {
                neighbors.push(edge.to);
            }
            if let Some(deg) = in_degree.get_mut(&edge.to) {
                *deg += 1;
            }
        }
    }

    let mut ready: BTreeSet<AudioNodeId> = in_degree
        .iter()
        .filter_map(|(&node, &deg)| if deg == 0 { Some(node) } else { None })
        .collect();
    let mut visited = 0usize;

    while let Some(node) = ready.pop_first() {
        visited += 1;
        if let Some(neighbors) = adj.get(&node) {
            for &target in neighbors {
                if let Some(deg) = in_degree.get_mut(&target) {
                    *deg = deg.saturating_sub(1);
                    if *deg == 0 {
                        ready.insert(target);
                    }
                }
            }
        }
    }

    visited != nodes.len()
}

fn can_reach(
    start: AudioNodeId,
    goal: AudioNodeId,
    active_edges: &BTreeSet<RoutingEdgeId>,
    graph: &AudioRoutingGraph,
) -> bool {
    if start == goal {
        return true;
    }
    let mut adj: BTreeMap<AudioNodeId, Vec<AudioNodeId>> = BTreeMap::new();
    for edge_id in active_edges {
        if let Some(edge) = graph.edges.get(edge_id) {
            adj.entry(edge.from).or_default().push(edge.to);
        }
    }
    let mut visited: BTreeSet<AudioNodeId> = BTreeSet::new();
    let mut stack = vec![start];
    visited.insert(start);
    while let Some(node) = stack.pop() {
        if let Some(neighbors) = adj.get(&node) {
            for &next in neighbors {
                if next == goal {
                    return true;
                }
                if visited.insert(next) {
                    stack.push(next);
                }
            }
        }
    }
    false
}

pub fn select_minimum_feedback_edges(
    graph: &AudioRoutingGraph,
    scc: &StronglyConnectedComponent,
    prefer_aux_and_sidechain_cuts: bool,
) -> Vec<RoutingEdgeId> {
    if !scc.has_feedback_cycle {
        return Vec::new();
    }

    let mut active_edges: BTreeSet<RoutingEdgeId> = scc.internal_edges.iter().copied().collect();
    let mut cut_edges: Vec<RoutingEdgeId> = Vec::new();

    let self_loops: Vec<RoutingEdgeId> = active_edges
        .iter()
        .copied()
        .filter(|edge_id| {
            graph
                .edges
                .get(edge_id)
                .is_some_and(|edge| edge.from == edge.to)
        })
        .collect();
    for edge_id in self_loops {
        active_edges.remove(&edge_id);
        cut_edges.push(edge_id);
    }

    while subgraph_has_cycle(&scc.nodes, &active_edges, graph) {
        let mut candidates: Vec<(u8, u8, u64, RoutingEdgeId)> = Vec::new();
        for &edge_id in &active_edges {
            let Some(edge) = graph.edges.get(&edge_id) else {
                continue;
            };
            if !can_reach(edge.to, edge.from, &active_edges, graph) {
                continue;
            }
            let priority = if prefer_aux_and_sidechain_cuts {
                edge.kind.cut_priority()
            } else {
                1
            };
            let mut trial = active_edges.clone();
            trial.remove(&edge_id);
            let single_cut_clears_all = u8::from(!subgraph_has_cycle(&scc.nodes, &trial, graph));
            let quantized_gain = (edge.gain_linear * 1_000_000.0).round() as u64;
            candidates.push((priority, single_cut_clears_all, quantized_gain, edge_id));
        }

        candidates.sort_by(|a, b| {
            b.0.cmp(&a.0)
                .then_with(|| b.1.cmp(&a.1))
                .then_with(|| a.2.cmp(&b.2))
                .then_with(|| a.3.cmp(&b.3))
        });

        let Some(&(_, _, _, chosen_edge_id)) = candidates.first() else {
            break;
        };
        active_edges.remove(&chosen_edge_id);
        cut_edges.push(chosen_edge_id);
    }

    cut_edges.sort_by(|a, b| {
        let prio_a = graph.edges.get(a).map_or(0, |e| e.kind.cut_priority());
        let prio_b = graph.edges.get(b).map_or(0, |e| e.kind.cut_priority());
        prio_a.cmp(&prio_b).then_with(|| a.cmp(b))
    });

    let mut minimal_cut_edges: Vec<RoutingEdgeId> = Vec::new();
    let mut restored_set = active_edges;
    for edge_id in cut_edges {
        let is_self_loop = graph.edges.get(&edge_id).is_some_and(|e| e.from == e.to);
        if is_self_loop {
            minimal_cut_edges.push(edge_id);
            continue;
        }
        restored_set.insert(edge_id);
        if subgraph_has_cycle(&scc.nodes, &restored_set, graph) {
            restored_set.remove(&edge_id);
            minimal_cut_edges.push(edge_id);
        }
    }

    minimal_cut_edges.sort();
    minimal_cut_edges
}

pub fn kahn_topological_sort(
    broken_graph: &BrokenAudioGraph,
) -> Result<Vec<AudioNodeId>, FeedbackBreakerError> {
    let mut in_degree: BTreeMap<AudioNodeId, usize> = BTreeMap::new();
    let mut outgoing: BTreeMap<AudioNodeId, Vec<AudioNodeId>> = BTreeMap::new();

    for &node_id in broken_graph.nodes.keys() {
        in_degree.insert(node_id, 0);
        outgoing.insert(node_id, Vec::new());
    }

    for edge in broken_graph.edges.values() {
        if let Some(list) = outgoing.get_mut(&edge.from) {
            list.push(edge.to);
        }
        if let Some(deg) = in_degree.get_mut(&edge.to) {
            *deg += 1;
        }
    }

    let mut ready: BTreeSet<(u8, AudioNodeId)> = BTreeSet::new();
    for (&node_id, &deg) in &in_degree {
        if deg == 0 {
            let prio = broken_graph
                .nodes
                .get(&node_id)
                .map_or(u8::MAX, |n| n.kind.schedule_priority());
            ready.insert((prio, node_id));
        }
    }

    let mut order = Vec::with_capacity(broken_graph.nodes.len());
    while let Some((_, node_id)) = ready.pop_first() {
        order.push(node_id);
        if let Some(targets) = outgoing.get(&node_id) {
            for &target in targets {
                if let Some(deg) = in_degree.get_mut(&target) {
                    *deg = deg.saturating_sub(1);
                    if *deg == 0 {
                        let prio = broken_graph
                            .nodes
                            .get(&target)
                            .map_or(u8::MAX, |n| n.kind.schedule_priority());
                        ready.insert((prio, target));
                    }
                }
            }
        }
    }

    if order.len() != broken_graph.nodes.len() {
        let visited: BTreeSet<AudioNodeId> = order.iter().copied().collect();
        let remaining_nodes: Vec<AudioNodeId> = broken_graph
            .nodes
            .keys()
            .copied()
            .filter(|id| !visited.contains(id))
            .collect();
        return Err(FeedbackBreakerError::ResidualCycleAfterBreaking { remaining_nodes });
    }

    Ok(order)
}

pub fn audit_latency_compensation(
    broken_graph: &BrokenAudioGraph,
    execution_order: &[AudioNodeId],
    delay_taps: &[FeedbackDelayTapSpec],
    config: &FeedbackBreakerConfig,
) -> LatencyCompensationReport {
    let tap_delay_by_id: BTreeMap<FeedbackTapId, u32> = delay_taps
        .iter()
        .map(|tap| (tap.tap_id, tap.delay_samples))
        .collect();

    let mut incoming_by_node: BTreeMap<AudioNodeId, Vec<&BrokenGraphEdge>> = BTreeMap::new();
    for &node_id in broken_graph.nodes.keys() {
        incoming_by_node.insert(node_id, Vec::new());
    }
    for edge in broken_graph.edges.values() {
        if let Some(list) = incoming_by_node.get_mut(&edge.to) {
            list.push(edge);
        }
    }

    let mut node_audits: BTreeMap<AudioNodeId, NodeLatencyAudit> = BTreeMap::new();
    let mut edge_compensations: Vec<EdgeDelayCompensation> = Vec::new();
    let mut critical_path_latency_samples: u32 = 0;

    for &node_id in execution_order {
        let own_latency = broken_graph
            .nodes
            .get(&node_id)
            .map_or(0, AudioNodeSpec::effective_latency_samples);
        let incoming = incoming_by_node
            .get(&node_id)
            .map_or(&[][..], Vec::as_slice);

        let mut max_arrival: u32 = 0;
        let mut receives_feedback_tap = broken_graph.inserted_read_nodes.contains(&node_id);
        let mut max_tap_delay: u32 = 0;

        for edge in incoming {
            let upstream_output = node_audits
                .get(&edge.from)
                .map_or(0, |audit| audit.output_latency_samples);
            if upstream_output > max_arrival {
                max_arrival = upstream_output;
            }
            let upstream_has_tap = node_audits
                .get(&edge.from)
                .is_some_and(|audit| audit.receives_feedback_tap);
            let upstream_tap_delay = node_audits
                .get(&edge.from)
                .map_or(0, |audit| audit.feedback_tap_delay_samples);
            let edge_tap_delay = edge
                .originates_from_tap
                .and_then(|tap_id| tap_delay_by_id.get(&tap_id))
                .map_or(0, |v| *v);
            if edge.originates_from_tap.is_some() || upstream_has_tap {
                receives_feedback_tap = true;
                let total_branch_tap = upstream_tap_delay.saturating_add(edge_tap_delay);
                if total_branch_tap > max_tap_delay {
                    max_tap_delay = total_branch_tap;
                }
            }
        }

        let mut max_input_comp: u32 = 0;
        for edge in incoming {
            let upstream_output = node_audits
                .get(&edge.from)
                .map_or(0, |audit| audit.output_latency_samples);
            let required_comp = max_arrival.saturating_sub(upstream_output);
            if required_comp > max_input_comp {
                max_input_comp = required_comp;
            }
            let involves_feedback_tap = edge.originates_from_tap.is_some()
                || node_audits
                    .get(&edge.from)
                    .is_some_and(|audit| audit.receives_feedback_tap);
            edge_compensations.push(EdgeDelayCompensation {
                edge_id: edge.id,
                from: edge.from,
                to: edge.to,
                upstream_arrival_samples: upstream_output,
                required_compensation_samples: required_comp,
                involves_feedback_tap,
            });
        }

        let output_latency = max_arrival.saturating_add(own_latency);
        if output_latency > critical_path_latency_samples {
            critical_path_latency_samples = output_latency;
        }

        node_audits.insert(
            node_id,
            NodeLatencyAudit {
                node_id,
                own_latency_samples: own_latency,
                arrival_latency_samples: max_arrival,
                output_latency_samples: output_latency,
                max_input_compensation_samples: max_input_comp,
                receives_feedback_tap,
                feedback_tap_delay_samples: max_tap_delay,
            },
        );
    }

    edge_compensations.sort_by_key(|item| item.edge_id);

    let total_feedback_tap_delay_samples = delay_taps
        .iter()
        .fold(0u32, |acc, tap| acc.saturating_add(tap.delay_samples));
    let critical_path_latency_ms =
        (f64::from(critical_path_latency_samples) * 1_000.0) / f64::from(config.sample_rate_hz);

    LatencyCompensationReport {
        block_size_samples: config.block_size_samples,
        sample_rate_hz: config.sample_rate_hz,
        critical_path_latency_samples,
        critical_path_latency_ms,
        total_feedback_tap_delay_samples,
        node_audits,
        edge_compensations,
    }
}

pub fn build_feedback_breaker_plan(
    graph: &AudioRoutingGraph,
    config: &FeedbackBreakerConfig,
) -> Result<FeedbackBreakerPlan, FeedbackBreakerError> {
    config.validate()?;
    graph.validate()?;

    let sccs = detect_strongly_connected_components(graph);
    let mut diagnostics: Vec<BreakerDiagnostic> = Vec::new();
    let mut selected_back_edges: Vec<RoutingEdgeId> = Vec::new();
    let mut edge_to_scc: BTreeMap<RoutingEdgeId, usize> = BTreeMap::new();
    let mut feedback_scc_count: usize = 0;

    for scc in &sccs {
        if !scc.has_feedback_cycle {
            continue;
        }
        feedback_scc_count += 1;
        diagnostics.push(BreakerDiagnostic {
            severity: DiagnosticSeverity::Warning,
            code: DiagnosticCode::FeedbackCycleDetected,
            node_id: scc.nodes.first().copied(),
            edge_id: scc.internal_edges.first().copied(),
            tap_id: None,
            message: format!(
                "检测到强连通反馈分量 #{}，包含 {} 个节点与 {} 条内部路由边，估算环路最大增益 {:.4}",
                scc.index,
                scc.nodes.len(),
                scc.internal_edges.len(),
                scc.max_observed_roundtrip_gain
            ),
        });

        let cuts = select_minimum_feedback_edges(graph, scc, config.prefer_aux_and_sidechain_cuts);
        for edge_id in cuts {
            edge_to_scc.insert(edge_id, scc.index);
            selected_back_edges.push(edge_id);
        }
    }

    selected_back_edges.sort();
    selected_back_edges.dedup();

    if selected_back_edges.len() > config.max_inserted_taps {
        return Err(FeedbackBreakerError::MaxTapCountExceeded {
            required_taps: selected_back_edges.len(),
            max_allowed_taps: config.max_inserted_taps,
        });
    }

    let mut next_node_raw = graph.nodes.keys().next_back().map_or(0, |id| id.0);
    let mut next_edge_raw = graph.edges.keys().next_back().map_or(0, |id| id.0);

    let cut_edge_set: BTreeSet<RoutingEdgeId> = selected_back_edges.iter().copied().collect();
    let mut broken_nodes = graph.nodes.clone();
    let mut broken_edges: BTreeMap<RoutingEdgeId, BrokenGraphEdge> = BTreeMap::new();
    let mut inserted_write_nodes: BTreeSet<AudioNodeId> = BTreeSet::new();
    let mut inserted_read_nodes: BTreeSet<AudioNodeId> = BTreeSet::new();
    let mut delay_taps: Vec<FeedbackDelayTapSpec> = Vec::with_capacity(selected_back_edges.len());

    for edge in graph.edges.values() {
        if !edge.enabled || cut_edge_set.contains(&edge.id) {
            continue;
        }
        broken_edges.insert(
            edge.id,
            BrokenGraphEdge {
                id: edge.id,
                from: edge.from,
                to: edge.to,
                kind: edge.kind,
                gain_linear: edge.gain_linear,
                originates_from_tap: None,
            },
        );
    }

    for (tap_idx, &edge_id) in selected_back_edges.iter().enumerate() {
        let Some(edge) = graph.edges.get(&edge_id) else {
            continue;
        };
        let tap_id = FeedbackTapId((tap_idx as u32) + 1);
        let scc_index = edge_to_scc.get(&edge_id).map_or(0, |v| *v);
        let scc_roundtrip = sccs
            .get(scc_index)
            .map_or(edge.gain_linear, |scc| scc.max_observed_roundtrip_gain);

        let mut effective_gain = edge.gain_linear;
        let mut gain_was_clamped = false;

        if effective_gain > config.safety_policy.max_single_edge_gain_linear + GAIN_EPSILON {
            if !config.safety_policy.auto_clamp_gain {
                return Err(FeedbackBreakerError::FeedbackGainExceedsSafetyLimit {
                    edge_id,
                    actual_gain_linear: effective_gain,
                    max_allowed_gain_linear: config.safety_policy.max_single_edge_gain_linear,
                });
            }
            let before = effective_gain;
            effective_gain = config.safety_policy.max_single_edge_gain_linear;
            gain_was_clamped = true;
            diagnostics.push(BreakerDiagnostic {
                severity: DiagnosticSeverity::Warning,
                code: DiagnosticCode::FeedbackGainClamped,
                node_id: Some(edge.from),
                edge_id: Some(edge_id),
                tap_id: Some(tap_id),
                message: format!(
                    "反馈路由边 {}（{}）增益由 {:.4} 钳位至单边安全上限 {:.4}",
                    edge_id.0,
                    edge.kind.label_zh(),
                    before,
                    effective_gain
                ),
            });
        }

        if scc_roundtrip > config.safety_policy.max_loop_roundtrip_gain_linear + GAIN_EPSILON {
            let scaled_roundtrip = if edge.gain_linear > GAIN_EPSILON {
                scc_roundtrip * (effective_gain / edge.gain_linear)
            } else {
                0.0
            };
            if scaled_roundtrip > config.safety_policy.max_loop_roundtrip_gain_linear + GAIN_EPSILON
            {
                if !config.safety_policy.auto_clamp_gain {
                    return Err(FeedbackBreakerError::LoopRoundtripGainExceedsSafetyLimit {
                        scc_index,
                        roundtrip_gain_linear: scaled_roundtrip,
                        max_allowed_gain_linear: config
                            .safety_policy
                            .max_loop_roundtrip_gain_linear,
                    });
                }
                let ratio = config.safety_policy.max_loop_roundtrip_gain_linear / scaled_roundtrip;
                let before = effective_gain;
                effective_gain =
                    (effective_gain * ratio).min(config.safety_policy.max_single_edge_gain_linear);
                gain_was_clamped = true;
                diagnostics.push(BreakerDiagnostic {
                    severity: DiagnosticSeverity::Warning,
                    code: DiagnosticCode::LoopRoundtripGainClamped,
                    node_id: Some(edge.to),
                    edge_id: Some(edge_id),
                    tap_id: Some(tap_id),
                    message: format!(
                        "强连通分量 #{} 估算环路总增益 {:.4} 超限，已将抽头 #{} 回流增益由 {:.4} 衰减至 {:.4}",
                        scc_index, scc_roundtrip, tap_id.0, before, effective_gain
                    ),
                });
            }
        }

        next_node_raw =
            next_node_raw
                .checked_add(1)
                .ok_or(FeedbackBreakerError::IdSpaceExhausted {
                    entity: "单块延迟抽头写入节点",
                })?;
        let write_node_id = AudioNodeId(next_node_raw);

        next_node_raw =
            next_node_raw
                .checked_add(1)
                .ok_or(FeedbackBreakerError::IdSpaceExhausted {
                    entity: "单块延迟抽头读取节点",
                })?;
        let read_node_id = AudioNodeId(next_node_raw);

        next_edge_raw =
            next_edge_raw
                .checked_add(1)
                .ok_or(FeedbackBreakerError::IdSpaceExhausted {
                    entity: "单块延迟抽头写入路由边",
                })?;
        let write_edge_id = RoutingEdgeId(next_edge_raw);

        next_edge_raw =
            next_edge_raw
                .checked_add(1)
                .ok_or(FeedbackBreakerError::IdSpaceExhausted {
                    entity: "单块延迟抽头回流路由边",
                })?;
        let read_edge_id = RoutingEdgeId(next_edge_raw);

        let src_channels = graph.nodes.get(&edge.from).map_or(2, |n| n.channels);
        let dst_channels = graph.nodes.get(&edge.to).map_or(2, |n| n.channels);
        let tap_channels = src_channels.max(dst_channels);

        broken_nodes.insert(
            write_node_id,
            AudioNodeSpec {
                id: write_node_id,
                name: format!("单块反馈抽头写入#{}", tap_id.0),
                kind: AudioNodeKind::FeedbackTapWrite,
                latency_samples: 0,
                channels: tap_channels,
                bypassed: false,
            },
        );
        broken_nodes.insert(
            read_node_id,
            AudioNodeSpec {
                id: read_node_id,
                name: format!("单块反馈抽头读取#{}", tap_id.0),
                kind: AudioNodeKind::FeedbackTapRead,
                latency_samples: 0,
                channels: tap_channels,
                bypassed: false,
            },
        );
        inserted_write_nodes.insert(write_node_id);
        inserted_read_nodes.insert(read_node_id);

        broken_edges.insert(
            write_edge_id,
            BrokenGraphEdge {
                id: write_edge_id,
                from: edge.from,
                to: write_node_id,
                kind: edge.kind,
                gain_linear: 1.0,
                originates_from_tap: None,
            },
        );
        broken_edges.insert(
            read_edge_id,
            BrokenGraphEdge {
                id: read_edge_id,
                from: read_node_id,
                to: edge.to,
                kind: RoutingEdgeKind::FeedbackTapReturn,
                gain_linear: effective_gain,
                originates_from_tap: Some(tap_id),
            },
        );

        let tap_spec = FeedbackDelayTapSpec {
            tap_id,
            replaced_edge_id: edge_id,
            source_node: edge.from,
            target_node: edge.to,
            write_node_id,
            read_node_id,
            write_edge_id,
            read_edge_id,
            original_edge_kind: edge.kind,
            delay_samples: config.block_size_samples,
            channels: tap_channels,
            original_gain_linear: edge.gain_linear,
            effective_gain_linear: effective_gain,
            gain_was_clamped,
            dc_blocker_enabled: config.safety_policy.require_dc_blocker_in_loop,
            soft_clip_ceiling_linear: config.safety_policy.soft_clip_ceiling_linear,
        };

        let break_code = if edge.from == edge.to {
            DiagnosticCode::SelfLoopBroken
        } else {
            DiagnosticCode::BackEdgeBrokenWithDelayTap
        };
        diagnostics.push(BreakerDiagnostic {
            severity: DiagnosticSeverity::Info,
            code: break_code,
            node_id: Some(edge.from),
            edge_id: Some(edge_id),
            tap_id: Some(tap_id),
            message: format!(
                "已将回边 {}（{}，节点 {} -> 节点 {}）替换为单块延迟抽头 #{}，引入 {} 采样延迟",
                edge_id.0,
                edge.kind.label_zh(),
                edge.from.0,
                edge.to.0,
                tap_id.0,
                config.block_size_samples
            ),
        });

        if config.safety_policy.require_dc_blocker_in_loop {
            diagnostics.push(BreakerDiagnostic {
                severity: DiagnosticSeverity::Info,
                code: DiagnosticCode::DcBlockerRecommended,
                node_id: Some(read_node_id),
                edge_id: Some(read_edge_id),
                tap_id: Some(tap_id),
                message: format!(
                    "单块延迟抽头 #{} 已启用直流阻断与 {:.2} 软削波保护",
                    tap_id.0, config.safety_policy.soft_clip_ceiling_linear
                ),
            });
        }

        delay_taps.push(tap_spec);
    }

    let broken_graph = BrokenAudioGraph {
        nodes: broken_nodes,
        edges: broken_edges,
        inserted_write_nodes,
        inserted_read_nodes,
    };

    let execution_order = kahn_topological_sort(&broken_graph)?;
    let latency_report =
        audit_latency_compensation(&broken_graph, &execution_order, &delay_taps, config);

    if latency_report.critical_path_latency_samples > config.latency_warning_threshold_samples {
        diagnostics.push(BreakerDiagnostic {
            severity: DiagnosticSeverity::Warning,
            code: DiagnosticCode::LatencyBudgetExceeded,
            node_id: None,
            edge_id: None,
            tap_id: None,
            message: format!(
                "关键路径总延迟 {} 采样（{:.2} 毫秒）超过告警阈值 {} 采样",
                latency_report.critical_path_latency_samples,
                latency_report.critical_path_latency_ms,
                config.latency_warning_threshold_samples
            ),
        });
    }

    let mut connected_nodes: BTreeSet<AudioNodeId> = BTreeSet::new();
    for edge in broken_graph.edges.values() {
        connected_nodes.insert(edge.from);
        connected_nodes.insert(edge.to);
    }
    for &node_id in graph.nodes.keys() {
        if !connected_nodes.contains(&node_id) {
            diagnostics.push(BreakerDiagnostic {
                severity: DiagnosticSeverity::Info,
                code: DiagnosticCode::IsolatedNodeDetected,
                node_id: Some(node_id),
                edge_id: None,
                tap_id: None,
                message: format!("音频节点 {} 当前无任何启用路由边连接", node_id.0),
            });
        }
    }

    let deterministic_digest = compute_plan_digest(
        feedback_scc_count,
        &selected_back_edges,
        &delay_taps,
        &execution_order,
        &latency_report,
    );

    Ok(FeedbackBreakerPlan {
        sccs,
        feedback_scc_count,
        selected_back_edges,
        delay_taps,
        broken_graph,
        execution_order,
        latency_report,
        diagnostics,
        deterministic_digest,
    })
}

fn fnv1a_update_u64(hash: &mut u64, value: u64) {
    for byte in value.to_le_bytes() {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(FNV1A_PRIME);
    }
}

fn compute_plan_digest(
    feedback_scc_count: usize,
    selected_back_edges: &[RoutingEdgeId],
    delay_taps: &[FeedbackDelayTapSpec],
    execution_order: &[AudioNodeId],
    latency_report: &LatencyCompensationReport,
) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    fnv1a_update_u64(&mut hash, feedback_scc_count as u64);
    fnv1a_update_u64(&mut hash, selected_back_edges.len() as u64);
    for edge_id in selected_back_edges {
        fnv1a_update_u64(&mut hash, u64::from(edge_id.0));
    }
    for tap in delay_taps {
        fnv1a_update_u64(&mut hash, u64::from(tap.tap_id.0));
        fnv1a_update_u64(&mut hash, u64::from(tap.replaced_edge_id.0));
        fnv1a_update_u64(&mut hash, u64::from(tap.write_node_id.0));
        fnv1a_update_u64(&mut hash, u64::from(tap.read_node_id.0));
        fnv1a_update_u64(&mut hash, u64::from(tap.delay_samples));
        fnv1a_update_u64(&mut hash, tap.effective_gain_linear.to_bits());
    }
    for node_id in execution_order {
        fnv1a_update_u64(&mut hash, u64::from(node_id.0));
    }
    fnv1a_update_u64(
        &mut hash,
        u64::from(latency_report.critical_path_latency_samples),
    );
    for comp in &latency_report.edge_compensations {
        fnv1a_update_u64(&mut hash, u64::from(comp.edge_id.0));
        fnv1a_update_u64(&mut hash, u64::from(comp.required_compensation_samples));
    }
    hash
}

#[cfg(test)]
mod tests;

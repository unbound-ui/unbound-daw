use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::error::Error;
use std::fmt;

const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;
const FIRST_BREAK_NODE_BASE: u64 = 0xF000_0000_0000_0001;
const FIRST_VIRTUAL_EDGE_BASE: u64 = 0xE000_0000_0000_0001;
const MIN_BLOCK_SIZE_SAMPLES: u32 = 16;
const MAX_BLOCK_SIZE_SAMPLES: u32 = 8192;
const MIN_SAMPLE_RATE_HZ: u32 = 8000;
const MAX_SAMPLE_RATE_HZ: u32 = 384000;
const MIN_GAIN_DB_FLOOR: f64 = -120.0;
const ZERO_GAIN_EPSILON: f64 = 1e-12;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EdgeId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PortIndex(pub u16);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NodeKind {
    InputBus,
    TrackChannel,
    SendReturnBus,
    PluginProcessor,
    MixerSummingBus,
    MasterOutput,
    DelayBreakTap,
    SidechainTap,
}

impl NodeKind {
    pub fn display_zh(self) -> &'static str {
        match self {
            Self::InputBus => "输入总线",
            Self::TrackChannel => "轨道通道",
            Self::SendReturnBus => "发送返回总线",
            Self::PluginProcessor => "插件处理器",
            Self::MixerSummingBus => "混音求和总线",
            Self::MasterOutput => "主输出总线",
            Self::DelayBreakTap => "单块延迟断环节点",
            Self::SidechainTap => "侧链抽头节点",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FeedbackEdgePolicy {
    Forbidden,
    AllowWithOneBlockDelay,
    AllowWithMinBlockDelay,
}

impl FeedbackEdgePolicy {
    pub fn display_zh(self) -> &'static str {
        match self {
            Self::Forbidden => "禁止反馈",
            Self::AllowWithOneBlockDelay => "允许单块延迟反馈",
            Self::AllowWithMinBlockDelay => "允许最小块延迟反馈",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HowlingClampMode {
    ClampEdgeGain,
    ClampLoopProduct,
    RejectExceedingGain,
}

impl HowlingClampMode {
    pub fn display_zh(self) -> &'static str {
        match self {
            Self::ClampEdgeGain => "单边增益钳制",
            Self::ClampLoopProduct => "环路乘积衰减钳制",
            Self::RejectExceedingGain => "超限增益直接拦截",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum DelayGuardError {
    InvalidBlockSize {
        block_size_samples: u32,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidGainThreshold {
        field: &'static str,
        value: f64,
    },
    InvalidSafetyHeadroom {
        headroom_db: f64,
    },
    DuplicateNode {
        node_id: NodeId,
    },
    NodeNotFound {
        node_id: NodeId,
    },
    EmptyNodeLabel {
        node_id: NodeId,
    },
    InvalidPortCount {
        node_id: NodeId,
    },
    NodeHasActiveEdges {
        node_id: NodeId,
        edge_count: usize,
    },
    DuplicateEdge {
        edge_id: EdgeId,
    },
    EdgeNotFound {
        edge_id: EdgeId,
    },
    PortOutOfRange {
        edge_id: EdgeId,
        node_id: NodeId,
        port: PortIndex,
        max_ports: u16,
    },
    NonFiniteEdgeGain {
        edge_id: EdgeId,
        gain_linear: f64,
    },
    SelfLoopForbidden {
        edge_id: EdgeId,
        node_id: NodeId,
    },
    InsufficientFeedbackDelay {
        edge_id: EdgeId,
        declared_delay_samples: u32,
        required_delay_samples: u32,
    },
    IllegalZeroDelayCycle {
        violations: Vec<CycleViolation>,
    },
    FeedbackGainExceedsLimit {
        scc_id: usize,
        edge_ids: Vec<EdgeId>,
        measured_gain: f64,
        limit_gain: f64,
    },
    TooManyCyclicSccs {
        found: usize,
        limit: usize,
    },
    ResidualCycleDetected {
        unresolved_node_ids: Vec<NodeId>,
    },
    InvariantBroken {
        detail: String,
    },
}

impl fmt::Display for DelayGuardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidBlockSize { block_size_samples } => write!(
                f,
                "音频块大小无效：{} 采样（允许范围 {}..={}）",
                block_size_samples, MIN_BLOCK_SIZE_SAMPLES, MAX_BLOCK_SIZE_SAMPLES
            ),
            Self::InvalidSampleRate { sample_rate_hz } => write!(
                f,
                "采样率无效：{} Hz（允许范围 {}..={}）",
                sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ
            ),
            Self::InvalidGainThreshold { field, value } => write!(
                f,
                "增益阈值字段「{}」数值无效：{:.6}（必须为有限正数）",
                field, value
            ),
            Self::InvalidSafetyHeadroom { headroom_db } => {
                write!(f, "安全余量无效：{:.3} dB（必须为有限非正值）", headroom_db)
            }
            Self::DuplicateNode { node_id } => {
                write!(f, "重复的音频图节点标识：{}", node_id.0)
            }
            Self::NodeNotFound { node_id } => {
                write!(f, "未找到指定的音频图节点：{}", node_id.0)
            }
            Self::EmptyNodeLabel { node_id } => {
                write!(f, "节点 {} 的名称标签不能为空", node_id.0)
            }
            Self::InvalidPortCount { node_id } => {
                write!(f, "节点 {} 的输入与输出端口不能同时为零", node_id.0)
            }
            Self::NodeHasActiveEdges {
                node_id,
                edge_count,
            } => write!(
                f,
                "无法移除节点 {}：仍存在 {} 条关联路由边",
                node_id.0, edge_count
            ),
            Self::DuplicateEdge { edge_id } => {
                write!(f, "重复的路由边标识：{}", edge_id.0)
            }
            Self::EdgeNotFound { edge_id } => {
                write!(f, "未找到指定的路由边：{}", edge_id.0)
            }
            Self::PortOutOfRange {
                edge_id,
                node_id,
                port,
                max_ports,
            } => write!(
                f,
                "路由边 {} 在节点 {} 上的端口索引 {} 越界（可用端口数 {}）",
                edge_id.0, node_id.0, port.0, max_ports
            ),
            Self::NonFiniteEdgeGain {
                edge_id,
                gain_linear,
            } => write!(
                f,
                "路由边 {} 的线性增益 {} 不是有限数值",
                edge_id.0, gain_linear
            ),
            Self::SelfLoopForbidden { edge_id, node_id } => write!(
                f,
                "检测到非法自环边 {}（节点 {} 指向自身），当前策略不允许自环",
                edge_id.0, node_id.0
            ),
            Self::InsufficientFeedbackDelay {
                edge_id,
                declared_delay_samples,
                required_delay_samples,
            } => write!(
                f,
                "反馈边 {} 声明延迟 {} 采样不足，至少需要 {} 采样",
                edge_id.0, declared_delay_samples, required_delay_samples
            ),
            Self::IllegalZeroDelayCycle { violations } => {
                let mut parts = Vec::with_capacity(violations.len());
                for v in violations {
                    parts.push(v.detail.clone());
                }
                write!(
                    f,
                    "检测到 {} 处非法零延迟反馈环路：{}",
                    violations.len(),
                    parts.join("；")
                )
            }
            Self::FeedbackGainExceedsLimit {
                scc_id,
                edge_ids,
                measured_gain,
                limit_gain,
            } => {
                let ids: Vec<String> = edge_ids.iter().map(|e| e.0.to_string()).collect();
                write!(
                    f,
                    "强连通分量 {} 反馈增益超出防啸叫上限：实测 {:.4} > 上限 {:.4}（涉及边：[{}]）",
                    scc_id,
                    measured_gain,
                    limit_gain,
                    ids.join(", ")
                )
            }
            Self::TooManyCyclicSccs { found, limit } => write!(
                f,
                "反馈环路分量数量超出上限：检测到 {} 个，允许上限 {} 个",
                found, limit
            ),
            Self::ResidualCycleDetected {
                unresolved_node_ids,
            } => {
                let ids: Vec<String> = unresolved_node_ids
                    .iter()
                    .map(|n| n.0.to_string())
                    .collect();
                write!(
                    f,
                    "断环后拓扑排序仍检测到残余环路，未解析节点：[{}]",
                    ids.join(", ")
                )
            }
            Self::InvariantBroken { detail } => {
                write!(f, "音频路由图不变量校验失败：{}", detail)
            }
        }
    }
}

impl Error for DelayGuardError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioGraphNode {
    pub id: NodeId,
    pub label: String,
    pub kind: NodeKind,
    pub input_ports: u16,
    pub output_ports: u16,
    pub internal_latency_samples: u32,
    pub bypassed: bool,
}

impl AudioGraphNode {
    pub fn new(
        id: NodeId,
        label: &str,
        kind: NodeKind,
        input_ports: u16,
        output_ports: u16,
    ) -> Self {
        Self {
            id,
            label: label.to_owned(),
            kind,
            input_ports,
            output_ports,
            internal_latency_samples: 0,
            bypassed: false,
        }
    }

    pub fn with_internal_latency(mut self, samples: u32) -> Self {
        self.internal_latency_samples = samples;
        self
    }

    pub fn with_bypassed(mut self, bypassed: bool) -> Self {
        self.bypassed = bypassed;
        self
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioGraphEdge {
    pub id: EdgeId,
    pub from_node: NodeId,
    pub from_port: PortIndex,
    pub to_node: NodeId,
    pub to_port: PortIndex,
    pub gain_linear: f64,
    pub policy: FeedbackEdgePolicy,
    pub declared_delay_samples: u32,
    pub muted: bool,
    pub tag: String,
}

impl AudioGraphEdge {
    pub fn new(id: EdgeId, from_node: NodeId, to_node: NodeId, gain_linear: f64) -> Self {
        Self {
            id,
            from_node,
            from_port: PortIndex(0),
            to_node,
            to_port: PortIndex(0),
            gain_linear,
            policy: FeedbackEdgePolicy::Forbidden,
            declared_delay_samples: 0,
            muted: false,
            tag: String::new(),
        }
    }

    pub fn with_ports(mut self, from_port: PortIndex, to_port: PortIndex) -> Self {
        self.from_port = from_port;
        self.to_port = to_port;
        self
    }

    pub fn with_policy(mut self, policy: FeedbackEdgePolicy) -> Self {
        self.policy = policy;
        self
    }

    pub fn with_declared_delay(mut self, samples: u32) -> Self {
        self.declared_delay_samples = samples;
        self
    }

    pub fn with_muted(mut self, muted: bool) -> Self {
        self.muted = muted;
        self
    }

    pub fn with_tag(mut self, tag: &str) -> Self {
        self.tag = tag.to_owned();
        self
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GuardPolicyConfig {
    pub block_size_samples: u32,
    pub sample_rate_hz: u32,
    pub max_edge_feedback_gain_linear: f64,
    pub max_loop_gain_product: f64,
    pub safety_headroom_db: f64,
    pub howling_clamp_mode: HowlingClampMode,
    pub max_scc_count: usize,
    pub allow_self_loop_with_delay: bool,
    pub require_finite_gains: bool,
}

impl GuardPolicyConfig {
    pub fn default_studio() -> Self {
        Self {
            block_size_samples: 128,
            sample_rate_hz: 48000,
            max_edge_feedback_gain_linear: 0.95,
            max_loop_gain_product: 0.92,
            safety_headroom_db: -0.5,
            howling_clamp_mode: HowlingClampMode::ClampEdgeGain,
            max_scc_count: 256,
            allow_self_loop_with_delay: true,
            require_finite_gains: true,
        }
    }

    pub fn live_safe() -> Self {
        Self {
            block_size_samples: 64,
            sample_rate_hz: 48000,
            max_edge_feedback_gain_linear: 0.85,
            max_loop_gain_product: 0.80,
            safety_headroom_db: -1.5,
            howling_clamp_mode: HowlingClampMode::ClampLoopProduct,
            max_scc_count: 128,
            allow_self_loop_with_delay: true,
            require_finite_gains: true,
        }
    }

    pub fn strict_zero_feedback() -> Self {
        Self {
            block_size_samples: 128,
            sample_rate_hz: 48000,
            max_edge_feedback_gain_linear: 0.90,
            max_loop_gain_product: 0.85,
            safety_headroom_db: -1.0,
            howling_clamp_mode: HowlingClampMode::RejectExceedingGain,
            max_scc_count: 0,
            allow_self_loop_with_delay: false,
            require_finite_gains: true,
        }
    }

    pub fn validate(&self) -> Result<(), DelayGuardError> {
        if !(MIN_BLOCK_SIZE_SAMPLES..=MAX_BLOCK_SIZE_SAMPLES).contains(&self.block_size_samples) {
            return Err(DelayGuardError::InvalidBlockSize {
                block_size_samples: self.block_size_samples,
            });
        }
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz) {
            return Err(DelayGuardError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if !self.max_edge_feedback_gain_linear.is_finite()
            || self.max_edge_feedback_gain_linear <= 0.0
            || self.max_edge_feedback_gain_linear >= 1.0
        {
            return Err(DelayGuardError::InvalidGainThreshold {
                field: "max_edge_feedback_gain_linear",
                value: self.max_edge_feedback_gain_linear,
            });
        }
        if !self.max_loop_gain_product.is_finite()
            || self.max_loop_gain_product <= 0.0
            || self.max_loop_gain_product >= 1.0
        {
            return Err(DelayGuardError::InvalidGainThreshold {
                field: "max_loop_gain_product",
                value: self.max_loop_gain_product,
            });
        }
        if !self.safety_headroom_db.is_finite() || self.safety_headroom_db > 0.0 {
            return Err(DelayGuardError::InvalidSafetyHeadroom {
                headroom_db: self.safety_headroom_db,
            });
        }
        Ok(())
    }

    pub fn effective_edge_gain_ceiling(&self) -> f64 {
        let headroom_linear = db_to_linear(self.safety_headroom_db);
        self.max_edge_feedback_gain_linear * headroom_linear
    }

    pub fn effective_loop_gain_ceiling(&self) -> f64 {
        let headroom_linear = db_to_linear(self.safety_headroom_db);
        self.max_loop_gain_product * headroom_linear
    }

    pub fn block_duration_ms(&self) -> f64 {
        (f64::from(self.block_size_samples) * 1000.0) / f64::from(self.sample_rate_hz)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TarjanScc {
    pub id: usize,
    pub nodes: Vec<NodeId>,
    pub edges: Vec<EdgeId>,
    pub is_cycle: bool,
    pub is_self_loop: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct InsertedDelayBreak {
    pub break_node_id: NodeId,
    pub original_edge_id: EdgeId,
    pub from_node: NodeId,
    pub to_node: NodeId,
    pub inserted_delay_samples: u32,
    pub original_gain_linear: f64,
    pub clamped_gain_linear: f64,
    pub was_clamped: bool,
    pub policy: FeedbackEdgePolicy,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GainClampEvent {
    pub edge_id: EdgeId,
    pub scc_id: usize,
    pub original_gain_linear: f64,
    pub clamped_gain_linear: f64,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CycleViolation {
    pub scc_id: usize,
    pub nodes: Vec<NodeId>,
    pub blocking_edge_ids: Vec<EdgeId>,
    pub minimum_required_delay_samples: u32,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GuardedAudioGraph {
    pub nodes: BTreeMap<NodeId, AudioGraphNode>,
    pub edges: BTreeMap<EdgeId, AudioGraphEdge>,
    pub execution_order: Vec<NodeId>,
    pub inserted_breaks: Vec<InsertedDelayBreak>,
    pub clamped_events: Vec<GainClampEvent>,
    pub sccs: Vec<TarjanScc>,
    pub max_loop_delay_samples: u32,
    pub block_size_samples: u32,
    pub fingerprint: u64,
}

impl GuardedAudioGraph {
    pub fn has_zero_delay_cycle(&self) -> bool {
        let dag_edges = self.active_dag_edges();
        kahn_topological_sort(&self.nodes, &dag_edges).is_err()
    }

    pub fn break_count(&self) -> usize {
        self.inserted_breaks.len()
    }

    pub fn clamped_count(&self) -> usize {
        self.clamped_events.len()
    }

    pub fn cycle_scc_count(&self) -> usize {
        self.sccs.iter().filter(|s| s.is_cycle).count()
    }

    pub fn fingerprint_hex(&self) -> String {
        format!("{:016x}", self.fingerprint)
    }

    fn active_dag_edges(&self) -> Vec<&AudioGraphEdge> {
        self.edges.values().filter(|e| !e.muted).collect()
    }

    pub fn verify_dag_invariants(&self) -> Result<(), DelayGuardError> {
        if self.execution_order.len() != self.nodes.len() {
            return Err(DelayGuardError::InvariantBroken {
                detail: format!(
                    "执行序列节点数 {} 与图节点总数 {} 不一致",
                    self.execution_order.len(),
                    self.nodes.len()
                ),
            });
        }
        let mut position_map: BTreeMap<NodeId, usize> = BTreeMap::new();
        for (idx, node_id) in self.execution_order.iter().enumerate() {
            if !self.nodes.contains_key(node_id) {
                return Err(DelayGuardError::InvariantBroken {
                    detail: format!("执行序列包含不存在的节点 {}", node_id.0),
                });
            }
            if position_map.insert(*node_id, idx).is_some() {
                return Err(DelayGuardError::InvariantBroken {
                    detail: format!("执行序列中节点 {} 重复出现", node_id.0),
                });
            }
        }
        for edge in self.edges.values() {
            if edge.muted {
                continue;
            }
            let from_pos = match position_map.get(&edge.from_node) {
                Some(p) => *p,
                None => {
                    return Err(DelayGuardError::InvariantBroken {
                        detail: format!("路由边 {} 的源节点 {} 缺失", edge.id.0, edge.from_node.0),
                    });
                }
            };
            let to_pos = match position_map.get(&edge.to_node) {
                Some(p) => *p,
                None => {
                    return Err(DelayGuardError::InvariantBroken {
                        detail: format!("路由边 {} 的目标节点 {} 缺失", edge.id.0, edge.to_node.0),
                    });
                }
            };
            if from_pos >= to_pos {
                return Err(DelayGuardError::InvariantBroken {
                    detail: format!(
                        "路由边 {} ({} -> {}) 违反拓扑序（{} >= {}）",
                        edge.id.0, edge.from_node.0, edge.to_node.0, from_pos, to_pos
                    ),
                });
            }
            if !edge.gain_linear.is_finite() {
                return Err(DelayGuardError::InvariantBroken {
                    detail: format!("路由边 {} 增益非有限值", edge.id.0),
                });
            }
        }
        for brk in &self.inserted_breaks {
            if brk.inserted_delay_samples < self.block_size_samples {
                return Err(DelayGuardError::InvariantBroken {
                    detail: format!(
                        "断环节点 {} 插入延迟 {} 低于块大小 {}",
                        brk.break_node_id.0, brk.inserted_delay_samples, self.block_size_samples
                    ),
                });
            }
            if !self.nodes.contains_key(&brk.break_node_id) {
                return Err(DelayGuardError::InvariantBroken {
                    detail: format!("断环节点 {} 未注册到结果图中", brk.break_node_id.0),
                });
            }
        }
        Ok(())
    }

    pub fn audit_summary_zh(&self) -> String {
        format!(
            "音频路由图守卫审计：节点 {} 个，有效路由边 {} 条，检测到强连通分量 {} 个（含环 {} 个），插入单块延迟断环 {} 处，防啸叫增益钳制 {} 处，最大环路延迟 {} 采样，块大小 {} 采样，拓扑指纹 {}",
            self.nodes.len(),
            self.edges.values().filter(|e| !e.muted).count(),
            self.sccs.len(),
            self.cycle_scc_count(),
            self.inserted_breaks.len(),
            self.clamped_events.len(),
            self.max_loop_delay_samples,
            self.block_size_samples,
            self.fingerprint_hex()
        )
    }
}

#[derive(Debug, Clone)]
pub struct FeedbackLoopDelayGuard {
    config: GuardPolicyConfig,
    nodes: BTreeMap<NodeId, AudioGraphNode>,
    edges: BTreeMap<EdgeId, AudioGraphEdge>,
    next_break_node_id: u64,
    next_virtual_edge_id: u64,
}

impl FeedbackLoopDelayGuard {
    pub fn new(config: GuardPolicyConfig) -> Result<Self, DelayGuardError> {
        config.validate()?;
        Ok(Self {
            config,
            nodes: BTreeMap::new(),
            edges: BTreeMap::new(),
            next_break_node_id: FIRST_BREAK_NODE_BASE,
            next_virtual_edge_id: FIRST_VIRTUAL_EDGE_BASE,
        })
    }

    pub fn config(&self) -> &GuardPolicyConfig {
        &self.config
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    pub fn edge_count(&self) -> usize {
        self.edges.len()
    }

    pub fn get_node(&self, node_id: NodeId) -> Option<&AudioGraphNode> {
        self.nodes.get(&node_id)
    }

    pub fn get_edge(&self, edge_id: EdgeId) -> Option<&AudioGraphEdge> {
        self.edges.get(&edge_id)
    }

    pub fn add_node(&mut self, node: AudioGraphNode) -> Result<(), DelayGuardError> {
        if self.nodes.contains_key(&node.id) {
            return Err(DelayGuardError::DuplicateNode { node_id: node.id });
        }
        if node.label.trim().is_empty() {
            return Err(DelayGuardError::EmptyNodeLabel { node_id: node.id });
        }
        if node.input_ports == 0 && node.output_ports == 0 {
            return Err(DelayGuardError::InvalidPortCount { node_id: node.id });
        }
        self.nodes.insert(node.id, node);
        Ok(())
    }

    pub fn remove_node(&mut self, node_id: NodeId) -> Result<(), DelayGuardError> {
        if !self.nodes.contains_key(&node_id) {
            return Err(DelayGuardError::NodeNotFound { node_id });
        }
        let attached = self
            .edges
            .values()
            .filter(|e| e.from_node == node_id || e.to_node == node_id)
            .count();
        if attached > 0 {
            return Err(DelayGuardError::NodeHasActiveEdges {
                node_id,
                edge_count: attached,
            });
        }
        self.nodes.remove(&node_id);
        Ok(())
    }

    pub fn add_edge(&mut self, edge: AudioGraphEdge) -> Result<(), DelayGuardError> {
        if self.edges.contains_key(&edge.id) {
            return Err(DelayGuardError::DuplicateEdge { edge_id: edge.id });
        }
        let from_node = match self.nodes.get(&edge.from_node) {
            Some(n) => n,
            None => {
                return Err(DelayGuardError::NodeNotFound {
                    node_id: edge.from_node,
                });
            }
        };
        let to_node = match self.nodes.get(&edge.to_node) {
            Some(n) => n,
            None => {
                return Err(DelayGuardError::NodeNotFound {
                    node_id: edge.to_node,
                });
            }
        };
        if edge.from_port.0 >= from_node.output_ports {
            return Err(DelayGuardError::PortOutOfRange {
                edge_id: edge.id,
                node_id: edge.from_node,
                port: edge.from_port,
                max_ports: from_node.output_ports,
            });
        }
        if edge.to_port.0 >= to_node.input_ports {
            return Err(DelayGuardError::PortOutOfRange {
                edge_id: edge.id,
                node_id: edge.to_node,
                port: edge.to_port,
                max_ports: to_node.input_ports,
            });
        }
        if self.config.require_finite_gains && !edge.gain_linear.is_finite() {
            return Err(DelayGuardError::NonFiniteEdgeGain {
                edge_id: edge.id,
                gain_linear: edge.gain_linear,
            });
        }
        self.edges.insert(edge.id, edge);
        Ok(())
    }

    pub fn remove_edge(&mut self, edge_id: EdgeId) -> Result<AudioGraphEdge, DelayGuardError> {
        self.edges
            .remove(&edge_id)
            .ok_or(DelayGuardError::EdgeNotFound { edge_id })
    }

    pub fn update_edge_gain(
        &mut self,
        edge_id: EdgeId,
        gain_linear: f64,
    ) -> Result<(), DelayGuardError> {
        if self.config.require_finite_gains && !gain_linear.is_finite() {
            return Err(DelayGuardError::NonFiniteEdgeGain {
                edge_id,
                gain_linear,
            });
        }
        let edge = self
            .edges
            .get_mut(&edge_id)
            .ok_or(DelayGuardError::EdgeNotFound { edge_id })?;
        edge.gain_linear = gain_linear;
        Ok(())
    }

    pub fn update_edge_policy(
        &mut self,
        edge_id: EdgeId,
        policy: FeedbackEdgePolicy,
    ) -> Result<(), DelayGuardError> {
        let edge = self
            .edges
            .get_mut(&edge_id)
            .ok_or(DelayGuardError::EdgeNotFound { edge_id })?;
        edge.policy = policy;
        Ok(())
    }

    pub fn detect_sccs(&self) -> Vec<TarjanScc> {
        let node_ids: Vec<NodeId> = self.nodes.keys().copied().collect();
        let mut adjacency: BTreeMap<NodeId, Vec<(NodeId, EdgeId)>> = BTreeMap::new();
        let mut self_loop_edges: BTreeSet<EdgeId> = BTreeSet::new();
        for id in &node_ids {
            adjacency.insert(*id, Vec::new());
        }
        for edge in self.edges.values() {
            if edge.muted {
                continue;
            }
            if edge.from_node == edge.to_node {
                self_loop_edges.insert(edge.id);
            }
            if let Some(list) = adjacency.get_mut(&edge.from_node) {
                list.push((edge.to_node, edge.id));
            }
        }
        for list in adjacency.values_mut() {
            list.sort_by_key(|(to, eid)| (*to, *eid));
        }

        let mut next_index: usize = 0;
        let mut indices: BTreeMap<NodeId, usize> = BTreeMap::new();
        let mut lowlinks: BTreeMap<NodeId, usize> = BTreeMap::new();
        let mut on_stack: BTreeSet<NodeId> = BTreeSet::new();
        let mut tarjan_stack: Vec<NodeId> = Vec::new();
        let mut call_stack: Vec<(NodeId, usize)> = Vec::new();
        let mut raw_sccs: Vec<Vec<NodeId>> = Vec::new();

        for start in &node_ids {
            if indices.contains_key(start) {
                continue;
            }
            indices.insert(*start, next_index);
            lowlinks.insert(*start, next_index);
            next_index += 1;
            tarjan_stack.push(*start);
            on_stack.insert(*start);
            call_stack.push((*start, 0));

            while let Some((v, neighbor_idx)) = call_stack.pop() {
                let neighbors = match adjacency.get(&v) {
                    Some(n) => n,
                    None => continue,
                };
                if neighbor_idx < neighbors.len() {
                    call_stack.push((v, neighbor_idx + 1));
                    let w = neighbors[neighbor_idx].0;
                    if !indices.contains_key(&w) {
                        indices.insert(w, next_index);
                        lowlinks.insert(w, next_index);
                        next_index += 1;
                        tarjan_stack.push(w);
                        on_stack.insert(w);
                        call_stack.push((w, 0));
                    } else if on_stack.contains(&w) {
                        let w_index = match indices.get(&w) {
                            Some(x) => *x,
                            None => 0,
                        };
                        let v_low = match lowlinks.get(&v) {
                            Some(x) => *x,
                            None => 0,
                        };
                        if w_index < v_low {
                            lowlinks.insert(v, w_index);
                        }
                    }
                } else {
                    let v_low = match lowlinks.get(&v) {
                        Some(x) => *x,
                        None => 0,
                    };
                    let v_index = match indices.get(&v) {
                        Some(x) => *x,
                        None => 0,
                    };
                    if v_low == v_index {
                        let mut comp = Vec::new();
                        while let Some(w) = tarjan_stack.pop() {
                            on_stack.remove(&w);
                            comp.push(w);
                            if w == v {
                                break;
                            }
                        }
                        comp.sort();
                        raw_sccs.push(comp);
                    }
                    if let Some((parent, _)) = call_stack.last().copied() {
                        let p_low = match lowlinks.get(&parent) {
                            Some(x) => *x,
                            None => 0,
                        };
                        if v_low < p_low {
                            lowlinks.insert(parent, v_low);
                        }
                    }
                }
            }
        }

        raw_sccs.sort_by(|a, b| a.cmp(b));

        let mut results = Vec::with_capacity(raw_sccs.len());
        for (scc_id, comp_nodes) in raw_sccs.into_iter().enumerate() {
            let comp_set: BTreeSet<NodeId> = comp_nodes.iter().copied().collect();
            let mut comp_edges = Vec::new();
            let mut has_self_loop = false;
            for edge in self.edges.values() {
                if edge.muted {
                    continue;
                }
                if comp_set.contains(&edge.from_node) && comp_set.contains(&edge.to_node) {
                    comp_edges.push(edge.id);
                    if self_loop_edges.contains(&edge.id) {
                        has_self_loop = true;
                    }
                }
            }
            comp_edges.sort();
            let is_self_loop = comp_nodes.len() == 1 && has_self_loop;
            let is_cycle = comp_nodes.len() > 1 || has_self_loop;
            results.push(TarjanScc {
                id: scc_id,
                nodes: comp_nodes,
                edges: comp_edges,
                is_cycle,
                is_self_loop,
            });
        }
        results
    }

    pub fn evaluate_loop_gain(&self, edge_ids: &[EdgeId]) -> Result<f64, DelayGuardError> {
        let mut product = 1.0_f64;
        for edge_id in edge_ids {
            let edge = self
                .edges
                .get(edge_id)
                .ok_or(DelayGuardError::EdgeNotFound { edge_id: *edge_id })?;
            if !edge.gain_linear.is_finite() {
                return Err(DelayGuardError::NonFiniteEdgeGain {
                    edge_id: *edge_id,
                    gain_linear: edge.gain_linear,
                });
            }
            if edge.muted {
                return Ok(0.0);
            }
            product *= edge.gain_linear.abs();
        }
        Ok(product)
    }

    pub fn validate_only(&self) -> Result<Vec<TarjanScc>, DelayGuardError> {
        let sccs = self.detect_sccs();
        let cyclic_count = sccs.iter().filter(|s| s.is_cycle).count();
        if cyclic_count > self.config.max_scc_count {
            return Err(DelayGuardError::TooManyCyclicSccs {
                found: cyclic_count,
                limit: self.config.max_scc_count,
            });
        }
        let mut violations = Vec::new();
        for scc in &sccs {
            if !scc.is_cycle {
                continue;
            }
            if scc.is_self_loop && !self.config.allow_self_loop_with_delay {
                if let Some(edge_id) = scc.edges.first().copied() {
                    return Err(DelayGuardError::SelfLoopForbidden {
                        edge_id,
                        node_id: scc.nodes[0],
                    });
                }
            }
            let (eligible, forbidden) = self.partition_scc_edges(scc);
            for eid in &eligible {
                if let Some(edge) = self.edges.get(eid) {
                    if edge.policy == FeedbackEdgePolicy::AllowWithMinBlockDelay
                        && edge.declared_delay_samples < self.config.block_size_samples
                    {
                        return Err(DelayGuardError::InsufficientFeedbackDelay {
                            edge_id: edge.id,
                            declared_delay_samples: edge.declared_delay_samples,
                            required_delay_samples: self.config.block_size_samples,
                        });
                    }
                }
            }
            if let Some(residual) = self.find_residual_cycle_in_scc(scc, &forbidden) {
                violations.push(residual);
            }
        }
        if !violations.is_empty() {
            return Err(DelayGuardError::IllegalZeroDelayCycle { violations });
        }
        Ok(sccs)
    }

    pub fn build_guarded_graph(&self) -> Result<GuardedAudioGraph, DelayGuardError> {
        let sccs = self.validate_only()?;

        let mut out_nodes = self.nodes.clone();
        let mut out_edges = self.edges.clone();
        let mut inserted_breaks: Vec<InsertedDelayBreak> = Vec::new();
        let mut clamped_events: Vec<GainClampEvent> = Vec::new();
        let mut max_loop_delay_samples: u32 = 0;

        let mut break_id_cursor = self.next_break_node_id;
        let mut edge_id_cursor = self.next_virtual_edge_id;

        let edge_ceiling = self.config.effective_edge_gain_ceiling();
        let loop_ceiling = self.config.effective_loop_gain_ceiling();

        let mut break_edge_ids_seen: BTreeSet<EdgeId> = BTreeSet::new();

        for scc in &sccs {
            if !scc.is_cycle {
                continue;
            }
            let (eligible, _forbidden) = self.partition_scc_edges(scc);
            let mut scc_break_gains: BTreeMap<EdgeId, (f64, bool, String)> = BTreeMap::new();

            let mut loop_product = 1.0_f64;
            for eid in &scc.edges {
                if let Some(edge) = self.edges.get(eid) {
                    if !edge.muted {
                        loop_product *= edge.gain_linear.abs();
                    }
                }
            }

            match self.config.howling_clamp_mode {
                HowlingClampMode::RejectExceedingGain => {
                    for eid in &eligible {
                        if let Some(edge) = self.edges.get(eid) {
                            if edge.gain_linear.abs() > edge_ceiling {
                                return Err(DelayGuardError::FeedbackGainExceedsLimit {
                                    scc_id: scc.id,
                                    edge_ids: vec![*eid],
                                    measured_gain: edge.gain_linear.abs(),
                                    limit_gain: edge_ceiling,
                                });
                            }
                        }
                    }
                    if loop_product > loop_ceiling {
                        return Err(DelayGuardError::FeedbackGainExceedsLimit {
                            scc_id: scc.id,
                            edge_ids: scc.edges.clone(),
                            measured_gain: loop_product,
                            limit_gain: loop_ceiling,
                        });
                    }
                }
                HowlingClampMode::ClampEdgeGain => {
                    for eid in &eligible {
                        if let Some(edge) = self.edges.get(eid) {
                            let (clamped, did_clamp) = clamp_feedback_gain(
                                edge.gain_linear,
                                edge_ceiling.min(loop_ceiling),
                            );
                            let reason = if did_clamp {
                                format!(
                                    "反馈边增益 {:.4} 超过安全上限 {:.4}，已钳制防啸叫",
                                    edge.gain_linear.abs(),
                                    edge_ceiling.min(loop_ceiling)
                                )
                            } else {
                                String::new()
                            };
                            scc_break_gains.insert(*eid, (clamped, did_clamp, reason));
                        }
                    }
                }
                HowlingClampMode::ClampLoopProduct => {
                    let mut edge_working: BTreeMap<EdgeId, f64> = BTreeMap::new();
                    let mut non_break_product = 1.0_f64;
                    for eid in &scc.edges {
                        if let Some(edge) = self.edges.get(eid) {
                            if eligible.contains(eid) {
                                let (c, _) = clamp_feedback_gain(edge.gain_linear, edge_ceiling);
                                edge_working.insert(*eid, c);
                            } else if !edge.muted {
                                non_break_product *= edge.gain_linear.abs();
                            }
                        }
                    }
                    let break_product: f64 = edge_working.values().map(|g| g.abs()).product();
                    let effective_product = non_break_product * break_product;
                    let scale = if effective_product > loop_ceiling && !eligible.is_empty() {
                        let ratio = loop_ceiling / effective_product;
                        ratio.powf(1.0 / (eligible.len() as f64))
                    } else {
                        1.0
                    };
                    for eid in &eligible {
                        if let Some(edge) = self.edges.get(eid) {
                            let base_clamped = match edge_working.get(eid) {
                                Some(x) => *x,
                                None => edge.gain_linear,
                            };
                            let final_gain = base_clamped * scale;
                            let did_clamp =
                                (final_gain - edge.gain_linear).abs() > ZERO_GAIN_EPSILON;
                            let reason = if did_clamp {
                                format!(
                                    "环路总增益乘积 {:.4} 超过防啸叫上限 {:.4}，已按比例衰减",
                                    loop_product, loop_ceiling
                                )
                            } else {
                                String::new()
                            };
                            scc_break_gains.insert(*eid, (final_gain, did_clamp, reason));
                        }
                    }
                }
            }

            for eid in &eligible {
                if !break_edge_ids_seen.insert(*eid) {
                    continue;
                }
                let original_edge = match out_edges.remove(eid) {
                    Some(e) => e,
                    None => continue,
                };
                let (clamped_gain, was_clamped, reason) = match scc_break_gains.get(eid) {
                    Some(val) => val.clone(),
                    None => (original_edge.gain_linear, false, String::new()),
                };
                if was_clamped {
                    clamped_events.push(GainClampEvent {
                        edge_id: original_edge.id,
                        scc_id: scc.id,
                        original_gain_linear: original_edge.gain_linear,
                        clamped_gain_linear: clamped_gain,
                        reason,
                    });
                }

                let inserted_delay = original_edge
                    .declared_delay_samples
                    .max(self.config.block_size_samples);
                if inserted_delay > max_loop_delay_samples {
                    max_loop_delay_samples = inserted_delay;
                }

                let break_node_id = NodeId(break_id_cursor);
                break_id_cursor += 1;
                let break_label = format!(
                    "延迟断环_{}_{}_{}",
                    original_edge.from_node.0, original_edge.to_node.0, original_edge.id.0
                );
                let break_node =
                    AudioGraphNode::new(break_node_id, &break_label, NodeKind::DelayBreakTap, 1, 1)
                        .with_internal_latency(inserted_delay);
                out_nodes.insert(break_node_id, break_node);

                let virtual_edge_id = EdgeId(edge_id_cursor);
                edge_id_cursor += 1;
                let virtual_edge = AudioGraphEdge::new(
                    virtual_edge_id,
                    break_node_id,
                    original_edge.to_node,
                    clamped_gain,
                )
                .with_ports(PortIndex(0), original_edge.to_port)
                .with_policy(original_edge.policy)
                .with_declared_delay(inserted_delay)
                .with_tag(&format!("断环注入:{}", original_edge.id.0));
                out_edges.insert(virtual_edge_id, virtual_edge);

                inserted_breaks.push(InsertedDelayBreak {
                    break_node_id,
                    original_edge_id: original_edge.id,
                    from_node: original_edge.from_node,
                    to_node: original_edge.to_node,
                    inserted_delay_samples: inserted_delay,
                    original_gain_linear: original_edge.gain_linear,
                    clamped_gain_linear: clamped_gain,
                    was_clamped,
                    policy: original_edge.policy,
                });
            }
        }

        let dag_edges: Vec<&AudioGraphEdge> = out_edges.values().filter(|e| !e.muted).collect();
        let execution_order = kahn_topological_sort(&out_nodes, &dag_edges)?;
        let fingerprint =
            compute_guarded_fingerprint(&out_nodes, &out_edges, &execution_order, &inserted_breaks);

        let result = GuardedAudioGraph {
            nodes: out_nodes,
            edges: out_edges,
            execution_order,
            inserted_breaks,
            clamped_events,
            sccs,
            max_loop_delay_samples,
            block_size_samples: self.config.block_size_samples,
            fingerprint,
        };
        result.verify_dag_invariants()?;
        Ok(result)
    }

    pub fn compute_graph_fingerprint(&self) -> u64 {
        let mut h = FNV_OFFSET_BASIS;
        h = fnv_update_u32(h, self.config.block_size_samples);
        h = fnv_update_u32(h, self.config.sample_rate_hz);
        for node in self.nodes.values() {
            h = fnv_update_u64(h, node.id.0);
            h = fnv_update_bytes(h, node.label.as_bytes());
            h = fnv_update_u32(h, u32::from(node.input_ports));
            h = fnv_update_u32(h, u32::from(node.output_ports));
        }
        for edge in self.edges.values() {
            h = fnv_update_u64(h, edge.id.0);
            h = fnv_update_u64(h, edge.from_node.0);
            h = fnv_update_u64(h, edge.to_node.0);
            h = fnv_update_u64(h, edge.gain_linear.to_bits());
            h = fnv_update_u32(h, edge.declared_delay_samples);
            h = fnv_update_u32(h, u32::from(edge.muted));
        }
        h
    }

    fn partition_scc_edges(&self, scc: &TarjanScc) -> (Vec<EdgeId>, Vec<EdgeId>) {
        let mut eligible = Vec::new();
        let mut forbidden = Vec::new();
        for eid in &scc.edges {
            let edge = match self.edges.get(eid) {
                Some(e) => e,
                None => continue,
            };
            if edge.muted {
                continue;
            }
            match edge.policy {
                FeedbackEdgePolicy::AllowWithOneBlockDelay
                | FeedbackEdgePolicy::AllowWithMinBlockDelay => {
                    eligible.push(*eid);
                }
                FeedbackEdgePolicy::Forbidden => {
                    forbidden.push(*eid);
                }
            }
        }
        (eligible, forbidden)
    }

    fn find_residual_cycle_in_scc(
        &self,
        scc: &TarjanScc,
        forbidden_edge_ids: &[EdgeId],
    ) -> Option<CycleViolation> {
        let mut sub_nodes: BTreeMap<NodeId, AudioGraphNode> = BTreeMap::new();
        for nid in &scc.nodes {
            if let Some(n) = self.nodes.get(nid) {
                sub_nodes.insert(*nid, n.clone());
            }
        }
        let mut sub_edges: Vec<&AudioGraphEdge> = Vec::new();
        for eid in forbidden_edge_ids {
            if let Some(e) = self.edges.get(eid) {
                if !e.muted {
                    if e.from_node == e.to_node {
                        let detail = format!(
                            "分量 {} 存在禁止自环边 {}（节点 {}）",
                            scc.id, e.id.0, e.from_node.0
                        );
                        return Some(CycleViolation {
                            scc_id: scc.id,
                            nodes: vec![e.from_node],
                            blocking_edge_ids: vec![e.id],
                            minimum_required_delay_samples: self.config.block_size_samples,
                            detail,
                        });
                    }
                    sub_edges.push(e);
                }
            }
        }
        match kahn_topological_sort(&sub_nodes, &sub_edges) {
            Ok(_) => None,
            Err(_) => {
                let node_labels: Vec<String> = scc.nodes.iter().map(|n| n.0.to_string()).collect();
                let edge_labels: Vec<String> =
                    forbidden_edge_ids.iter().map(|e| e.0.to_string()).collect();
                let detail = format!(
                    "分量 {} 节点 [{}] 存在未授权零延迟边 [{}]",
                    scc.id,
                    node_labels.join(", "),
                    edge_labels.join(", ")
                );
                Some(CycleViolation {
                    scc_id: scc.id,
                    nodes: scc.nodes.clone(),
                    blocking_edge_ids: forbidden_edge_ids.to_vec(),
                    minimum_required_delay_samples: self.config.block_size_samples,
                    detail,
                })
            }
        }
    }
}

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() {
        return 0.0;
    }
    if db <= MIN_GAIN_DB_FLOOR {
        return 0.0;
    }
    10.0_f64.powf(db / 20.0)
}

pub fn linear_to_db(linear: f64) -> f64 {
    let abs_val = linear.abs();
    if !abs_val.is_finite() || abs_val <= ZERO_GAIN_EPSILON {
        return MIN_GAIN_DB_FLOOR;
    }
    (20.0 * abs_val.log10()).max(MIN_GAIN_DB_FLOOR)
}

pub fn clamp_feedback_gain(gain_linear: f64, max_linear: f64) -> (f64, bool) {
    if !gain_linear.is_finite() || !max_linear.is_finite() || max_linear <= 0.0 {
        return (0.0, true);
    }
    let abs_gain = gain_linear.abs();
    if abs_gain > max_linear {
        (gain_linear.signum() * max_linear, true)
    } else {
        (gain_linear, false)
    }
}

fn kahn_topological_sort(
    nodes: &BTreeMap<NodeId, AudioGraphNode>,
    edges: &[&AudioGraphEdge],
) -> Result<Vec<NodeId>, DelayGuardError> {
    let mut indegree: BTreeMap<NodeId, usize> = BTreeMap::new();
    let mut adjacency: BTreeMap<NodeId, Vec<NodeId>> = BTreeMap::new();
    for id in nodes.keys() {
        indegree.insert(*id, 0);
        adjacency.insert(*id, Vec::new());
    }
    for edge in edges {
        if !nodes.contains_key(&edge.from_node) || !nodes.contains_key(&edge.to_node) {
            continue;
        }
        if let Some(adj) = adjacency.get_mut(&edge.from_node) {
            adj.push(edge.to_node);
        }
        if let Some(deg) = indegree.get_mut(&edge.to_node) {
            *deg += 1;
        }
    }
    for adj in adjacency.values_mut() {
        adj.sort();
    }

    let mut queue: VecDeque<NodeId> = VecDeque::new();
    let mut zero_in: Vec<NodeId> = indegree
        .iter()
        .filter(|(_, deg)| **deg == 0)
        .map(|(id, _)| *id)
        .collect();
    zero_in.sort();
    for id in zero_in {
        queue.push_back(id);
    }

    let mut order = Vec::with_capacity(nodes.len());
    while let Some(u) = queue.pop_front() {
        order.push(u);
        if let Some(neighbors) = adjacency.get(&u) {
            for v in neighbors {
                if let Some(deg) = indegree.get_mut(v) {
                    *deg = deg.saturating_sub(1);
                    if *deg == 0 {
                        queue.push_back(*v);
                    }
                }
            }
        }
    }

    if order.len() != nodes.len() {
        let unresolved_node_ids: Vec<NodeId> = indegree
            .into_iter()
            .filter(|(_, deg)| *deg > 0)
            .map(|(id, _)| id)
            .collect();
        return Err(DelayGuardError::ResidualCycleDetected {
            unresolved_node_ids,
        });
    }
    Ok(order)
}

fn compute_guarded_fingerprint(
    nodes: &BTreeMap<NodeId, AudioGraphNode>,
    edges: &BTreeMap<EdgeId, AudioGraphEdge>,
    execution_order: &[NodeId],
    breaks: &[InsertedDelayBreak],
) -> u64 {
    let mut h = FNV_OFFSET_BASIS;
    for node in nodes.values() {
        h = fnv_update_u64(h, node.id.0);
        h = fnv_update_bytes(h, node.label.as_bytes());
        h = fnv_update_u32(h, node.internal_latency_samples);
    }
    for edge in edges.values() {
        h = fnv_update_u64(h, edge.id.0);
        h = fnv_update_u64(h, edge.from_node.0);
        h = fnv_update_u64(h, edge.to_node.0);
        h = fnv_update_u64(h, edge.gain_linear.to_bits());
        h = fnv_update_u32(h, edge.declared_delay_samples);
    }
    for id in execution_order {
        h = fnv_update_u64(h, id.0);
    }
    for brk in breaks {
        h = fnv_update_u64(h, brk.break_node_id.0);
        h = fnv_update_u64(h, brk.original_edge_id.0);
        h = fnv_update_u32(h, brk.inserted_delay_samples);
        h = fnv_update_u64(h, brk.clamped_gain_linear.to_bits());
    }
    h
}

fn fnv_update_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn fnv_update_u32(hash: u64, value: u32) -> u64 {
    fnv_update_bytes(hash, &value.to_le_bytes())
}

fn fnv_update_u64(hash: u64, value: u64) -> u64 {
    fnv_update_bytes(hash, &value.to_le_bytes())
}

#[cfg(test)]
mod tests;

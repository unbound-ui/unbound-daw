use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NodeKind {
    AudioTrack,
    InstrumentTrack,
    AuxBus,
    SidechainBus,
    MasterBus,
    HardwareOutput,
    SendTap,
    PluginInsert,
}

impl NodeKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AudioTrack => "音频轨道",
            Self::InstrumentTrack => "乐器轨道",
            Self::AuxBus => "辅助总线",
            Self::SidechainBus => "侧链总线",
            Self::MasterBus => "主总线",
            Self::HardwareOutput => "硬件输出",
            Self::SendTap => "发送抽头",
            Self::PluginInsert => "插件插入",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PortDirection {
    Input,
    Output,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PortRole {
    MainAudio,
    SidechainKey,
    AuxSend,
    MonitorOut,
    DirectOut,
}

impl PortRole {
    pub fn is_sidechain(self) -> bool {
        matches!(self, Self::SidechainKey)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MainAudio => "主音频",
            Self::SidechainKey => "侧链键控",
            Self::AuxSend => "辅助发送",
            Self::MonitorOut => "监听输出",
            Self::DirectOut => "直通输出",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelLayout {
    Mono,
    Stereo,
    Lcr,
    Quad,
    Surround51,
    Surround71,
    Atmos714,
}

impl ChannelLayout {
    pub fn channel_count(self) -> u32 {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
            Self::Lcr => 3,
            Self::Quad => 4,
            Self::Surround51 => 6,
            Self::Surround71 => 8,
            Self::Atmos714 => 12,
        }
    }

    pub fn is_compatible_with(self, other: Self, strict: bool) -> bool {
        if strict {
            self == other
        } else {
            self.channel_count() == other.channel_count()
                || (self == Self::Mono && other == Self::Stereo)
                || (self == Self::Stereo && other == Self::Mono)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CompensationMode {
    Full,
    PlaybackOnly,
    RecordLowLatency,
    Bypassed,
}

impl CompensationMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Full => "全量补偿",
            Self::PlaybackOnly => "仅回放补偿",
            Self::RecordLowLatency => "录音低延迟补偿",
            Self::Bypassed => "已旁路",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EdgeKind {
    MainSignal,
    SidechainKey,
    ParallelSend,
    FeedbackBlocked,
    HardwareLoop,
}

impl EdgeKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MainSignal => "主信号",
            Self::SidechainKey => "侧链键控",
            Self::ParallelSend => "并联发送",
            Self::FeedbackBlocked => "已阻断反馈",
            Self::HardwareLoop => "硬件回路",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DelayLineMode {
    ExactSample,
    CrossfadedUpdate,
    ZeroBypass,
    LookaheadAligned,
}

impl DelayLineMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ExactSample => "逐采样精确延迟",
            Self::CrossfadedUpdate => "交叉淡变热更新",
            Self::ZeroBypass => "零延迟旁路",
            Self::LookaheadAligned => "前瞻对齐",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AuditSeverity {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AuditCode {
    UncompensatedSidechain,
    BudgetExceeded,
    AsymmetricBranchDelay,
    ExcessiveDelayLine,
    BypassedLatencyLeak,
    RecordLowLatencyDrop,
    DanglingSidechainKey,
    FingerprintDrift,
    OversizeMemoryFootprint,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PdcDagError {
    InvalidSampleRate(u32),
    InvalidBlockSize(u32),
    InvalidLatencyBudget {
        max_total_frames: u64,
        max_single_frames: u64,
    },
    InvalidGraphLimit(String),
    EmptyIdentifier(String),
    DuplicateNode(String),
    DuplicatePort {
        node_id: String,
        port_id: String,
    },
    DuplicateEdge(String),
    UnknownNode(String),
    UnknownPort {
        node_id: String,
        port_id: String,
    },
    SelfLoop(String),
    CycleDetected(Vec<String>),
    PortDirectionMismatch {
        edge_id: String,
        source_direction: PortDirection,
        target_direction: PortDirection,
    },
    PortRoleMismatch {
        edge_id: String,
        edge_kind: EdgeKind,
        source_role: PortRole,
        target_role: PortRole,
    },
    IncompatibleChannelLayout {
        edge_id: String,
        source: ChannelLayout,
        target: ChannelLayout,
    },
    LatencyOverflow(String),
    NegativeCompensationForbidden {
        edge_id: String,
        target_node: String,
    },
    MissingSidechainTarget(String),
    NodeCountExceeded {
        actual: usize,
        limit: usize,
    },
    EdgeCountExceeded {
        actual: usize,
        limit: usize,
    },
    FingerprintMismatch {
        declared: u64,
        computed: u64,
    },
}

impl PdcDagError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidSampleRate(rate) => {
                format!("采样率无效：{rate} Hz，必须在 8000..=384000 范围内")
            }
            Self::InvalidBlockSize(size) => {
                format!("缓冲块大小无效：{size} 帧，必须大于 0 且为 2 的幂次")
            }
            Self::InvalidLatencyBudget {
                max_total_frames,
                max_single_frames,
            } => format!(
                "延迟预算配置无效：总预算 {max_total_frames} 帧不能小于单条延迟线上限 {max_single_frames} 帧"
            ),
            Self::InvalidGraphLimit(detail) => format!("图规模上限无效：{detail}"),
            Self::EmptyIdentifier(field) => format!("标识符字段不能为空：{field}"),
            Self::DuplicateNode(id) => format!("节点标识符重复：{id}"),
            Self::DuplicatePort { node_id, port_id } => {
                format!("节点 {node_id} 中存在重复端口：{port_id}")
            }
            Self::DuplicateEdge(id) => format!("连线标识符重复：{id}"),
            Self::UnknownNode(id) => format!("未找到指定节点：{id}"),
            Self::UnknownPort { node_id, port_id } => {
                format!("节点 {node_id} 中未找到指定端口：{port_id}")
            }
            Self::SelfLoop(node_id) => format!("检测到节点自环：{node_id} 不能连接到自身"),
            Self::CycleDetected(path) => {
                format!("音频路由图中检测到循环依赖：{}", path.join(" -> "))
            }
            Self::PortDirectionMismatch {
                edge_id,
                source_direction,
                target_direction,
            } => format!(
                "连线 {edge_id} 端口方向不匹配：源端为 {source_direction:?}，目标端为 {target_direction:?}"
            ),
            Self::PortRoleMismatch {
                edge_id,
                edge_kind,
                source_role,
                target_role,
            } => format!(
                "连线 {edge_id}（{}）端口角色不兼容：源端为 {}，目标端为 {}",
                edge_kind.label_zh(),
                source_role.label_zh(),
                target_role.label_zh()
            ),
            Self::IncompatibleChannelLayout {
                edge_id,
                source,
                target,
            } => format!(
                "连线 {edge_id} 声道布局不兼容：源端 {source:?}（{} 声道），目标端 {target:?}（{} 声道）",
                source.channel_count(),
                target.channel_count()
            ),
            Self::LatencyOverflow(node_id) => format!("节点 {node_id} 累计延迟计算发生整数溢出"),
            Self::NegativeCompensationForbidden {
                edge_id,
                target_node,
            } => format!("连线 {edge_id} 指向节点 {target_node} 时出现非法负补偿延迟"),
            Self::MissingSidechainTarget(edge_id) => {
                format!("侧链键控连线 {edge_id} 缺少有效的目标侧链输入")
            }
            Self::NodeCountExceeded { actual, limit } => {
                format!("节点数量超出上限：当前 {actual}，上限 {limit}")
            }
            Self::EdgeCountExceeded { actual, limit } => {
                format!("连线数量超出上限：当前 {actual}，上限 {limit}")
            }
            Self::FingerprintMismatch { declared, computed } => {
                format!("补偿计划指纹校验失败：声明 {declared:#018x}，实际计算 {computed:#018x}")
            }
        }
    }
}

impl fmt::Display for PdcDagError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for PdcDagError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdcPolicy {
    pub sample_rate_hz: u32,
    pub block_size_frames: u32,
    pub max_total_latency_frames: u64,
    pub max_single_delay_line_frames: u64,
    pub max_graph_nodes: usize,
    pub max_graph_edges: usize,
    pub max_delay_memory_samples: u64,
    pub compensation_mode: CompensationMode,
    pub compensate_sidechain_keys: bool,
    pub compensate_parallel_sends: bool,
    pub include_bypassed_latency: bool,
    pub crossfade_frames_on_change: u32,
    pub warn_asymmetry_threshold_frames: u64,
    pub strict_channel_match: bool,
}

impl PdcPolicy {
    pub fn validate(&self) -> Result<(), PdcDagError> {
        if !(8_000..=384_000).contains(&self.sample_rate_hz) {
            return Err(PdcDagError::InvalidSampleRate(self.sample_rate_hz));
        }
        if self.block_size_frames == 0 || !self.block_size_frames.is_power_of_two() {
            return Err(PdcDagError::InvalidBlockSize(self.block_size_frames));
        }
        if self.max_total_latency_frames < self.max_single_delay_line_frames {
            return Err(PdcDagError::InvalidLatencyBudget {
                max_total_frames: self.max_total_latency_frames,
                max_single_frames: self.max_single_delay_line_frames,
            });
        }
        if self.max_graph_nodes == 0 || self.max_graph_edges == 0 {
            return Err(PdcDagError::InvalidGraphLimit(
                "最大节点数与最大连线数均必须大于 0".to_string(),
            ));
        }
        if self.max_delay_memory_samples == 0 {
            return Err(PdcDagError::InvalidGraphLimit(
                "最大延迟缓冲采样总数必须大于 0".to_string(),
            ));
        }
        Ok(())
    }

    pub fn frames_to_ms_milli(&self, frames: u64) -> u64 {
        if self.sample_rate_hz == 0 {
            return 0;
        }
        let numerator = u128::from(frames).saturating_mul(1_000_000);
        let denom = u128::from(self.sample_rate_hz);
        let value = numerator / denom;
        if value > u128::from(u64::MAX) {
            u64::MAX
        } else {
            value as u64
        }
    }
}

pub fn studio_mixing_policy() -> PdcPolicy {
    PdcPolicy {
        sample_rate_hz: 48_000,
        block_size_frames: 256,
        max_total_latency_frames: 48_000,
        max_single_delay_line_frames: 24_000,
        max_graph_nodes: 2_048,
        max_graph_edges: 8_192,
        max_delay_memory_samples: 32_000_000,
        compensation_mode: CompensationMode::Full,
        compensate_sidechain_keys: true,
        compensate_parallel_sends: true,
        include_bypassed_latency: true,
        crossfade_frames_on_change: 64,
        warn_asymmetry_threshold_frames: 2_048,
        strict_channel_match: false,
    }
}

pub fn mastering_precision_policy() -> PdcPolicy {
    PdcPolicy {
        sample_rate_hz: 96_000,
        block_size_frames: 512,
        max_total_latency_frames: 192_000,
        max_single_delay_line_frames: 96_000,
        max_graph_nodes: 1_024,
        max_graph_edges: 4_096,
        max_delay_memory_samples: 64_000_000,
        compensation_mode: CompensationMode::Full,
        compensate_sidechain_keys: true,
        compensate_parallel_sends: true,
        include_bypassed_latency: true,
        crossfade_frames_on_change: 128,
        warn_asymmetry_threshold_frames: 4_096,
        strict_channel_match: true,
    }
}

pub fn live_tracking_policy() -> PdcPolicy {
    PdcPolicy {
        sample_rate_hz: 48_000,
        block_size_frames: 64,
        max_total_latency_frames: 2_048,
        max_single_delay_line_frames: 1_024,
        max_graph_nodes: 512,
        max_graph_edges: 2_048,
        max_delay_memory_samples: 4_000_000,
        compensation_mode: CompensationMode::RecordLowLatency,
        compensate_sidechain_keys: false,
        compensate_parallel_sends: false,
        include_bypassed_latency: false,
        crossfade_frames_on_change: 32,
        warn_asymmetry_threshold_frames: 256,
        strict_channel_match: false,
    }
}

pub fn broadcast_strict_policy() -> PdcPolicy {
    PdcPolicy {
        sample_rate_hz: 48_000,
        block_size_frames: 128,
        max_total_latency_frames: 16_384,
        max_single_delay_line_frames: 8_192,
        max_graph_nodes: 1_024,
        max_graph_edges: 4_096,
        max_delay_memory_samples: 16_000_000,
        compensation_mode: CompensationMode::Full,
        compensate_sidechain_keys: true,
        compensate_parallel_sends: true,
        include_bypassed_latency: true,
        crossfade_frames_on_change: 96,
        warn_asymmetry_threshold_frames: 1_024,
        strict_channel_match: true,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LatencyBreakdown {
    pub plugin_frames: u64,
    pub lookahead_frames: u64,
    pub oversampling_frames: u64,
    pub hardware_frames: u64,
    pub resampling_frames: u64,
}

impl LatencyBreakdown {
    pub fn total_frames(&self) -> Result<u64, ()> {
        self.plugin_frames
            .checked_add(self.lookahead_frames)
            .and_then(|v| v.checked_add(self.oversampling_frames))
            .and_then(|v| v.checked_add(self.hardware_frames))
            .and_then(|v| v.checked_add(self.resampling_frames))
            .ok_or(())
    }

    pub fn from_plugin(plugin_frames: u64) -> Self {
        Self {
            plugin_frames,
            lookahead_frames: 0,
            oversampling_frames: 0,
            hardware_frames: 0,
            resampling_frames: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DagPort {
    pub port_id: String,
    pub direction: PortDirection,
    pub role: PortRole,
    pub layout: ChannelLayout,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DagNode {
    pub node_id: String,
    pub name: String,
    pub kind: NodeKind,
    pub bypassed: bool,
    pub record_armed: bool,
    pub fixed_latency_override: Option<u64>,
    pub latency: LatencyBreakdown,
    pub ports: BTreeMap<String, DagPort>,
}

impl DagNode {
    pub fn new(node_id: impl Into<String>, name: impl Into<String>, kind: NodeKind) -> Self {
        Self {
            node_id: node_id.into(),
            name: name.into(),
            kind,
            bypassed: false,
            record_armed: false,
            fixed_latency_override: None,
            latency: LatencyBreakdown::default(),
            ports: BTreeMap::new(),
        }
    }

    pub fn with_port(mut self, port: DagPort) -> Self {
        self.ports.insert(port.port_id.clone(), port);
        self
    }

    pub fn with_latency(mut self, latency: LatencyBreakdown) -> Self {
        self.latency = latency;
        self
    }

    pub fn effective_self_latency(&self, policy: &PdcPolicy) -> Result<u64, PdcDagError> {
        let base = if let Some(override_frames) = self.fixed_latency_override {
            override_frames
        } else {
            self.latency
                .total_frames()
                .map_err(|()| PdcDagError::LatencyOverflow(self.node_id.clone()))?
        };
        if self.bypassed && !policy.include_bypassed_latency {
            return Ok(0);
        }
        if matches!(policy.compensation_mode, CompensationMode::RecordLowLatency)
            && self.record_armed
        {
            return Ok(self.latency.hardware_frames);
        }
        Ok(base)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DagEdge {
    pub edge_id: String,
    pub source_node: String,
    pub source_port: String,
    pub target_node: String,
    pub target_port: String,
    pub kind: EdgeKind,
    pub pre_fader: bool,
    pub gain_db_milli: i32,
    pub enabled: bool,
}

impl DagEdge {
    pub fn new(
        edge_id: impl Into<String>,
        source_node: impl Into<String>,
        source_port: impl Into<String>,
        target_node: impl Into<String>,
        target_port: impl Into<String>,
        kind: EdgeKind,
    ) -> Self {
        Self {
            edge_id: edge_id.into(),
            source_node: source_node.into(),
            source_port: source_port.into(),
            target_node: target_node.into(),
            target_port: target_port.into(),
            kind,
            pre_fader: false,
            gain_db_milli: 0,
            enabled: true,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PdcDag {
    pub nodes: BTreeMap<String, DagNode>,
    pub edges: BTreeMap<String, DagEdge>,
}

impl PdcDag {
    pub fn new() -> Self {
        Self {
            nodes: BTreeMap::new(),
            edges: BTreeMap::new(),
        }
    }

    pub fn add_node(&mut self, node: DagNode) -> Result<(), PdcDagError> {
        if node.node_id.trim().is_empty() {
            return Err(PdcDagError::EmptyIdentifier("node_id".to_string()));
        }
        if self.nodes.contains_key(&node.node_id) {
            return Err(PdcDagError::DuplicateNode(node.node_id));
        }
        let mut seen_ports = BTreeSet::new();
        for port_id in node.ports.keys() {
            if port_id.trim().is_empty() {
                return Err(PdcDagError::EmptyIdentifier("port_id".to_string()));
            }
            if !seen_ports.insert(port_id.clone()) {
                return Err(PdcDagError::DuplicatePort {
                    node_id: node.node_id.clone(),
                    port_id: port_id.clone(),
                });
            }
        }
        self.nodes.insert(node.node_id.clone(), node);
        Ok(())
    }

    pub fn add_edge(&mut self, edge: DagEdge) -> Result<(), PdcDagError> {
        if edge.edge_id.trim().is_empty() {
            return Err(PdcDagError::EmptyIdentifier("edge_id".to_string()));
        }
        if self.edges.contains_key(&edge.edge_id) {
            return Err(PdcDagError::DuplicateEdge(edge.edge_id));
        }
        if !self.nodes.contains_key(&edge.source_node) {
            return Err(PdcDagError::UnknownNode(edge.source_node));
        }
        if !self.nodes.contains_key(&edge.target_node) {
            return Err(PdcDagError::UnknownNode(edge.target_node));
        }
        if edge.source_node == edge.target_node {
            return Err(PdcDagError::SelfLoop(edge.source_node));
        }
        self.edges.insert(edge.edge_id.clone(), edge);
        Ok(())
    }

    pub fn remove_edge(&mut self, edge_id: &str) -> Result<DagEdge, PdcDagError> {
        self.edges
            .remove(edge_id)
            .ok_or_else(|| PdcDagError::EmptyIdentifier(format!("不存在的连线：{edge_id}")))
    }

    pub fn set_node_bypass(&mut self, node_id: &str, bypassed: bool) -> Result<(), PdcDagError> {
        let node = self
            .nodes
            .get_mut(node_id)
            .ok_or_else(|| PdcDagError::UnknownNode(node_id.to_string()))?;
        node.bypassed = bypassed;
        Ok(())
    }

    pub fn set_node_record_armed(&mut self, node_id: &str, armed: bool) -> Result<(), PdcDagError> {
        let node = self
            .nodes
            .get_mut(node_id)
            .ok_or_else(|| PdcDagError::UnknownNode(node_id.to_string()))?;
        node.record_armed = armed;
        Ok(())
    }

    pub fn update_node_latency(
        &mut self,
        node_id: &str,
        latency: LatencyBreakdown,
    ) -> Result<(), PdcDagError> {
        let node = self
            .nodes
            .get_mut(node_id)
            .ok_or_else(|| PdcDagError::UnknownNode(node_id.to_string()))?;
        latency
            .total_frames()
            .map_err(|()| PdcDagError::LatencyOverflow(node_id.to_string()))?;
        node.latency = latency;
        Ok(())
    }

    pub fn validate(&self, policy: &PdcPolicy) -> Result<(), PdcDagError> {
        policy.validate()?;
        if self.nodes.len() > policy.max_graph_nodes {
            return Err(PdcDagError::NodeCountExceeded {
                actual: self.nodes.len(),
                limit: policy.max_graph_nodes,
            });
        }
        if self.edges.len() > policy.max_graph_edges {
            return Err(PdcDagError::EdgeCountExceeded {
                actual: self.edges.len(),
                limit: policy.max_graph_edges,
            });
        }

        for edge in self.edges.values() {
            if !edge.enabled || matches!(edge.kind, EdgeKind::FeedbackBlocked) {
                continue;
            }
            let source_node = self
                .nodes
                .get(&edge.source_node)
                .ok_or_else(|| PdcDagError::UnknownNode(edge.source_node.clone()))?;
            let target_node = self
                .nodes
                .get(&edge.target_node)
                .ok_or_else(|| PdcDagError::UnknownNode(edge.target_node.clone()))?;
            if edge.source_node == edge.target_node {
                return Err(PdcDagError::SelfLoop(edge.source_node.clone()));
            }
            let source_port = source_node.ports.get(&edge.source_port).ok_or_else(|| {
                PdcDagError::UnknownPort {
                    node_id: edge.source_node.clone(),
                    port_id: edge.source_port.clone(),
                }
            })?;
            let target_port = target_node.ports.get(&edge.target_port).ok_or_else(|| {
                PdcDagError::UnknownPort {
                    node_id: edge.target_node.clone(),
                    port_id: edge.target_port.clone(),
                }
            })?;
            if source_port.direction != PortDirection::Output
                || target_port.direction != PortDirection::Input
            {
                return Err(PdcDagError::PortDirectionMismatch {
                    edge_id: edge.edge_id.clone(),
                    source_direction: source_port.direction,
                    target_direction: target_port.direction,
                });
            }
            if matches!(edge.kind, EdgeKind::SidechainKey) && !target_port.role.is_sidechain() {
                return Err(PdcDagError::PortRoleMismatch {
                    edge_id: edge.edge_id.clone(),
                    edge_kind: edge.kind,
                    source_role: source_port.role,
                    target_role: target_port.role,
                });
            }
            if !source_port
                .layout
                .is_compatible_with(target_port.layout, policy.strict_channel_match)
            {
                return Err(PdcDagError::IncompatibleChannelLayout {
                    edge_id: edge.edge_id.clone(),
                    source: source_port.layout,
                    target: target_port.layout,
                });
            }
        }

        let _ = self.topological_sort()?;
        Ok(())
    }

    pub fn topological_sort(&self) -> Result<Vec<String>, PdcDagError> {
        let mut indegree: BTreeMap<String, usize> = BTreeMap::new();
        let mut adjacency: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();

        for node_id in self.nodes.keys() {
            indegree.insert(node_id.clone(), 0);
            adjacency.insert(node_id.clone(), BTreeSet::new());
        }

        for edge in self.edges.values() {
            if !edge.enabled || matches!(edge.kind, EdgeKind::FeedbackBlocked) {
                continue;
            }
            if !self.nodes.contains_key(&edge.source_node) {
                return Err(PdcDagError::UnknownNode(edge.source_node.clone()));
            }
            if !self.nodes.contains_key(&edge.target_node) {
                return Err(PdcDagError::UnknownNode(edge.target_node.clone()));
            }
            if let Some(neighbors) = adjacency.get_mut(&edge.source_node)
                && neighbors.insert(edge.target_node.clone())
                && let Some(deg) = indegree.get_mut(&edge.target_node)
            {
                *deg += 1;
            }
        }

        let mut ready: BTreeSet<String> = indegree
            .iter()
            .filter_map(|(id, deg)| if *deg == 0 { Some(id.clone()) } else { None })
            .collect();
        let mut order: Vec<String> = Vec::with_capacity(self.nodes.len());

        while let Some(current) = ready.pop_first() {
            order.push(current.clone());
            if let Some(neighbors) = adjacency.get(&current) {
                for next in neighbors {
                    if let Some(deg) = indegree.get_mut(next) {
                        *deg -= 1;
                        if *deg == 0 {
                            ready.insert(next.clone());
                        }
                    }
                }
            }
        }

        if order.len() != self.nodes.len() {
            let cycle = self.find_cycle().or_fallback_vec(&["未知循环".to_string()]);
            return Err(PdcDagError::CycleDetected(cycle));
        }

        Ok(order)
    }

    pub fn find_cycle(&self) -> Option<Vec<String>> {
        let mut adjacency: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for node_id in self.nodes.keys() {
            adjacency.insert(node_id.clone(), BTreeSet::new());
        }
        for edge in self.edges.values() {
            if !edge.enabled || matches!(edge.kind, EdgeKind::FeedbackBlocked) {
                continue;
            }
            if let Some(neighbors) = adjacency.get_mut(&edge.source_node) {
                neighbors.insert(edge.target_node.clone());
            }
        }

        let mut color: BTreeMap<String, u8> = BTreeMap::new();
        let mut stack: Vec<String> = Vec::new();
        for node_id in self.nodes.keys() {
            if color.get(node_id).copied().or_fallback(0) == 0
                && let Some(cycle) = dfs_find_cycle(node_id, &adjacency, &mut color, &mut stack)
            {
                return Some(cycle);
            }
        }
        None
    }
}

trait OptionCompat<T> {
    fn or_fallback(self, default: T) -> T;
}

impl<T> OptionCompat<T> for Option<T> {
    fn or_fallback(self, default: T) -> T {
        match self {
            Some(v) => v,
            None => default,
        }
    }
}

trait OptionVecCompat {
    fn or_fallback_vec(self, default: &[String]) -> Vec<String>;
}

impl OptionVecCompat for Option<Vec<String>> {
    fn or_fallback_vec(self, default: &[String]) -> Vec<String> {
        match self {
            Some(v) => v,
            None => default.to_vec(),
        }
    }
}

fn dfs_find_cycle(
    current: &str,
    adjacency: &BTreeMap<String, BTreeSet<String>>,
    color: &mut BTreeMap<String, u8>,
    stack: &mut Vec<String>,
) -> Option<Vec<String>> {
    color.insert(current.to_string(), 1);
    stack.push(current.to_string());

    if let Some(neighbors) = adjacency.get(current) {
        for next in neighbors {
            let state = color.get(next).copied().or_fallback(0);
            if state == 1 {
                if let Some(pos) = stack.iter().position(|item| item == next) {
                    let mut cycle = stack[pos..].to_vec();
                    cycle.push(next.clone());
                    return Some(cycle);
                }
            } else if state == 0
                && let Some(cycle) = dfs_find_cycle(next, adjacency, color, stack)
            {
                return Some(cycle);
            }
        }
    }

    stack.pop();
    color.insert(current.to_string(), 2);
    None
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DelayLineSpec {
    pub edge_id: String,
    pub source_node: String,
    pub target_node: String,
    pub edge_kind: EdgeKind,
    pub channel_count: u32,
    pub delay_frames: u64,
    pub delay_ms_milli: u64,
    pub mode: DelayLineMode,
    pub crossfade_frames: u32,
    pub reason_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodePdcResult {
    pub node_id: String,
    pub main_input_arrival_frames: u64,
    pub sidechain_input_arrival_frames: Option<u64>,
    pub effective_input_arrival_frames: u64,
    pub self_latency_frames: u64,
    pub output_arrival_frames: u64,
    pub max_added_main_delay_frames: u64,
    pub max_added_sidechain_delay_frames: u64,
    pub sidechain_shifted_main: bool,
    pub record_low_latency_applied: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdcCompensationPlan {
    pub policy_mode: CompensationMode,
    pub sample_rate_hz: u32,
    pub topological_order: Vec<String>,
    pub node_results: BTreeMap<String, NodePdcResult>,
    pub delay_lines: BTreeMap<String, DelayLineSpec>,
    pub critical_path: Vec<String>,
    pub max_output_latency_frames: u64,
    pub max_output_latency_ms_milli: u64,
    pub total_delay_buffer_samples: u64,
    pub compensated_edge_count: usize,
    pub fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdcAuditFinding {
    pub severity: AuditSeverity,
    pub code: AuditCode,
    pub node_or_edge_id: String,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdcAuditReport {
    pub findings: Vec<PdcAuditFinding>,
    pub error_count: usize,
    pub warning_count: usize,
    pub info_count: usize,
    pub sample_accurate_aligned: bool,
    pub fingerprint_hex: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DelayLineDelta {
    pub edge_id: String,
    pub old_delay_frames: u64,
    pub new_delay_frames: u64,
    pub crossfade_required: bool,
    pub crossfade_frames: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdcPlanDiff {
    pub changed_delay_lines: Vec<DelayLineDelta>,
    pub added_edges: Vec<String>,
    pub removed_edges: Vec<String>,
    pub old_max_latency_frames: u64,
    pub new_max_latency_frames: u64,
    pub glitch_free_transition_possible: bool,
}

pub fn solve_pdc_plan(
    dag: &PdcDag,
    policy: &PdcPolicy,
) -> Result<PdcCompensationPlan, PdcDagError> {
    dag.validate(policy)?;
    let order = dag.topological_sort()?;

    let mut incoming_by_node: BTreeMap<String, Vec<&DagEdge>> = BTreeMap::new();
    for node_id in &order {
        incoming_by_node.insert(node_id.clone(), Vec::new());
    }
    for edge in dag.edges.values() {
        if !edge.enabled || matches!(edge.kind, EdgeKind::FeedbackBlocked) {
            continue;
        }
        if let Some(list) = incoming_by_node.get_mut(&edge.target_node) {
            list.push(edge);
        }
    }

    let mut node_results: BTreeMap<String, NodePdcResult> = BTreeMap::new();
    let mut delay_lines: BTreeMap<String, DelayLineSpec> = BTreeMap::new();
    let mut predecessor_for_critical: BTreeMap<String, String> = BTreeMap::new();

    for node_id in &order {
        let node = dag
            .nodes
            .get(node_id)
            .ok_or_else(|| PdcDagError::UnknownNode(node_id.clone()))?;
        let self_latency = node.effective_self_latency(policy)?;
        let incoming = incoming_by_node.get(node_id);

        let mut main_edges: Vec<&DagEdge> = Vec::new();
        let mut sc_edges: Vec<&DagEdge> = Vec::new();

        if let Some(list) = incoming {
            for edge in list {
                if matches!(edge.kind, EdgeKind::SidechainKey) {
                    sc_edges.push(*edge);
                } else {
                    main_edges.push(*edge);
                }
            }
        }

        let mut main_arrival_max: u64 = 0;
        let mut critical_pred: Option<String> = None;
        for edge in &main_edges {
            if let Some(src_res) = node_results.get(&edge.source_node) {
                if src_res.output_arrival_frames > main_arrival_max || critical_pred.is_none() {
                    if src_res.output_arrival_frames >= main_arrival_max {
                        main_arrival_max = src_res.output_arrival_frames;
                        critical_pred = Some(edge.source_node.clone());
                    }
                }
            }
        }

        let mut sc_arrival_max: Option<u64> = None;
        let mut sc_critical_pred: Option<String> = None;
        for edge in &sc_edges {
            if let Some(src_res) = node_results.get(&edge.source_node) {
                let val = src_res.output_arrival_frames;
                match sc_arrival_max {
                    None => {
                        sc_arrival_max = Some(val);
                        sc_critical_pred = Some(edge.source_node.clone());
                    }
                    Some(prev) if val >= prev => {
                        sc_arrival_max = Some(val);
                        sc_critical_pred = Some(edge.source_node.clone());
                    }
                    Some(_) => {}
                }
            }
        }

        let effective_input_arrival = match policy.compensation_mode {
            CompensationMode::Bypassed => main_arrival_max,
            CompensationMode::RecordLowLatency => {
                if node.record_armed {
                    main_arrival_max
                } else if policy.compensate_sidechain_keys {
                    main_arrival_max.max(sc_arrival_max.or_fallback(0))
                } else {
                    main_arrival_max
                }
            }
            CompensationMode::Full | CompensationMode::PlaybackOnly => {
                if policy.compensate_sidechain_keys {
                    main_arrival_max.max(sc_arrival_max.or_fallback(0))
                } else {
                    main_arrival_max
                }
            }
        };

        let sidechain_shifted_main = effective_input_arrival > main_arrival_max;
        if sidechain_shifted_main {
            if let Some(pred) = sc_critical_pred {
                predecessor_for_critical.insert(node_id.clone(), pred);
            }
        } else if let Some(pred) = critical_pred {
            predecessor_for_critical.insert(node_id.clone(), pred);
        }

        let mut max_added_main_delay: u64 = 0;
        let mut max_added_sc_delay: u64 = 0;
        let record_low_latency_applied =
            matches!(policy.compensation_mode, CompensationMode::RecordLowLatency)
                && node.record_armed;

        if let Some(list) = incoming {
            for edge in list {
                let src_res = node_results
                    .get(&edge.source_node)
                    .ok_or_else(|| PdcDagError::UnknownNode(edge.source_node.clone()))?;
                let src_port = dag
                    .nodes
                    .get(&edge.source_node)
                    .and_then(|n| n.ports.get(&edge.source_port))
                    .ok_or_else(|| PdcDagError::UnknownPort {
                        node_id: edge.source_node.clone(),
                        port_id: edge.source_port.clone(),
                    })?;

                let should_compensate = match (policy.compensation_mode, edge.kind) {
                    (CompensationMode::Bypassed, _) => false,
                    (CompensationMode::RecordLowLatency, _) if node.record_armed => false,
                    (_, EdgeKind::SidechainKey) => policy.compensate_sidechain_keys,
                    (_, EdgeKind::ParallelSend) => policy.compensate_parallel_sends,
                    _ => true,
                };

                let delay_frames = if !should_compensate {
                    0
                } else {
                    if effective_input_arrival < src_res.output_arrival_frames {
                        return Err(PdcDagError::NegativeCompensationForbidden {
                            edge_id: edge.edge_id.clone(),
                            target_node: node_id.clone(),
                        });
                    }
                    effective_input_arrival - src_res.output_arrival_frames
                };

                let (mode, reason_zh) = if !should_compensate {
                    (
                        DelayLineMode::ZeroBypass,
                        "根据策略跳过该支路延迟补偿".to_string(),
                    )
                } else if delay_frames == 0 {
                    (
                        DelayLineMode::ZeroBypass,
                        "该支路已处于关键路径，无需额外补偿".to_string(),
                    )
                } else if matches!(edge.kind, EdgeKind::SidechainKey) {
                    (
                        DelayLineMode::LookaheadAligned,
                        "侧链键控输入与目标主音频路径逐采样对齐".to_string(),
                    )
                } else if sidechain_shifted_main {
                    (
                        DelayLineMode::LookaheadAligned,
                        "因侧链键控路径延迟更长，主信号路径前向补偿对齐".to_string(),
                    )
                } else {
                    (
                        DelayLineMode::ExactSample,
                        "主音频/并联支路按最长到达路径执行逐采样补偿".to_string(),
                    )
                };

                if matches!(edge.kind, EdgeKind::SidechainKey) {
                    if delay_frames > max_added_sc_delay {
                        max_added_sc_delay = delay_frames;
                    }
                } else if delay_frames > max_added_main_delay {
                    max_added_main_delay = delay_frames;
                }

                let delay_ms_milli = policy.frames_to_ms_milli(delay_frames);
                let crossfade_frames = if delay_frames > 0 {
                    policy.crossfade_frames_on_change
                } else {
                    0
                };

                delay_lines.insert(
                    edge.edge_id.clone(),
                    DelayLineSpec {
                        edge_id: edge.edge_id.clone(),
                        source_node: edge.source_node.clone(),
                        target_node: edge.target_node.clone(),
                        edge_kind: edge.kind,
                        channel_count: src_port.layout.channel_count(),
                        delay_frames,
                        delay_ms_milli,
                        mode,
                        crossfade_frames,
                        reason_zh,
                    },
                );
            }
        }

        let output_arrival_frames = effective_input_arrival
            .checked_add(self_latency)
            .ok_or_else(|| PdcDagError::LatencyOverflow(node_id.clone()))?;

        node_results.insert(
            node_id.clone(),
            NodePdcResult {
                node_id: node_id.clone(),
                main_input_arrival_frames: main_arrival_max,
                sidechain_input_arrival_frames: sc_arrival_max,
                effective_input_arrival_frames: effective_input_arrival,
                self_latency_frames: self_latency,
                output_arrival_frames,
                max_added_main_delay_frames: max_added_main_delay,
                max_added_sidechain_delay_frames: max_added_sc_delay,
                sidechain_shifted_main,
                record_low_latency_applied,
            },
        );
    }

    let mut max_output_latency_frames: u64 = 0;
    let mut deepest_node: Option<String> = None;
    for node_id in &order {
        if let Some(res) = node_results.get(node_id)
            && res.output_arrival_frames >= max_output_latency_frames
        {
            max_output_latency_frames = res.output_arrival_frames;
            deepest_node = Some(node_id.clone());
        }
    }

    let mut critical_path: Vec<String> = Vec::new();
    let mut cursor = deepest_node;
    let mut visited_guard: BTreeSet<String> = BTreeSet::new();
    while let Some(node_id) = cursor {
        if !visited_guard.insert(node_id.clone()) {
            break;
        }
        critical_path.push(node_id.clone());
        cursor = predecessor_for_critical.get(&node_id).cloned();
    }
    critical_path.reverse();

    let mut total_delay_buffer_samples: u64 = 0;
    let mut compensated_edge_count: usize = 0;
    for dl in delay_lines.values() {
        if dl.delay_frames > 0 {
            compensated_edge_count += 1;
            let mem = dl.delay_frames.saturating_mul(u64::from(dl.channel_count));
            total_delay_buffer_samples = total_delay_buffer_samples.saturating_add(mem);
        }
    }

    let max_output_latency_ms_milli = policy.frames_to_ms_milli(max_output_latency_frames);
    let fingerprint = compute_plan_fingerprint(
        policy,
        &order,
        &node_results,
        &delay_lines,
        max_output_latency_frames,
    );

    Ok(PdcCompensationPlan {
        policy_mode: policy.compensation_mode,
        sample_rate_hz: policy.sample_rate_hz,
        topological_order: order,
        node_results,
        delay_lines,
        critical_path,
        max_output_latency_frames,
        max_output_latency_ms_milli,
        total_delay_buffer_samples,
        compensated_edge_count,
        fingerprint,
    })
}

pub fn compute_plan_fingerprint(
    policy: &PdcPolicy,
    order: &[String],
    node_results: &BTreeMap<String, NodePdcResult>,
    delay_lines: &BTreeMap<String, DelayLineSpec>,
    max_output_latency_frames: u64,
) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    let prime: u64 = 0x100000001b3;

    let mut feed_bytes = |bytes: &[u8]| {
        for byte in bytes {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(prime);
        }
    };

    feed_bytes(&policy.sample_rate_hz.to_le_bytes());
    feed_bytes(&[policy.compensation_mode as u8]);
    feed_bytes(&[u8::from(policy.compensate_sidechain_keys)]);
    feed_bytes(&[u8::from(policy.compensate_parallel_sends)]);
    feed_bytes(&max_output_latency_frames.to_le_bytes());

    for node_id in order {
        feed_bytes(node_id.as_bytes());
        if let Some(res) = node_results.get(node_id) {
            feed_bytes(&res.effective_input_arrival_frames.to_le_bytes());
            feed_bytes(&res.self_latency_frames.to_le_bytes());
            feed_bytes(&res.output_arrival_frames.to_le_bytes());
        }
    }

    for (edge_id, dl) in delay_lines {
        feed_bytes(edge_id.as_bytes());
        feed_bytes(&dl.delay_frames.to_le_bytes());
        feed_bytes(&dl.channel_count.to_le_bytes());
        feed_bytes(&[dl.mode as u8]);
    }

    hash
}

pub fn verify_plan_fingerprint(
    plan: &PdcCompensationPlan,
    policy: &PdcPolicy,
) -> Result<(), PdcDagError> {
    let computed = compute_plan_fingerprint(
        policy,
        &plan.topological_order,
        &plan.node_results,
        &plan.delay_lines,
        plan.max_output_latency_frames,
    );
    if computed != plan.fingerprint {
        return Err(PdcDagError::FingerprintMismatch {
            declared: plan.fingerprint,
            computed,
        });
    }
    Ok(())
}

pub fn diff_pdc_plans(
    old_plan: &PdcCompensationPlan,
    new_plan: &PdcCompensationPlan,
    default_crossfade_frames: u32,
) -> PdcPlanDiff {
    let mut changed_delay_lines: Vec<DelayLineDelta> = Vec::new();
    let mut added_edges: Vec<String> = Vec::new();
    let mut removed_edges: Vec<String> = Vec::new();

    for edge_id in old_plan.delay_lines.keys() {
        if !new_plan.delay_lines.contains_key(edge_id) {
            removed_edges.push(edge_id.clone());
        }
    }

    for (edge_id, new_dl) in &new_plan.delay_lines {
        match old_plan.delay_lines.get(edge_id) {
            None => added_edges.push(edge_id.clone()),
            Some(old_dl) => {
                if old_dl.delay_frames != new_dl.delay_frames {
                    let crossfade_frames = if new_dl.crossfade_frames > 0 {
                        new_dl.crossfade_frames
                    } else {
                        default_crossfade_frames
                    };
                    changed_delay_lines.push(DelayLineDelta {
                        edge_id: edge_id.clone(),
                        old_delay_frames: old_dl.delay_frames,
                        new_delay_frames: new_dl.delay_frames,
                        crossfade_required: crossfade_frames > 0,
                        crossfade_frames,
                    });
                }
            }
        }
    }

    let glitch_free_transition_possible = changed_delay_lines
        .iter()
        .all(|delta| !delta.crossfade_required || delta.crossfade_frames >= 16);

    PdcPlanDiff {
        changed_delay_lines,
        added_edges,
        removed_edges,
        old_max_latency_frames: old_plan.max_output_latency_frames,
        new_max_latency_frames: new_plan.max_output_latency_frames,
        glitch_free_transition_possible,
    }
}

pub fn audit_pdc_plan(
    dag: &PdcDag,
    policy: &PdcPolicy,
    plan: &PdcCompensationPlan,
) -> PdcAuditReport {
    let mut findings: Vec<PdcAuditFinding> = Vec::new();

    if verify_plan_fingerprint(plan, policy).is_err() {
        findings.push(PdcAuditFinding {
            severity: AuditSeverity::Error,
            code: AuditCode::FingerprintDrift,
            node_or_edge_id: "plan".to_string(),
            message_zh: "补偿计划指纹与当前图/策略不一致，存在状态篡改或过期风险".to_string(),
        });
    }

    if plan.max_output_latency_frames > policy.max_total_latency_frames {
        findings.push(PdcAuditFinding {
            severity: AuditSeverity::Error,
            code: AuditCode::BudgetExceeded,
            node_or_edge_id: "master".to_string(),
            message_zh: format!(
                "总输出延迟 {} 帧超过策略预算 {} 帧",
                plan.max_output_latency_frames, policy.max_total_latency_frames
            ),
        });
    }

    if plan.total_delay_buffer_samples > policy.max_delay_memory_samples {
        findings.push(PdcAuditFinding {
            severity: AuditSeverity::Error,
            code: AuditCode::OversizeMemoryFootprint,
            node_or_edge_id: "memory".to_string(),
            message_zh: format!(
                "延迟补偿缓冲总采样数 {} 超过上限 {}",
                plan.total_delay_buffer_samples, policy.max_delay_memory_samples
            ),
        });
    }

    for (edge_id, dl) in &plan.delay_lines {
        if dl.delay_frames > policy.max_single_delay_line_frames {
            findings.push(PdcAuditFinding {
                severity: AuditSeverity::Warning,
                code: AuditCode::ExcessiveDelayLine,
                node_or_edge_id: edge_id.clone(),
                message_zh: format!(
                    "连线 {edge_id} 补偿延迟 {} 帧超过单线阈值 {} 帧",
                    dl.delay_frames, policy.max_single_delay_line_frames
                ),
            });
        } else if dl.delay_frames > policy.warn_asymmetry_threshold_frames {
            findings.push(PdcAuditFinding {
                severity: AuditSeverity::Info,
                code: AuditCode::AsymmetricBranchDelay,
                node_or_edge_id: edge_id.clone(),
                message_zh: format!(
                    "连线 {edge_id} 支路不对称补偿延迟为 {} 帧（高于提醒阈值 {} 帧）",
                    dl.delay_frames, policy.warn_asymmetry_threshold_frames
                ),
            });
        }
    }

    for (node_id, res) in &plan.node_results {
        if let Some(node) = dag.nodes.get(node_id)
            && node.bypassed
            && policy.include_bypassed_latency
            && res.self_latency_frames > 0
        {
            findings.push(PdcAuditFinding {
                severity: AuditSeverity::Info,
                code: AuditCode::BypassedLatencyLeak,
                node_or_edge_id: node_id.clone(),
                message_zh: format!(
                    "已旁路节点 {node_id} 仍保留 {} 帧补偿延迟，避免切换时产生相位跳变",
                    res.self_latency_frames
                ),
            });
        }

        if res.record_low_latency_applied {
            findings.push(PdcAuditFinding {
                severity: AuditSeverity::Warning,
                code: AuditCode::RecordLowLatencyDrop,
                node_or_edge_id: node_id.clone(),
                message_zh: format!(
                    "节点 {node_id} 处于录音低延迟模式，已跳过输入侧链及支路补偿延迟"
                ),
            });
        }

        if let Some(sc_arrival) = res.sidechain_input_arrival_frames
            && !policy.compensate_sidechain_keys
            && sc_arrival != res.main_input_arrival_frames
        {
            findings.push(PdcAuditFinding {
                severity: AuditSeverity::Warning,
                code: AuditCode::UncompensatedSidechain,
                node_or_edge_id: node_id.clone(),
                message_zh: format!(
                    "节点 {node_id} 侧链键控未启用补偿：主路径 {main} 帧，侧链路径 {sc_arrival} 帧",
                    main = res.main_input_arrival_frames
                ),
            });
        }
    }

    let mut error_count = 0;
    let mut warning_count = 0;
    let mut info_count = 0;
    for finding in &findings {
        match finding.severity {
            AuditSeverity::Error => error_count += 1,
            AuditSeverity::Warning => warning_count += 1,
            AuditSeverity::Info => info_count += 1,
        }
    }

    let sample_accurate_aligned = error_count == 0
        && !findings.iter().any(|f| {
            matches!(
                f.code,
                AuditCode::UncompensatedSidechain | AuditCode::RecordLowLatencyDrop
            )
        });

    PdcAuditReport {
        findings,
        error_count,
        warning_count,
        info_count,
        sample_accurate_aligned,
        fingerprint_hex: format!("{:#018x}", plan.fingerprint),
    }
}

#[cfg(test)]
mod tests;

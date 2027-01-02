use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const MIN_SUPPORTED_SAMPLE_RATE: u32 = 8_000;
const MAX_SUPPORTED_SAMPLE_RATE: u32 = 384_000;
const MIN_ALLOWED_QUANTUM: u32 = 16;
const MAX_ALLOWED_QUANTUM: u32 = 8_192;
const MAX_BRIDGE_NODES: usize = 512;
const MAX_BRIDGE_LINKS: usize = 2_048;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GraphBackendKind {
    Jack,
    PipeWire,
    BridgeAdapter,
}

impl GraphBackendKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Jack => "JACK",
            Self::PipeWire => "PipeWire",
            Self::BridgeAdapter => "桥接适配器",
        }
    }

    fn code(self) -> u8 {
        match self {
            Self::Jack => 1,
            Self::PipeWire => 2,
            Self::BridgeAdapter => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PortDirection {
    Input,
    Output,
}

impl PortDirection {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Input => "输入",
            Self::Output => "输出",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PortMediaKind {
    AudioFloat32,
    AudioFloat64,
    MidiRaw,
    ControlEvent,
}

impl PortMediaKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AudioFloat32 => "32位浮点音频",
            Self::AudioFloat64 => "64位浮点音频",
            Self::MidiRaw => "原始MIDI",
            Self::ControlEvent => "控制事件",
        }
    }

    pub fn is_audio(self) -> bool {
        matches!(self, Self::AudioFloat32 | Self::AudioFloat64)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClockDomainKind {
    HardwareAlsa,
    JackFreewheel,
    PipeWireSystem,
    ExternalWordClock,
    SoftwareMonotonic,
}

impl ClockDomainKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::HardwareAlsa => "ALSA硬件时钟",
            Self::JackFreewheel => "JACK自由轮时钟",
            Self::PipeWireSystem => "PipeWire系统时钟",
            Self::ExternalWordClock => "外部字时钟",
            Self::SoftwareMonotonic => "软件单调时钟",
        }
    }

    fn code(self) -> u8 {
        match self {
            Self::HardwareAlsa => 1,
            Self::JackFreewheel => 2,
            Self::PipeWireSystem => 3,
            Self::ExternalWordClock => 4,
            Self::SoftwareMonotonic => 5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LinkBridgeMode {
    DirectZeroCopy,
    QuantumBufferAdapter,
    ClockResampleAdapter,
    FormatConvertAdapter,
    FreewheelPassThrough,
}

impl LinkBridgeMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::DirectZeroCopy => "直连零拷贝",
            Self::QuantumBufferAdapter => "量子缓冲适配",
            Self::ClockResampleAdapter => "时钟重采样适配",
            Self::FormatConvertAdapter => "格式转换适配",
            Self::FreewheelPassThrough => "自由轮透传",
        }
    }

    fn code(self) -> u8 {
        match self {
            Self::DirectZeroCopy => 1,
            Self::QuantumBufferAdapter => 2,
            Self::ClockResampleAdapter => 3,
            Self::FormatConvertAdapter => 4,
            Self::FreewheelPassThrough => 5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BridgeSessionPhase {
    Idle,
    Negotiating,
    Active,
    SwitchingQuantum,
    Freewheel,
    Degraded,
    Suspended,
}

impl BridgeSessionPhase {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Idle => "空闲",
            Self::Negotiating => "协商中",
            Self::Active => "运行中",
            Self::SwitchingQuantum => "量子切换中",
            Self::Freewheel => "自由轮模式",
            Self::Degraded => "降级保护",
            Self::Suspended => "已挂起",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BridgeAuditSeverity {
    Info,
    Warning,
    Critical,
}

impl BridgeAuditSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Info => "提示",
            Self::Warning => "告警",
            Self::Critical => "严重",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BridgeError {
    InvalidSampleRate {
        rate_hz: u32,
    },
    InvalidQuantumValue {
        frames: u32,
        reason: &'static str,
    },
    InvalidQuantumBounds {
        min_frames: u32,
        max_frames: u32,
        preferred_frames: u32,
    },
    EmptyName {
        entity: &'static str,
        id: u64,
    },
    InvalidId {
        entity: &'static str,
    },
    DuplicateNode {
        node_id: u64,
    },
    DuplicatePort {
        port_id: u64,
    },
    DuplicateLink {
        link_id: u64,
    },
    MissingNode {
        node_id: u64,
    },
    MissingPort {
        port_id: u64,
    },
    MissingLink {
        link_id: u64,
    },
    PortDirectionMismatch {
        link_id: u64,
        source_port_id: u64,
        dest_port_id: u64,
    },
    IncompatibleMediaKind {
        link_id: u64,
        source_kind: PortMediaKind,
        dest_kind: PortMediaKind,
    },
    SelfLoopForbidden {
        node_id: u64,
    },
    GraphCycleDetected {
        cycle_nodes: Vec<u64>,
    },
    QuantumIntersectionEmpty {
        policy_min: u32,
        policy_max: u32,
        node_id: u64,
        node_min: u32,
        node_max: u32,
    },
    InvalidLatencyRange {
        port_id: u64,
        min_frames: u32,
        max_frames: u32,
    },
    InvalidPolicyParameter {
        field: &'static str,
    },
    CapacityExceeded {
        entity: &'static str,
        limit: usize,
    },
    EmptyGraph,
    InvalidStateTransition {
        phase: BridgeSessionPhase,
        event: &'static str,
    },
    ClockDriftExceeded {
        observed_ppm: i32,
        max_ppm: u32,
    },
    DynamicSwitchForbidden {
        node_id: u64,
    },
    FingerprintMismatch {
        expected: u64,
        actual: u64,
    },
}

impl BridgeError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidSampleRate { rate_hz } => {
                format!(
                    "采样率 {rate_hz} Hz 超出支持范围（{MIN_SUPPORTED_SAMPLE_RATE}..={MAX_SUPPORTED_SAMPLE_RATE} Hz）"
                )
            }
            Self::InvalidQuantumValue { frames, reason } => {
                format!("量子缓冲帧数 {frames} 非法：{reason}")
            }
            Self::InvalidQuantumBounds {
                min_frames,
                max_frames,
                preferred_frames,
            } => {
                format!(
                    "量子缓冲范围非法：最小值={min_frames}，最大值={max_frames}，首选值={preferred_frames}"
                )
            }
            Self::EmptyName { entity, id } => {
                format!("{entity}（编号 {id}）名称不能为空")
            }
            Self::InvalidId { entity } => {
                format!("{entity}编号必须大于 0")
            }
            Self::DuplicateNode { node_id } => {
                format!("路由图节点编号 {node_id} 重复注册")
            }
            Self::DuplicatePort { port_id } => {
                format!("路由图端口编号 {port_id} 重复注册")
            }
            Self::DuplicateLink { link_id } => {
                format!("路由图连线编号 {link_id} 重复注册")
            }
            Self::MissingNode { node_id } => {
                format!("未找到路由图节点编号 {node_id}")
            }
            Self::MissingPort { port_id } => {
                format!("未找到路由图端口编号 {port_id}")
            }
            Self::MissingLink { link_id } => {
                format!("未找到路由图连线编号 {link_id}")
            }
            Self::PortDirectionMismatch {
                link_id,
                source_port_id,
                dest_port_id,
            } => {
                format!(
                    "连线 {link_id} 端口方向不匹配：源端口 {source_port_id} 必须为输出，目标端口 {dest_port_id} 必须为输入"
                )
            }
            Self::IncompatibleMediaKind {
                link_id,
                source_kind,
                dest_kind,
            } => {
                format!(
                    "连线 {link_id} 媒体格式不兼容：源端为{}，目标端为{}",
                    source_kind.label_zh(),
                    dest_kind.label_zh()
                )
            }
            Self::SelfLoopForbidden { node_id } => {
                format!("节点 {node_id} 禁止建立自环连线")
            }
            Self::GraphCycleDetected { cycle_nodes } => {
                let mut parts = Vec::with_capacity(cycle_nodes.len());
                for id in cycle_nodes {
                    parts.push(id.to_string());
                }
                format!("路由图检测到循环依赖，涉及节点：[{}]", parts.join(", "))
            }
            Self::QuantumIntersectionEmpty {
                policy_min,
                policy_max,
                node_id,
                node_min,
                node_max,
            } => {
                format!(
                    "节点 {node_id} 量子范围（{node_min}..={node_max}）与策略范围（{policy_min}..={policy_max}）无交集"
                )
            }
            Self::InvalidLatencyRange {
                port_id,
                min_frames,
                max_frames,
            } => {
                format!("端口 {port_id} 延迟范围非法：最小值 {min_frames} 大于最大值 {max_frames}")
            }
            Self::InvalidPolicyParameter { field } => {
                format!("桥接策略参数非法：{field}")
            }
            Self::CapacityExceeded { entity, limit } => {
                format!("{entity}数量超过上限 {limit}")
            }
            Self::EmptyGraph => "路由图不包含任何节点，无法执行量子协商与桥接规划".to_string(),
            Self::InvalidStateTransition { phase, event } => {
                format!("当前状态「{}」不允许执行事件「{event}」", phase.label_zh())
            }
            Self::ClockDriftExceeded {
                observed_ppm,
                max_ppm,
            } => {
                format!("时钟漂移 {observed_ppm} ppm 超过允许上限 {max_ppm} ppm")
            }
            Self::DynamicSwitchForbidden { node_id } => {
                format!("节点 {node_id} 不支持动态量子切换")
            }
            Self::FingerprintMismatch { expected, actual } => {
                format!("桥接计划指纹校验失败：期望 {expected:#018x}，实际 {actual:#018x}")
            }
        }
    }
}

impl fmt::Display for BridgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for BridgeError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuantumPolicy {
    pub sample_rate_hz: u32,
    pub min_quantum_frames: u32,
    pub max_quantum_frames: u32,
    pub preferred_quantum_frames: u32,
    pub force_power_of_two: bool,
    pub allow_dynamic_resize: bool,
    pub max_bridge_latency_frames: u32,
    pub max_clock_drift_ppm: u32,
    pub period_multiplier: u32,
    pub max_resampler_ratio_ppm: u32,
}

impl QuantumPolicy {
    pub fn validate(&self) -> Result<(), BridgeError> {
        if self.sample_rate_hz < MIN_SUPPORTED_SAMPLE_RATE
            || self.sample_rate_hz > MAX_SUPPORTED_SAMPLE_RATE
        {
            return Err(BridgeError::InvalidSampleRate {
                rate_hz: self.sample_rate_hz,
            });
        }
        validate_quantum_bounds(
            self.min_quantum_frames,
            self.max_quantum_frames,
            self.preferred_quantum_frames,
            self.force_power_of_two,
        )?;
        if self.max_bridge_latency_frames < self.min_quantum_frames {
            return Err(BridgeError::InvalidPolicyParameter {
                field: "最大桥接延迟帧数不得小于最小量子帧数",
            });
        }
        if self.max_clock_drift_ppm == 0 || self.max_clock_drift_ppm > 5_000 {
            return Err(BridgeError::InvalidPolicyParameter {
                field: "最大允许时钟漂移必须在 1..=5000 ppm 范围内",
            });
        }
        if self.period_multiplier == 0 || self.period_multiplier > 16 {
            return Err(BridgeError::InvalidPolicyParameter {
                field: "周期缓冲倍率必须在 1..=16 范围内",
            });
        }
        if self.max_resampler_ratio_ppm == 0 || self.max_resampler_ratio_ppm > 50_000 {
            return Err(BridgeError::InvalidPolicyParameter {
                field: "最大重采样偏差必须在 1..=50000 ppm 范围内",
            });
        }
        Ok(())
    }
}

pub fn default_jack_bridge_policy() -> QuantumPolicy {
    QuantumPolicy {
        sample_rate_hz: 48_000,
        min_quantum_frames: 64,
        max_quantum_frames: 1_024,
        preferred_quantum_frames: 256,
        force_power_of_two: true,
        allow_dynamic_resize: false,
        max_bridge_latency_frames: 1_024,
        max_clock_drift_ppm: 100,
        period_multiplier: 2,
        max_resampler_ratio_ppm: 2_000,
    }
}

pub fn default_pipewire_bridge_policy() -> QuantumPolicy {
    QuantumPolicy {
        sample_rate_hz: 48_000,
        min_quantum_frames: 64,
        max_quantum_frames: 2_048,
        preferred_quantum_frames: 256,
        force_power_of_two: true,
        allow_dynamic_resize: true,
        max_bridge_latency_frames: 2_048,
        max_clock_drift_ppm: 250,
        period_multiplier: 2,
        max_resampler_ratio_ppm: 5_000,
    }
}

pub fn ultra_low_latency_bridge_policy() -> QuantumPolicy {
    QuantumPolicy {
        sample_rate_hz: 96_000,
        min_quantum_frames: 32,
        max_quantum_frames: 256,
        preferred_quantum_frames: 64,
        force_power_of_two: true,
        allow_dynamic_resize: true,
        max_bridge_latency_frames: 384,
        max_clock_drift_ppm: 50,
        period_multiplier: 2,
        max_resampler_ratio_ppm: 1_000,
    }
}

pub fn safe_compatibility_bridge_policy() -> QuantumPolicy {
    QuantumPolicy {
        sample_rate_hz: 44_100,
        min_quantum_frames: 128,
        max_quantum_frames: 4_096,
        preferred_quantum_frames: 512,
        force_power_of_two: false,
        allow_dynamic_resize: true,
        max_bridge_latency_frames: 8_192,
        max_clock_drift_ppm: 1_000,
        period_multiplier: 3,
        max_resampler_ratio_ppm: 10_000,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphNodeSpec {
    pub node_id: u64,
    pub name: String,
    pub backend: GraphBackendKind,
    pub clock_domain: ClockDomainKind,
    pub requested_quantum_frames: u32,
    pub min_quantum_frames: u32,
    pub max_quantum_frames: u32,
    pub latency_offset_frames: u32,
    pub priority_class: u16,
    pub is_driver: bool,
    pub is_freewheel_compatible: bool,
    pub supports_dynamic_quantum: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphPortSpec {
    pub port_id: u64,
    pub node_id: u64,
    pub name: String,
    pub direction: PortDirection,
    pub media_kind: PortMediaKind,
    pub channel_index: u16,
    pub is_physical: bool,
    pub is_terminal: bool,
    pub latency_range_min_frames: u32,
    pub latency_range_max_frames: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphLinkSpec {
    pub link_id: u64,
    pub source_port_id: u64,
    pub dest_port_id: u64,
    pub is_active: bool,
    pub is_passive: bool,
    pub bridge_mode: LinkBridgeMode,
    pub latency_penalty_frames: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RoutingGraph {
    nodes: BTreeMap<u64, GraphNodeSpec>,
    ports: BTreeMap<u64, GraphPortSpec>,
    links: BTreeMap<u64, GraphLinkSpec>,
    node_ports: BTreeMap<u64, BTreeSet<u64>>,
}

impl RoutingGraph {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    pub fn port_count(&self) -> usize {
        self.ports.len()
    }

    pub fn link_count(&self) -> usize {
        self.links.len()
    }

    pub fn nodes(&self) -> &BTreeMap<u64, GraphNodeSpec> {
        &self.nodes
    }

    pub fn ports(&self) -> &BTreeMap<u64, GraphPortSpec> {
        &self.ports
    }

    pub fn links(&self) -> &BTreeMap<u64, GraphLinkSpec> {
        &self.links
    }

    pub fn add_node(&mut self, node: GraphNodeSpec) -> Result<(), BridgeError> {
        if node.node_id == 0 {
            return Err(BridgeError::InvalidId { entity: "节点" });
        }
        if node.name.trim().is_empty() {
            return Err(BridgeError::EmptyName {
                entity: "节点",
                id: node.node_id,
            });
        }
        if self.nodes.contains_key(&node.node_id) {
            return Err(BridgeError::DuplicateNode {
                node_id: node.node_id,
            });
        }
        if self.nodes.len() >= MAX_BRIDGE_NODES {
            return Err(BridgeError::CapacityExceeded {
                entity: "节点",
                limit: MAX_BRIDGE_NODES,
            });
        }
        validate_quantum_bounds(
            node.min_quantum_frames,
            node.max_quantum_frames,
            node.requested_quantum_frames,
            false,
        )?;
        self.node_ports.entry(node.node_id).or_default();
        self.nodes.insert(node.node_id, node);
        Ok(())
    }

    pub fn add_port(&mut self, port: GraphPortSpec) -> Result<(), BridgeError> {
        if port.port_id == 0 {
            return Err(BridgeError::InvalidId { entity: "端口" });
        }
        if port.name.trim().is_empty() {
            return Err(BridgeError::EmptyName {
                entity: "端口",
                id: port.port_id,
            });
        }
        if self.ports.contains_key(&port.port_id) {
            return Err(BridgeError::DuplicatePort {
                port_id: port.port_id,
            });
        }
        if !self.nodes.contains_key(&port.node_id) {
            return Err(BridgeError::MissingNode {
                node_id: port.node_id,
            });
        }
        if port.latency_range_min_frames > port.latency_range_max_frames {
            return Err(BridgeError::InvalidLatencyRange {
                port_id: port.port_id,
                min_frames: port.latency_range_min_frames,
                max_frames: port.latency_range_max_frames,
            });
        }
        self.node_ports
            .entry(port.node_id)
            .or_default()
            .insert(port.port_id);
        self.ports.insert(port.port_id, port);
        Ok(())
    }

    pub fn add_link(&mut self, link: GraphLinkSpec) -> Result<(), BridgeError> {
        if link.link_id == 0 {
            return Err(BridgeError::InvalidId { entity: "连线" });
        }
        if self.links.contains_key(&link.link_id) {
            return Err(BridgeError::DuplicateLink {
                link_id: link.link_id,
            });
        }
        if self.links.len() >= MAX_BRIDGE_LINKS {
            return Err(BridgeError::CapacityExceeded {
                entity: "连线",
                limit: MAX_BRIDGE_LINKS,
            });
        }
        let src = match self.ports.get(&link.source_port_id) {
            Some(p) => p,
            None => {
                return Err(BridgeError::MissingPort {
                    port_id: link.source_port_id,
                });
            }
        };
        let dst = match self.ports.get(&link.dest_port_id) {
            Some(p) => p,
            None => {
                return Err(BridgeError::MissingPort {
                    port_id: link.dest_port_id,
                });
            }
        };
        if src.direction != PortDirection::Output || dst.direction != PortDirection::Input {
            return Err(BridgeError::PortDirectionMismatch {
                link_id: link.link_id,
                source_port_id: link.source_port_id,
                dest_port_id: link.dest_port_id,
            });
        }
        if src.node_id == dst.node_id {
            return Err(BridgeError::SelfLoopForbidden {
                node_id: src.node_id,
            });
        }
        if !media_kinds_compatible(src.media_kind, dst.media_kind) {
            return Err(BridgeError::IncompatibleMediaKind {
                link_id: link.link_id,
                source_kind: src.media_kind,
                dest_kind: dst.media_kind,
            });
        }
        self.links.insert(link.link_id, link);
        Ok(())
    }

    pub fn remove_link(&mut self, link_id: u64) -> Result<GraphLinkSpec, BridgeError> {
        match self.links.remove(&link_id) {
            Some(link) => Ok(link),
            None => Err(BridgeError::MissingLink { link_id }),
        }
    }

    pub fn set_link_active(&mut self, link_id: u64, active: bool) -> Result<(), BridgeError> {
        match self.links.get_mut(&link_id) {
            Some(link) => {
                link.is_active = active;
                Ok(())
            }
            None => Err(BridgeError::MissingLink { link_id }),
        }
    }

    pub fn topological_order(&self) -> Result<Vec<u64>, BridgeError> {
        if self.nodes.is_empty() {
            return Err(BridgeError::EmptyGraph);
        }
        let mut indegree: BTreeMap<u64, usize> = BTreeMap::new();
        let mut adjacency: BTreeMap<u64, BTreeSet<u64>> = BTreeMap::new();
        for &node_id in self.nodes.keys() {
            indegree.insert(node_id, 0);
            adjacency.insert(node_id, BTreeSet::new());
        }
        for link in self.links.values() {
            if !link.is_active {
                continue;
            }
            let src_node = match self.ports.get(&link.source_port_id) {
                Some(p) => p.node_id,
                None => {
                    return Err(BridgeError::MissingPort {
                        port_id: link.source_port_id,
                    });
                }
            };
            let dst_node = match self.ports.get(&link.dest_port_id) {
                Some(p) => p.node_id,
                None => {
                    return Err(BridgeError::MissingPort {
                        port_id: link.dest_port_id,
                    });
                }
            };
            if let Some(targets) = adjacency.get_mut(&src_node)
                && targets.insert(dst_node)
                && let Some(count) = indegree.get_mut(&dst_node)
            {
                *count += 1;
            }
        }
        let mut ready: BTreeSet<u64> = BTreeSet::new();
        for (&node_id, &deg) in &indegree {
            if deg == 0 {
                ready.insert(node_id);
            }
        }
        let mut ordered = Vec::with_capacity(self.nodes.len());
        while let Some(node_id) = ready.pop_first() {
            ordered.push(node_id);
            if let Some(targets) = adjacency.get(&node_id) {
                for &target in targets {
                    if let Some(deg) = indegree.get_mut(&target) {
                        *deg -= 1;
                        if *deg == 0 {
                            ready.insert(target);
                        }
                    }
                }
            }
        }
        if ordered.len() != self.nodes.len() {
            let mut cycle_nodes = Vec::new();
            for (&node_id, &deg) in &indegree {
                if deg > 0 {
                    cycle_nodes.push(node_id);
                }
            }
            return Err(BridgeError::GraphCycleDetected { cycle_nodes });
        }
        Ok(ordered)
    }

    pub fn validate(&self) -> Result<(), BridgeError> {
        let _ = self.topological_order()?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuantumNegotiationOutcome {
    pub effective_quantum_frames: u32,
    pub effective_sample_rate_hz: u32,
    pub period_duration_us: u64,
    pub limiting_node_ids: Vec<u64>,
    pub adapted_node_ids: Vec<u64>,
    pub clamped_from_preferred: bool,
    pub requires_dynamic_switch: bool,
}

pub fn negotiate_graph_quantum(
    graph: &RoutingGraph,
    policy: &QuantumPolicy,
) -> Result<QuantumNegotiationOutcome, BridgeError> {
    policy.validate()?;
    if graph.nodes.is_empty() {
        return Err(BridgeError::EmptyGraph);
    }

    let mut range_min = policy.min_quantum_frames;
    let mut range_max = policy.max_quantum_frames;
    let mut limiting_node_ids = Vec::new();
    let mut driver_requested: Option<u32> = None;

    for node in graph.nodes.values() {
        let next_min = range_min.max(node.min_quantum_frames);
        let next_max = range_max.min(node.max_quantum_frames);
        if next_min > next_max {
            return Err(BridgeError::QuantumIntersectionEmpty {
                policy_min: range_min,
                policy_max: range_max,
                node_id: node.node_id,
                node_min: node.min_quantum_frames,
                node_max: node.max_quantum_frames,
            });
        }
        if node.min_quantum_frames > range_min || node.max_quantum_frames < range_max {
            limiting_node_ids.push(node.node_id);
        }
        range_min = next_min;
        range_max = next_max;
        if node.is_driver {
            driver_requested = Some(match driver_requested {
                Some(prev) => prev.min(node.requested_quantum_frames),
                None => node.requested_quantum_frames,
            });
        }
    }

    let raw_target = match driver_requested {
        Some(q) => q.min(policy.preferred_quantum_frames),
        None => policy.preferred_quantum_frames,
    };
    let clamped_target = raw_target.clamp(range_min, range_max);
    let effective_quantum = if policy.force_power_of_two {
        align_quantum_power_of_two_in_range(clamped_target, range_min, range_max)?
    } else {
        clamped_target
    };
    let clamped_from_preferred = effective_quantum != policy.preferred_quantum_frames;

    let mut adapted_node_ids = Vec::new();
    let mut requires_dynamic_switch = false;
    for node in graph.nodes.values() {
        if node.requested_quantum_frames != effective_quantum {
            adapted_node_ids.push(node.node_id);
            if policy.allow_dynamic_resize && node.supports_dynamic_quantum {
                requires_dynamic_switch = true;
            }
        }
    }

    let period_duration_us = frames_to_micros(effective_quantum, policy.sample_rate_hz);

    Ok(QuantumNegotiationOutcome {
        effective_quantum_frames: effective_quantum,
        effective_sample_rate_hz: policy.sample_rate_hz,
        period_duration_us,
        limiting_node_ids,
        adapted_node_ids,
        clamped_from_preferred,
        requires_dynamic_switch,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BridgeHopPlan {
    pub link_id: u64,
    pub source_node_id: u64,
    pub dest_node_id: u64,
    pub source_backend: GraphBackendKind,
    pub dest_backend: GraphBackendKind,
    pub resolved_mode: LinkBridgeMode,
    pub extra_buffer_frames: u32,
    pub needs_fifo: bool,
    pub fifo_capacity_frames: u32,
    pub needs_resampler: bool,
    pub estimated_latency_us: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortLatencySummary {
    pub port_id: u64,
    pub node_id: u64,
    pub min_frames: u32,
    pub max_frames: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphBridgePlan {
    pub negotiation: QuantumNegotiationOutcome,
    pub topological_nodes: Vec<u64>,
    pub bridge_hops: Vec<BridgeHopPlan>,
    pub total_critical_path_frames: u32,
    pub total_critical_path_us: u64,
    pub clock_domains_present: BTreeSet<ClockDomainKind>,
    pub jack_to_pipewire_links: usize,
    pub pipewire_to_jack_links: usize,
    pub warnings_zh: Vec<String>,
    pub fingerprint: u64,
}

pub fn build_bridge_plan(
    graph: &RoutingGraph,
    policy: &QuantumPolicy,
) -> Result<GraphBridgePlan, BridgeError> {
    let negotiation = negotiate_graph_quantum(graph, policy)?;
    let topological_nodes = graph.topological_order()?;

    let mut clock_domains_present = BTreeSet::new();
    for node in graph.nodes.values() {
        clock_domains_present.insert(node.clock_domain);
    }

    let mut bridge_hops = Vec::new();
    let mut jack_to_pipewire_links = 0usize;
    let mut pipewire_to_jack_links = 0usize;
    let mut warnings_zh = Vec::new();

    if clock_domains_present.len() > 1 {
        warnings_zh.push(format!(
            "路由图跨越 {} 个时钟域，已为跨时钟连线启用重采样缓冲策略",
            clock_domains_present.len()
        ));
    }

    let mut hop_overhead_by_link: BTreeMap<u64, u32> = BTreeMap::new();

    for link in graph.links.values() {
        if !link.is_active {
            continue;
        }
        let src_port = match graph.ports.get(&link.source_port_id) {
            Some(p) => p,
            None => {
                return Err(BridgeError::MissingPort {
                    port_id: link.source_port_id,
                });
            }
        };
        let dst_port = match graph.ports.get(&link.dest_port_id) {
            Some(p) => p,
            None => {
                return Err(BridgeError::MissingPort {
                    port_id: link.dest_port_id,
                });
            }
        };
        let src_node = match graph.nodes.get(&src_port.node_id) {
            Some(n) => n,
            None => {
                return Err(BridgeError::MissingNode {
                    node_id: src_port.node_id,
                });
            }
        };
        let dst_node = match graph.nodes.get(&dst_port.node_id) {
            Some(n) => n,
            None => {
                return Err(BridgeError::MissingNode {
                    node_id: dst_port.node_id,
                });
            }
        };

        if src_node.backend == GraphBackendKind::Jack
            && dst_node.backend == GraphBackendKind::PipeWire
        {
            jack_to_pipewire_links += 1;
        } else if src_node.backend == GraphBackendKind::PipeWire
            && dst_node.backend == GraphBackendKind::Jack
        {
            pipewire_to_jack_links += 1;
        }

        let cross_backend = src_node.backend != dst_node.backend;
        let cross_clock = src_node.clock_domain != dst_node.clock_domain;
        let cross_format = src_port.media_kind != dst_port.media_kind;
        let quantum_mismatch =
            src_node.requested_quantum_frames != dst_node.requested_quantum_frames;

        let resolved_mode = if link.bridge_mode == LinkBridgeMode::FreewheelPassThrough {
            LinkBridgeMode::FreewheelPassThrough
        } else if cross_clock {
            LinkBridgeMode::ClockResampleAdapter
        } else if cross_backend || quantum_mismatch {
            LinkBridgeMode::QuantumBufferAdapter
        } else if cross_format {
            LinkBridgeMode::FormatConvertAdapter
        } else {
            LinkBridgeMode::DirectZeroCopy
        };

        let needs_fifo = matches!(
            resolved_mode,
            LinkBridgeMode::QuantumBufferAdapter | LinkBridgeMode::ClockResampleAdapter
        );
        let needs_resampler = resolved_mode == LinkBridgeMode::ClockResampleAdapter;

        let extra_buffer_frames = match resolved_mode {
            LinkBridgeMode::DirectZeroCopy | LinkBridgeMode::FreewheelPassThrough => {
                link.latency_penalty_frames
            }
            LinkBridgeMode::FormatConvertAdapter => link.latency_penalty_frames,
            LinkBridgeMode::QuantumBufferAdapter => {
                negotiation.effective_quantum_frames + link.latency_penalty_frames
            }
            LinkBridgeMode::ClockResampleAdapter => negotiation
                .effective_quantum_frames
                .saturating_mul(2)
                .saturating_add(link.latency_penalty_frames),
        };

        let fifo_capacity_frames = if needs_fifo {
            let base = negotiation
                .effective_quantum_frames
                .saturating_mul(policy.period_multiplier.max(2));
            next_power_of_two_or_same(base.max(extra_buffer_frames))
        } else {
            0
        };

        let estimated_latency_us = frames_to_micros(extra_buffer_frames, policy.sample_rate_hz);
        hop_overhead_by_link.insert(link.link_id, extra_buffer_frames);

        bridge_hops.push(BridgeHopPlan {
            link_id: link.link_id,
            source_node_id: src_node.node_id,
            dest_node_id: dst_node.node_id,
            source_backend: src_node.backend,
            dest_backend: dst_node.backend,
            resolved_mode,
            extra_buffer_frames,
            needs_fifo,
            fifo_capacity_frames,
            needs_resampler,
            estimated_latency_us,
        });
    }

    let mut node_arrival_frames: BTreeMap<u64, u32> = BTreeMap::new();
    for &node_id in &topological_nodes {
        let offset = match graph.nodes.get(&node_id) {
            Some(n) => n.latency_offset_frames,
            None => 0,
        };
        node_arrival_frames.insert(node_id, offset);
    }

    for &node_id in &topological_nodes {
        let src_latency = match node_arrival_frames.get(&node_id) {
            Some(&v) => v,
            None => 0,
        };
        for link in graph.links.values() {
            if !link.is_active {
                continue;
            }
            let src_port = match graph.ports.get(&link.source_port_id) {
                Some(p) => p,
                None => continue,
            };
            if src_port.node_id != node_id {
                continue;
            }
            let dst_port = match graph.ports.get(&link.dest_port_id) {
                Some(p) => p,
                None => continue,
            };
            let dst_node = dst_port.node_id;
            let hop_extra = match hop_overhead_by_link.get(&link.link_id) {
                Some(&v) => v,
                None => 0,
            };
            let dst_offset = match graph.nodes.get(&dst_node) {
                Some(n) => n.latency_offset_frames,
                None => 0,
            };
            let candidate = src_latency
                .saturating_add(hop_extra)
                .saturating_add(dst_offset);
            let current = match node_arrival_frames.get(&dst_node) {
                Some(&v) => v,
                None => 0,
            };
            if candidate > current {
                node_arrival_frames.insert(dst_node, candidate);
            }
        }
    }

    let mut total_critical_path_frames = 0u32;
    for &lat in node_arrival_frames.values() {
        if lat > total_critical_path_frames {
            total_critical_path_frames = lat;
        }
    }

    if total_critical_path_frames > policy.max_bridge_latency_frames {
        warnings_zh.push(format!(
            "关键路径总延迟 {total_critical_path_frames} 帧超过策略上限 {} 帧",
            policy.max_bridge_latency_frames
        ));
    }

    let total_critical_path_us =
        frames_to_micros(total_critical_path_frames, policy.sample_rate_hz);

    let mut plan = GraphBridgePlan {
        negotiation,
        topological_nodes,
        bridge_hops,
        total_critical_path_frames,
        total_critical_path_us,
        clock_domains_present,
        jack_to_pipewire_links,
        pipewire_to_jack_links,
        warnings_zh,
        fingerprint: 0,
    };
    plan.fingerprint = compute_bridge_plan_fingerprint(&plan);
    Ok(plan)
}

pub fn propagate_port_latencies(
    graph: &RoutingGraph,
    plan: &GraphBridgePlan,
) -> Result<BTreeMap<u64, PortLatencySummary>, BridgeError> {
    let mut hop_extra_map: BTreeMap<u64, u32> = BTreeMap::new();
    for hop in &plan.bridge_hops {
        hop_extra_map.insert(hop.link_id, hop.extra_buffer_frames);
    }

    let mut node_min: BTreeMap<u64, u32> = BTreeMap::new();
    let mut node_max: BTreeMap<u64, u32> = BTreeMap::new();
    for &node_id in &plan.topological_nodes {
        let base = match graph.nodes.get(&node_id) {
            Some(n) => n.latency_offset_frames,
            None => 0,
        };
        node_min.insert(node_id, base);
        node_max.insert(node_id, base);
    }

    for &node_id in &plan.topological_nodes {
        let cur_min = match node_min.get(&node_id) {
            Some(&v) => v,
            None => 0,
        };
        let cur_max = match node_max.get(&node_id) {
            Some(&v) => v,
            None => 0,
        };
        for link in graph.links.values() {
            if !link.is_active {
                continue;
            }
            let src_port = match graph.ports.get(&link.source_port_id) {
                Some(p) => p,
                None => continue,
            };
            if src_port.node_id != node_id {
                continue;
            }
            let dst_port = match graph.ports.get(&link.dest_port_id) {
                Some(p) => p,
                None => continue,
            };
            let dst_node = dst_port.node_id;
            let extra = match hop_extra_map.get(&link.link_id) {
                Some(&v) => v,
                None => 0,
            };
            let dst_offset = match graph.nodes.get(&dst_node) {
                Some(n) => n.latency_offset_frames,
                None => 0,
            };
            let cand_min = cur_min.saturating_add(extra).saturating_add(dst_offset);
            let cand_max = cur_max.saturating_add(extra).saturating_add(dst_offset);
            let prev_min = match node_min.get(&dst_node) {
                Some(&v) => v,
                None => 0,
            };
            let prev_max = match node_max.get(&dst_node) {
                Some(&v) => v,
                None => 0,
            };
            if prev_min == 0 || cand_min < prev_min {
                node_min.insert(dst_node, cand_min);
            }
            if cand_max > prev_max {
                node_max.insert(dst_node, cand_max);
            }
        }
    }

    let mut summaries = BTreeMap::new();
    for (&port_id, port) in &graph.ports {
        let base_min = match node_min.get(&port.node_id) {
            Some(&v) => v,
            None => 0,
        };
        let base_max = match node_max.get(&port.node_id) {
            Some(&v) => v,
            None => 0,
        };
        summaries.insert(
            port_id,
            PortLatencySummary {
                port_id,
                node_id: port.node_id,
                min_frames: base_min.saturating_add(port.latency_range_min_frames),
                max_frames: base_max.saturating_add(port.latency_range_max_frames),
            },
        );
    }
    Ok(summaries)
}

pub fn compute_bridge_plan_fingerprint(plan: &GraphBridgePlan) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    hash = fnv_mix_u32(hash, plan.negotiation.effective_quantum_frames);
    hash = fnv_mix_u32(hash, plan.negotiation.effective_sample_rate_hz);
    hash = fnv_mix_u64(hash, plan.negotiation.period_duration_us);
    hash = fnv_mix_u32(hash, plan.total_critical_path_frames);
    hash = fnv_mix_u64(hash, plan.total_critical_path_us);
    for &node_id in &plan.topological_nodes {
        hash = fnv_mix_u64(hash, node_id);
    }
    for domain in &plan.clock_domains_present {
        hash = fnv_mix_u8(hash, domain.code());
    }
    for hop in &plan.bridge_hops {
        hash = fnv_mix_u64(hash, hop.link_id);
        hash = fnv_mix_u64(hash, hop.source_node_id);
        hash = fnv_mix_u64(hash, hop.dest_node_id);
        hash = fnv_mix_u8(hash, hop.source_backend.code());
        hash = fnv_mix_u8(hash, hop.dest_backend.code());
        hash = fnv_mix_u8(hash, hop.resolved_mode.code());
        hash = fnv_mix_u32(hash, hop.extra_buffer_frames);
        hash = fnv_mix_u32(hash, hop.fifo_capacity_frames);
    }
    hash
}

pub fn verify_bridge_plan_fingerprint(
    plan: &GraphBridgePlan,
    expected: u64,
) -> Result<(), BridgeError> {
    let actual = compute_bridge_plan_fingerprint(plan);
    if actual != expected {
        return Err(BridgeError::FingerprintMismatch { expected, actual });
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BridgeAuditFinding {
    pub code: &'static str,
    pub severity: BridgeAuditSeverity,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BridgeAuditReport {
    pub is_compliant: bool,
    pub findings: Vec<BridgeAuditFinding>,
    pub fingerprint: u64,
}

pub fn audit_bridge_plan(
    graph: &RoutingGraph,
    policy: &QuantumPolicy,
    plan: &GraphBridgePlan,
) -> BridgeAuditReport {
    let mut findings = Vec::new();
    let mut has_critical = false;

    let actual_fp = compute_bridge_plan_fingerprint(plan);
    if actual_fp != plan.fingerprint {
        has_critical = true;
        findings.push(BridgeAuditFinding {
            code: "FINGERPRINT_DRIFT",
            severity: BridgeAuditSeverity::Critical,
            message_zh: format!(
                "桥接计划指纹不一致：记录值 {:#018x}，重算值 {actual_fp:#018x}",
                plan.fingerprint
            ),
        });
    }

    if plan.total_critical_path_frames > policy.max_bridge_latency_frames {
        has_critical = true;
        findings.push(BridgeAuditFinding {
            code: "LATENCY_BUDGET_EXCEEDED",
            severity: BridgeAuditSeverity::Critical,
            message_zh: format!(
                "关键路径延迟 {} 帧超过策略预算上限 {} 帧",
                plan.total_critical_path_frames, policy.max_bridge_latency_frames
            ),
        });
    }

    if plan.clock_domains_present.len() > 1 {
        findings.push(BridgeAuditFinding {
            code: "MULTI_CLOCK_DOMAIN",
            severity: BridgeAuditSeverity::Warning,
            message_zh: format!(
                "检测到 {} 个时钟域共存，需持续监控时钟漂移与重采样抖动",
                plan.clock_domains_present.len()
            ),
        });
    }

    for hop in &plan.bridge_hops {
        if hop.resolved_mode == LinkBridgeMode::ClockResampleAdapter && !hop.needs_fifo {
            has_critical = true;
            findings.push(BridgeAuditFinding {
                code: "MISSING_FIFO_FOR_RESAMPLE",
                severity: BridgeAuditSeverity::Critical,
                message_zh: format!("连线 {} 启用了重采样但未分配异步 FIFO", hop.link_id),
            });
        }
    }

    if graph.links.is_empty() {
        findings.push(BridgeAuditFinding {
            code: "NO_ACTIVE_LINKS",
            severity: BridgeAuditSeverity::Info,
            message_zh: "路由图当前无任何连线，仅完成节点量子协商".to_string(),
        });
    }

    if plan.negotiation.clamped_from_preferred {
        findings.push(BridgeAuditFinding {
            code: "QUANTUM_CLAMPED",
            severity: BridgeAuditSeverity::Info,
            message_zh: format!(
                "有效量子帧数已从首选值 {} 调整为 {}",
                policy.preferred_quantum_frames, plan.negotiation.effective_quantum_frames
            ),
        });
    }

    BridgeAuditReport {
        is_compliant: !has_critical,
        findings,
        fingerprint: actual_fp,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuantumBridgeSession {
    phase: BridgeSessionPhase,
    active_quantum_frames: u32,
    pending_quantum_frames: Option<u32>,
    freewheel_restore_quantum: Option<u32>,
    epoch: u64,
    switch_count: u64,
    xrun_count: u64,
    max_clock_drift_ppm: u32,
    observed_drift_ppm: i32,
}

impl QuantumBridgeSession {
    pub fn new(policy: &QuantumPolicy) -> Result<Self, BridgeError> {
        policy.validate()?;
        Ok(Self {
            phase: BridgeSessionPhase::Idle,
            active_quantum_frames: policy.preferred_quantum_frames,
            pending_quantum_frames: None,
            freewheel_restore_quantum: None,
            epoch: 0,
            switch_count: 0,
            xrun_count: 0,
            max_clock_drift_ppm: policy.max_clock_drift_ppm,
            observed_drift_ppm: 0,
        })
    }

    pub fn phase(&self) -> BridgeSessionPhase {
        self.phase
    }

    pub fn active_quantum_frames(&self) -> u32 {
        self.active_quantum_frames
    }

    pub fn epoch(&self) -> u64 {
        self.epoch
    }

    pub fn switch_count(&self) -> u64 {
        self.switch_count
    }

    pub fn xrun_count(&self) -> u64 {
        self.xrun_count
    }

    pub fn begin_negotiation(&mut self) -> Result<(), BridgeError> {
        if self.phase != BridgeSessionPhase::Idle && self.phase != BridgeSessionPhase::Suspended {
            return Err(BridgeError::InvalidStateTransition {
                phase: self.phase,
                event: "开始协商",
            });
        }
        self.phase = BridgeSessionPhase::Negotiating;
        Ok(())
    }

    pub fn activate(&mut self, quantum_frames: u32) -> Result<(), BridgeError> {
        if self.phase != BridgeSessionPhase::Negotiating {
            return Err(BridgeError::InvalidStateTransition {
                phase: self.phase,
                event: "激活桥接",
            });
        }
        validate_single_quantum(quantum_frames, false)?;
        self.active_quantum_frames = quantum_frames;
        self.pending_quantum_frames = None;
        self.phase = BridgeSessionPhase::Active;
        self.epoch = self.epoch.saturating_add(1);
        Ok(())
    }

    pub fn request_quantum_switch(
        &mut self,
        graph: &RoutingGraph,
        policy: &QuantumPolicy,
        target_quantum: u32,
    ) -> Result<(), BridgeError> {
        if self.phase != BridgeSessionPhase::Active {
            return Err(BridgeError::InvalidStateTransition {
                phase: self.phase,
                event: "请求动态量子切换",
            });
        }
        policy.validate()?;
        validate_single_quantum(target_quantum, policy.force_power_of_two)?;
        if !policy.allow_dynamic_resize {
            return Err(BridgeError::InvalidPolicyParameter {
                field: "当前策略未开启允许动态量子调整",
            });
        }
        for node in graph.nodes.values() {
            if !node.supports_dynamic_quantum {
                return Err(BridgeError::DynamicSwitchForbidden {
                    node_id: node.node_id,
                });
            }
            if target_quantum < node.min_quantum_frames || target_quantum > node.max_quantum_frames
            {
                return Err(BridgeError::QuantumIntersectionEmpty {
                    policy_min: policy.min_quantum_frames,
                    policy_max: policy.max_quantum_frames,
                    node_id: node.node_id,
                    node_min: node.min_quantum_frames,
                    node_max: node.max_quantum_frames,
                });
            }
        }
        self.pending_quantum_frames = Some(target_quantum);
        self.phase = BridgeSessionPhase::SwitchingQuantum;
        Ok(())
    }

    pub fn commit_quantum_switch(&mut self) -> Result<u32, BridgeError> {
        if self.phase != BridgeSessionPhase::SwitchingQuantum {
            return Err(BridgeError::InvalidStateTransition {
                phase: self.phase,
                event: "提交量子切换",
            });
        }
        let target = match self.pending_quantum_frames.take() {
            Some(v) => v,
            None => {
                return Err(BridgeError::InvalidStateTransition {
                    phase: self.phase,
                    event: "提交空目标量子切换",
                });
            }
        };
        self.active_quantum_frames = target;
        self.switch_count = self.switch_count.saturating_add(1);
        self.epoch = self.epoch.saturating_add(1);
        self.phase = BridgeSessionPhase::Active;
        Ok(target)
    }

    pub fn enter_freewheel(&mut self, freewheel_quantum: u32) -> Result<(), BridgeError> {
        if self.phase != BridgeSessionPhase::Active {
            return Err(BridgeError::InvalidStateTransition {
                phase: self.phase,
                event: "进入自由轮模式",
            });
        }
        validate_single_quantum(freewheel_quantum, false)?;
        self.freewheel_restore_quantum = Some(self.active_quantum_frames);
        self.active_quantum_frames = freewheel_quantum;
        self.phase = BridgeSessionPhase::Freewheel;
        self.epoch = self.epoch.saturating_add(1);
        Ok(())
    }

    pub fn exit_freewheel(&mut self) -> Result<u32, BridgeError> {
        if self.phase != BridgeSessionPhase::Freewheel {
            return Err(BridgeError::InvalidStateTransition {
                phase: self.phase,
                event: "退出自由轮模式",
            });
        }
        let restore = match self.freewheel_restore_quantum.take() {
            Some(v) => v,
            None => self.active_quantum_frames,
        };
        self.active_quantum_frames = restore;
        self.phase = BridgeSessionPhase::Active;
        self.epoch = self.epoch.saturating_add(1);
        Ok(restore)
    }

    pub fn record_clock_drift(&mut self, observed_ppm: i32) -> Result<(), BridgeError> {
        self.observed_drift_ppm = observed_ppm;
        let abs_ppm = observed_ppm.unsigned_abs();
        if abs_ppm > self.max_clock_drift_ppm {
            self.phase = BridgeSessionPhase::Degraded;
            return Err(BridgeError::ClockDriftExceeded {
                observed_ppm,
                max_ppm: self.max_clock_drift_ppm,
            });
        }
        Ok(())
    }

    pub fn record_xrun(&mut self) {
        self.xrun_count = self.xrun_count.saturating_add(1);
        if self.phase == BridgeSessionPhase::Active && self.xrun_count >= 3 {
            self.phase = BridgeSessionPhase::Degraded;
        }
    }

    pub fn suspend(&mut self) {
        self.pending_quantum_frames = None;
        self.phase = BridgeSessionPhase::Suspended;
    }

    pub fn resume_from_degraded(&mut self) -> Result<(), BridgeError> {
        if self.phase != BridgeSessionPhase::Degraded {
            return Err(BridgeError::InvalidStateTransition {
                phase: self.phase,
                event: "从降级状态恢复",
            });
        }
        self.observed_drift_ppm = 0;
        self.xrun_count = 0;
        self.phase = BridgeSessionPhase::Active;
        self.epoch = self.epoch.saturating_add(1);
        Ok(())
    }
}

pub fn frames_to_micros(frames: u32, sample_rate_hz: u32) -> u64 {
    if sample_rate_hz == 0 {
        return 0;
    }
    let numer = u128::from(frames) * 1_000_000u128;
    let denom = u128::from(sample_rate_hz);
    let rounded = (numer + denom / 2) / denom;
    u64::try_from(rounded).map_or(u64::MAX, |v| v)
}

fn validate_single_quantum(frames: u32, force_power_of_two: bool) -> Result<(), BridgeError> {
    if !(MIN_ALLOWED_QUANTUM..=MAX_ALLOWED_QUANTUM).contains(&frames) {
        return Err(BridgeError::InvalidQuantumValue {
            frames,
            reason: "必须位于 16..=8192 帧之间",
        });
    }
    if force_power_of_two && !frames.is_power_of_two() {
        return Err(BridgeError::InvalidQuantumValue {
            frames,
            reason: "当前策略要求量子帧数为 2 的幂次",
        });
    }
    Ok(())
}

fn validate_quantum_bounds(
    min_frames: u32,
    max_frames: u32,
    preferred_frames: u32,
    force_power_of_two: bool,
) -> Result<(), BridgeError> {
    validate_single_quantum(min_frames, force_power_of_two)?;
    validate_single_quantum(max_frames, force_power_of_two)?;
    validate_single_quantum(preferred_frames, force_power_of_two)?;
    if min_frames > max_frames || preferred_frames < min_frames || preferred_frames > max_frames {
        return Err(BridgeError::InvalidQuantumBounds {
            min_frames,
            max_frames,
            preferred_frames,
        });
    }
    Ok(())
}

fn align_quantum_power_of_two_in_range(
    target: u32,
    range_min: u32,
    range_max: u32,
) -> Result<u32, BridgeError> {
    let mut candidate = 1u32;
    while candidate < target && candidate < MAX_ALLOWED_QUANTUM {
        candidate = candidate.saturating_mul(2);
    }
    if candidate >= range_min && candidate <= range_max {
        return Ok(candidate);
    }
    let mut lower = candidate / 2;
    while lower >= MIN_ALLOWED_QUANTUM {
        if lower >= range_min && lower <= range_max {
            return Ok(lower);
        }
        lower /= 2;
    }
    Err(BridgeError::InvalidQuantumBounds {
        min_frames: range_min,
        max_frames: range_max,
        preferred_frames: target,
    })
}

fn next_power_of_two_or_same(value: u32) -> u32 {
    if value <= 1 {
        return 1;
    }
    value.checked_next_power_of_two().map_or(u32::MAX, |v| v)
}

fn media_kinds_compatible(src: PortMediaKind, dst: PortMediaKind) -> bool {
    if src == dst {
        return true;
    }
    src.is_audio() && dst.is_audio()
}

fn fnv_mix_u8(mut hash: u64, byte: u8) -> u64 {
    hash ^= u64::from(byte);
    hash.wrapping_mul(FNV_PRIME)
}

fn fnv_mix_u32(mut hash: u64, value: u32) -> u64 {
    for b in value.to_le_bytes() {
        hash = fnv_mix_u8(hash, b);
    }
    hash
}

fn fnv_mix_u64(mut hash: u64, value: u64) -> u64 {
    for b in value.to_le_bytes() {
        hash = fnv_mix_u8(hash, b);
    }
    hash
}

#[cfg(test)]
mod tests;

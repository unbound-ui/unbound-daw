use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AudioGraphBackend {
    PipeWire,
    Jack,
    PipeWireJackBridge,
}

impl AudioGraphBackend {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::PipeWire => "PipeWire 图调度后端",
            Self::Jack => "JACK 实时图后端",
            Self::PipeWireJackBridge => "PipeWire-JACK 桥接后端",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClockSyncMode {
    Freewheel,
    InternalMaster,
    ExternalWordClock,
    PipeWireGraphFollower,
    JackTransportMaster,
}

impl ClockSyncMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Freewheel => "自由轮转离线时钟",
            Self::InternalMaster => "内部主时钟",
            Self::ExternalWordClock => "外部字时钟锁定",
            Self::PipeWireGraphFollower => "PipeWire 图时钟跟随",
            Self::JackTransportMaster => "JACK 传输主时钟",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GraphNodeRole {
    Driver,
    DawEngine,
    HardwareInput,
    HardwareOutput,
    PluginHost,
    MonitorBridge,
}

impl GraphNodeRole {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Driver => "时钟驱动节点",
            Self::DawEngine => "DAW 音频引擎节点",
            Self::HardwareInput => "硬件输入节点",
            Self::HardwareOutput => "硬件输出节点",
            Self::PluginHost => "插件宿主节点",
            Self::MonitorBridge => "监听桥接节点",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LinkDirection {
    InputToDaw,
    DawToOutput,
    InternalLoopback,
    MidiSidechain,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PortFormat {
    F32Planar,
    F32Interleaved,
    I24Packed,
    I32Planar,
}

impl PortFormat {
    pub fn bytes_per_sample(self) -> u32 {
        match self {
            Self::F32Planar | Self::F32Interleaved | Self::I32Planar => 4,
            Self::I24Packed => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum XRunCause {
    CallbackOverrun,
    BufferUnderrun,
    ClockDrift,
    GraphReconfiguration,
    PriorityInversion,
    ThermalThrottle,
    Unknown,
}

impl XRunCause {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::CallbackOverrun => "回调超时溢出",
            Self::BufferUnderrun => "缓冲区欠载",
            Self::ClockDrift => "时钟漂移失步",
            Self::GraphReconfiguration => "图拓扑重配置抖动",
            Self::PriorityInversion => "线程优先级反转",
            Self::ThermalThrottle => "处理器降频节流",
            Self::Unknown => "未知原因",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DegradationStage {
    Nominal,
    QuantumStepUp,
    NonEssentialBypass,
    OversamplingReduced,
    SafeMuteHold,
    GraphSuspend,
}

impl DegradationStage {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Nominal => "标称低延迟运行",
            Self::QuantumStepUp => "量子缓冲升档缓冲",
            Self::NonEssentialBypass => "非核心总线旁通",
            Self::OversamplingReduced => "过采样倍率降级",
            Self::SafeMuteHold => "安全淡出静音保持",
            Self::GraphSuspend => "图同步挂起保护",
        }
    }

    pub fn severity_rank(self) -> u8 {
        match self {
            Self::Nominal => 0,
            Self::QuantumStepUp => 1,
            Self::NonEssentialBypass => 2,
            Self::OversamplingReduced => 3,
            Self::SafeMuteHold => 4,
            Self::GraphSuspend => 5,
        }
    }

    pub fn next_safer(self) -> Self {
        match self {
            Self::Nominal => Self::QuantumStepUp,
            Self::QuantumStepUp => Self::NonEssentialBypass,
            Self::NonEssentialBypass => Self::OversamplingReduced,
            Self::OversamplingReduced => Self::SafeMuteHold,
            Self::SafeMuteHold | Self::GraphSuspend => Self::GraphSuspend,
        }
    }

    pub fn prev_sharper(self) -> Self {
        match self {
            Self::Nominal | Self::QuantumStepUp => Self::Nominal,
            Self::NonEssentialBypass => Self::QuantumStepUp,
            Self::OversamplingReduced => Self::NonEssentialBypass,
            Self::SafeMuteHold => Self::OversamplingReduced,
            Self::GraphSuspend => Self::SafeMuteHold,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RecoveryAction {
    KeepNominal,
    ForceQuantumFrames(u32),
    BypassAuxiliaryBuses,
    CapOversamplingFactor(u8),
    EngageSoftMuteFade(u32),
    RebuildGraphLinks,
    ResetTransportClock,
}

impl RecoveryAction {
    pub fn label_zh(self) -> String {
        match self {
            Self::KeepNominal => "保持标称量子配置".to_string(),
            Self::ForceQuantumFrames(frames) => format!("强制切换量子帧数为 {frames}"),
            Self::BypassAuxiliaryBuses => "旁通非核心辅助总线".to_string(),
            Self::CapOversamplingFactor(factor) => format!("限制过采样倍率为 {factor}x"),
            Self::EngageSoftMuteFade(frames) => format!("启用 {frames} 帧软淡出静音保护"),
            Self::RebuildGraphLinks => "重建音频图端口连线".to_string(),
            Self::ResetTransportClock => "重置传输时钟基准".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GraphSyncError {
    InvalidSampleRate(u32),
    InvalidQuantumFrames(u32),
    QuantumRangeInverted { min: u32, max: u32 },
    PreferredQuantumOutOfRange { preferred: u32, min: u32, max: u32 },
    EmptyQuantumLadder,
    InvalidDeadlineRatio(u16),
    InvalidDriftPpm(u32),
    InvalidNodeId(String),
    InvalidPortId(String),
    InvalidLinkId(String),
    DuplicateNodeId(String),
    DuplicateLinkId(String),
    MissingNode(String),
    MissingPort { node_id: String, port_id: String },
    GraphCycleDetected(Vec<String>),
    SampleRateMismatch { graph_hz: u32, policy_hz: u32 },
    InvalidRecoveryThreshold(u32),
    InvalidCooldownMs(u64),
    InvalidFadeFrames(u32),
    EmptyTopology,
}

impl GraphSyncError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidSampleRate(rate) => {
                format!("无效的采样率 {rate} Hz，仅支持 44100 至 384000 Hz 之间的标准值")
            }
            Self::InvalidQuantumFrames(frames) => {
                format!("无效的量子缓冲帧数 {frames}，必须为 16 至 8192 之间的 2 的幂次")
            }
            Self::QuantumRangeInverted { min, max } => {
                format!("量子缓冲范围倒置：最小值 {min} 大于最大值 {max}")
            }
            Self::PreferredQuantumOutOfRange {
                preferred,
                min,
                max,
            } => {
                format!("首选量子帧数 {preferred} 超出允许范围 [{min}, {max}]")
            }
            Self::EmptyQuantumLadder => "量子缓冲升档阶梯不能为空".to_string(),
            Self::InvalidDeadlineRatio(ratio) => {
                format!("截止时间预算比例 {ratio}‰ 无效，必须在 100‰ 至 950‰ 之间")
            }
            Self::InvalidDriftPpm(ppm) => {
                format!("最大允许时钟漂移 {ppm} ppm 无效，必须在 1 至 5000 ppm 之间")
            }
            Self::InvalidNodeId(id) => format!("节点标识 \"{id}\" 无效或为空"),
            Self::InvalidPortId(id) => format!("端口标识 \"{id}\" 无效或为空"),
            Self::InvalidLinkId(id) => format!("连线标识 \"{id}\" 无效或为空"),
            Self::DuplicateNodeId(id) => format!("音频图中存在重复节点标识 \"{id}\""),
            Self::DuplicateLinkId(id) => format!("音频图中存在重复连线标识 \"{id}\""),
            Self::MissingNode(id) => format!("音频图中未找到指定节点 \"{id}\""),
            Self::MissingPort { node_id, port_id } => {
                format!("节点 \"{node_id}\" 上未找到端口 \"{port_id}\"")
            }
            Self::GraphCycleDetected(nodes) => {
                format!("检测到音频图拓扑环路，涉及节点：{}", nodes.join(" -> "))
            }
            Self::SampleRateMismatch {
                graph_hz,
                policy_hz,
            } => {
                format!("音频图采样率 {graph_hz} Hz 与量子策略采样率 {policy_hz} Hz 不一致")
            }
            Self::InvalidRecoveryThreshold(threshold) => {
                format!("恢复/降级阈值 {threshold} 必须大于 0")
            }
            Self::InvalidCooldownMs(cooldown) => {
                format!("状态切换冷却时间 {cooldown} 毫秒无效，不能超过 60000 毫秒")
            }
            Self::InvalidFadeFrames(frames) => {
                format!("软淡出/淡入帧数 {frames} 必须在 16 至 4096 之间")
            }
            Self::EmptyTopology => "音频图拓扑不能为空，至少需要一个活动节点".to_string(),
        }
    }
}

impl fmt::Display for GraphSyncError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for GraphSyncError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuantumPolicy {
    pub sample_rate_hz: u32,
    pub min_quantum_frames: u32,
    pub preferred_quantum_frames: u32,
    pub max_quantum_frames: u32,
    pub allowed_ladder: Vec<u32>,
    pub deadline_budget_ratio_permille: u16,
    pub max_drift_ppm: u32,
}

impl QuantumPolicy {
    pub fn default_pipewire() -> Self {
        Self {
            sample_rate_hz: 48_000,
            min_quantum_frames: 64,
            preferred_quantum_frames: 128,
            max_quantum_frames: 2048,
            allowed_ladder: vec![64, 128, 256, 512, 1024, 2048],
            deadline_budget_ratio_permille: 850,
            max_drift_ppm: 120,
        }
    }

    pub fn default_jack() -> Self {
        Self {
            sample_rate_hz: 48_000,
            min_quantum_frames: 64,
            preferred_quantum_frames: 128,
            max_quantum_frames: 1024,
            allowed_ladder: vec![64, 128, 256, 512, 1024],
            deadline_budget_ratio_permille: 800,
            max_drift_ppm: 80,
        }
    }

    pub fn low_latency_tracking() -> Self {
        Self {
            sample_rate_hz: 48_000,
            min_quantum_frames: 32,
            preferred_quantum_frames: 64,
            max_quantum_frames: 512,
            allowed_ladder: vec![32, 64, 128, 256, 512],
            deadline_budget_ratio_permille: 750,
            max_drift_ppm: 50,
        }
    }

    pub fn validate(&self) -> Result<(), GraphSyncError> {
        if !is_valid_sample_rate(self.sample_rate_hz) {
            return Err(GraphSyncError::InvalidSampleRate(self.sample_rate_hz));
        }
        if !is_valid_quantum(self.min_quantum_frames) {
            return Err(GraphSyncError::InvalidQuantumFrames(
                self.min_quantum_frames,
            ));
        }
        if !is_valid_quantum(self.max_quantum_frames) {
            return Err(GraphSyncError::InvalidQuantumFrames(
                self.max_quantum_frames,
            ));
        }
        if self.min_quantum_frames > self.max_quantum_frames {
            return Err(GraphSyncError::QuantumRangeInverted {
                min: self.min_quantum_frames,
                max: self.max_quantum_frames,
            });
        }
        if !is_valid_quantum(self.preferred_quantum_frames) {
            return Err(GraphSyncError::InvalidQuantumFrames(
                self.preferred_quantum_frames,
            ));
        }
        if self.preferred_quantum_frames < self.min_quantum_frames
            || self.preferred_quantum_frames > self.max_quantum_frames
        {
            return Err(GraphSyncError::PreferredQuantumOutOfRange {
                preferred: self.preferred_quantum_frames,
                min: self.min_quantum_frames,
                max: self.max_quantum_frames,
            });
        }
        if self.allowed_ladder.is_empty() {
            return Err(GraphSyncError::EmptyQuantumLadder);
        }
        for &step in &self.allowed_ladder {
            if !is_valid_quantum(step) {
                return Err(GraphSyncError::InvalidQuantumFrames(step));
            }
            if step < self.min_quantum_frames || step > self.max_quantum_frames {
                return Err(GraphSyncError::PreferredQuantumOutOfRange {
                    preferred: step,
                    min: self.min_quantum_frames,
                    max: self.max_quantum_frames,
                });
            }
        }
        if !(100..=950).contains(&self.deadline_budget_ratio_permille) {
            return Err(GraphSyncError::InvalidDeadlineRatio(
                self.deadline_budget_ratio_permille,
            ));
        }
        if !(1..=5000).contains(&self.max_drift_ppm) {
            return Err(GraphSyncError::InvalidDriftPpm(self.max_drift_ppm));
        }
        Ok(())
    }

    pub fn normalized_ladder(&self) -> Vec<u32> {
        let mut set = BTreeSet::new();
        for &step in &self.allowed_ladder {
            set.insert(step);
        }
        set.insert(self.preferred_quantum_frames);
        set.into_iter().collect()
    }

    pub fn nominal_period_us(&self, quantum_frames: u32) -> Result<u64, GraphSyncError> {
        if !is_valid_quantum(quantum_frames) {
            return Err(GraphSyncError::InvalidQuantumFrames(quantum_frames));
        }
        if !is_valid_sample_rate(self.sample_rate_hz) {
            return Err(GraphSyncError::InvalidSampleRate(self.sample_rate_hz));
        }
        let num = u64::from(quantum_frames).saturating_mul(1_000_000);
        let den = u64::from(self.sample_rate_hz);
        Ok(num / den)
    }

    pub fn deadline_us(&self, quantum_frames: u32) -> Result<u64, GraphSyncError> {
        let period = self.nominal_period_us(quantum_frames)?;
        Ok(period.saturating_mul(u64::from(self.deadline_budget_ratio_permille)) / 1000)
    }

    pub fn nearest_allowed_quantum(&self, requested_frames: u32) -> Result<u32, GraphSyncError> {
        self.validate()?;
        let ladder = self.normalized_ladder();
        let mut best = ladder[0];
        let mut best_diff = best.abs_diff(requested_frames);
        for &candidate in &ladder[1..] {
            let diff = candidate.abs_diff(requested_frames);
            if diff < best_diff || (diff == best_diff && candidate > best) {
                best = candidate;
                best_diff = diff;
            }
        }
        Ok(best)
    }

    pub fn step_up_quantum(&self, current_frames: u32) -> Option<u32> {
        self.normalized_ladder()
            .into_iter()
            .find(|&q| q > current_frames)
    }

    pub fn step_down_quantum(&self, current_frames: u32) -> Option<u32> {
        self.normalized_ladder()
            .into_iter()
            .rev()
            .find(|&q| q < current_frames)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphPort {
    pub port_id: String,
    pub name: String,
    pub format: PortFormat,
    pub channel_index: u16,
    pub is_physical: bool,
    pub latency_min_frames: u32,
    pub latency_max_frames: u32,
}

impl GraphPort {
    pub fn new(port_id: &str, name: &str, format: PortFormat, channel_index: u16) -> Self {
        Self {
            port_id: port_id.to_string(),
            name: name.to_string(),
            format,
            channel_index,
            is_physical: false,
            latency_min_frames: 0,
            latency_max_frames: 0,
        }
    }

    pub fn with_physical(mut self, is_physical: bool) -> Self {
        self.is_physical = is_physical;
        self
    }

    pub fn with_latency_range(mut self, min_frames: u32, max_frames: u32) -> Self {
        self.latency_min_frames = min_frames;
        self.latency_max_frames = max_frames.max(min_frames);
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphNode {
    pub node_id: String,
    pub name: String,
    pub role: GraphNodeRole,
    pub quantum_hint_frames: Option<u32>,
    pub internal_latency_frames: u32,
    pub is_active: bool,
    pub priority_class: u8,
    pub ports: BTreeMap<String, GraphPort>,
}

impl GraphNode {
    pub fn new(node_id: &str, name: &str, role: GraphNodeRole) -> Self {
        Self {
            node_id: node_id.to_string(),
            name: name.to_string(),
            role,
            quantum_hint_frames: None,
            internal_latency_frames: 0,
            is_active: true,
            priority_class: 80,
            ports: BTreeMap::new(),
        }
    }

    pub fn with_quantum_hint(mut self, frames: u32) -> Self {
        self.quantum_hint_frames = Some(frames);
        self
    }

    pub fn with_internal_latency(mut self, frames: u32) -> Self {
        self.internal_latency_frames = frames;
        self
    }

    pub fn with_port(mut self, port: GraphPort) -> Self {
        self.ports.insert(port.port_id.clone(), port);
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphLink {
    pub link_id: String,
    pub source_node_id: String,
    pub source_port_id: String,
    pub dest_node_id: String,
    pub dest_port_id: String,
    pub direction: LinkDirection,
    pub extra_latency_frames: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioGraphTopology {
    pub backend: AudioGraphBackend,
    pub clock_mode: ClockSyncMode,
    pub sample_rate_hz: u32,
    pub active_quantum_frames: u32,
    pub nodes: BTreeMap<String, GraphNode>,
    pub links: BTreeMap<String, GraphLink>,
}

impl AudioGraphTopology {
    pub fn new(
        backend: AudioGraphBackend,
        clock_mode: ClockSyncMode,
        sample_rate_hz: u32,
        active_quantum_frames: u32,
    ) -> Self {
        Self {
            backend,
            clock_mode,
            sample_rate_hz,
            active_quantum_frames,
            nodes: BTreeMap::new(),
            links: BTreeMap::new(),
        }
    }

    pub fn add_node(&mut self, node: GraphNode) -> Result<(), GraphSyncError> {
        if node.node_id.trim().is_empty() {
            return Err(GraphSyncError::InvalidNodeId(node.node_id));
        }
        if self.nodes.contains_key(&node.node_id) {
            return Err(GraphSyncError::DuplicateNodeId(node.node_id));
        }
        for port_id in node.ports.keys() {
            if port_id.trim().is_empty() {
                return Err(GraphSyncError::InvalidPortId(port_id.clone()));
            }
        }
        self.nodes.insert(node.node_id.clone(), node);
        Ok(())
    }

    pub fn add_link(&mut self, link: GraphLink) -> Result<(), GraphSyncError> {
        if link.link_id.trim().is_empty() {
            return Err(GraphSyncError::InvalidLinkId(link.link_id));
        }
        if self.links.contains_key(&link.link_id) {
            return Err(GraphSyncError::DuplicateLinkId(link.link_id));
        }
        let src_node = self
            .nodes
            .get(&link.source_node_id)
            .ok_or_else(|| GraphSyncError::MissingNode(link.source_node_id.clone()))?;
        if !src_node.ports.contains_key(&link.source_port_id) {
            return Err(GraphSyncError::MissingPort {
                node_id: link.source_node_id,
                port_id: link.source_port_id,
            });
        }
        let dst_node = self
            .nodes
            .get(&link.dest_node_id)
            .ok_or_else(|| GraphSyncError::MissingNode(link.dest_node_id.clone()))?;
        if !dst_node.ports.contains_key(&link.dest_port_id) {
            return Err(GraphSyncError::MissingPort {
                node_id: link.dest_node_id,
                port_id: link.dest_port_id,
            });
        }
        self.links.insert(link.link_id.clone(), link);
        Ok(())
    }

    pub fn validate(&self) -> Result<(), GraphSyncError> {
        if !is_valid_sample_rate(self.sample_rate_hz) {
            return Err(GraphSyncError::InvalidSampleRate(self.sample_rate_hz));
        }
        if !is_valid_quantum(self.active_quantum_frames) {
            return Err(GraphSyncError::InvalidQuantumFrames(
                self.active_quantum_frames,
            ));
        }
        if self.nodes.is_empty() {
            return Err(GraphSyncError::EmptyTopology);
        }
        for (node_id, node) in &self.nodes {
            if node_id.trim().is_empty() {
                return Err(GraphSyncError::InvalidNodeId(node_id.clone()));
            }
            if let Some(hint) = node.quantum_hint_frames
                && !is_valid_quantum(hint)
            {
                return Err(GraphSyncError::InvalidQuantumFrames(hint));
            }
            for port_id in node.ports.keys() {
                if port_id.trim().is_empty() {
                    return Err(GraphSyncError::InvalidPortId(port_id.clone()));
                }
            }
        }
        for (link_id, link) in &self.links {
            if link_id.trim().is_empty() {
                return Err(GraphSyncError::InvalidLinkId(link_id.clone()));
            }
            let src_node = self
                .nodes
                .get(&link.source_node_id)
                .ok_or_else(|| GraphSyncError::MissingNode(link.source_node_id.clone()))?;
            if !src_node.ports.contains_key(&link.source_port_id) {
                return Err(GraphSyncError::MissingPort {
                    node_id: link.source_node_id.clone(),
                    port_id: link.source_port_id.clone(),
                });
            }
            let dst_node = self
                .nodes
                .get(&link.dest_node_id)
                .ok_or_else(|| GraphSyncError::MissingNode(link.dest_node_id.clone()))?;
            if !dst_node.ports.contains_key(&link.dest_port_id) {
                return Err(GraphSyncError::MissingPort {
                    node_id: link.dest_node_id.clone(),
                    port_id: link.dest_port_id.clone(),
                });
            }
        }
        let _ = self.topological_order()?;
        Ok(())
    }

    pub fn topological_order(&self) -> Result<Vec<String>, GraphSyncError> {
        let mut indegree: BTreeMap<String, usize> = BTreeMap::new();
        let mut adj: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for node_id in self.nodes.keys() {
            indegree.insert(node_id.clone(), 0);
            adj.insert(node_id.clone(), BTreeSet::new());
        }
        for link in self.links.values() {
            let neighbors = adj.entry(link.source_node_id.clone()).or_default();
            if neighbors.insert(link.dest_node_id.clone()) {
                let entry = indegree.entry(link.dest_node_id.clone()).or_insert(0);
                *entry = entry.saturating_add(1);
            }
        }
        let mut queue = VecDeque::new();
        for (node_id, &deg) in &indegree {
            if deg == 0 {
                queue.push_back(node_id.clone());
            }
        }
        let mut order = Vec::with_capacity(self.nodes.len());
        while let Some(current) = queue.pop_front() {
            order.push(current.clone());
            if let Some(next_nodes) = adj.get(&current) {
                for next in next_nodes {
                    if let Some(deg) = indegree.get_mut(next) {
                        *deg = deg.saturating_sub(1);
                        if *deg == 0 {
                            queue.push_back(next.clone());
                        }
                    }
                }
            }
        }
        if order.len() != self.nodes.len() {
            let cycle_nodes: Vec<String> = indegree
                .into_iter()
                .filter(|(_, deg)| *deg > 0)
                .map(|(id, _)| id)
                .collect();
            return Err(GraphSyncError::GraphCycleDetected(cycle_nodes));
        }
        Ok(order)
    }

    pub fn total_critical_path_latency_frames(&self) -> Result<u32, GraphSyncError> {
        let order = self.topological_order()?;
        let mut best: BTreeMap<String, u32> = BTreeMap::new();
        for node_id in &order {
            let node_lat = self
                .nodes
                .get(node_id)
                .filter(|n| n.is_active)
                .map_or(0, |n| n.internal_latency_frames);
            best.insert(node_id.clone(), node_lat);
        }
        for node_id in &order {
            let cur = best.get(node_id).copied().unwrap_or(0);
            for link in self.links.values() {
                if link.source_node_id == *node_id {
                    let dst_lat = self
                        .nodes
                        .get(&link.dest_node_id)
                        .filter(|n| n.is_active)
                        .map_or(0, |n| n.internal_latency_frames);
                    let src_port_lat = self
                        .nodes
                        .get(&link.source_node_id)
                        .and_then(|n| n.ports.get(&link.source_port_id))
                        .map_or(0, |p| p.latency_max_frames);
                    let dst_port_lat = self
                        .nodes
                        .get(&link.dest_node_id)
                        .and_then(|n| n.ports.get(&link.dest_port_id))
                        .map_or(0, |p| p.latency_max_frames);
                    let candidate = cur
                        .saturating_add(link.extra_latency_frames)
                        .saturating_add(src_port_lat)
                        .saturating_add(dst_port_lat)
                        .saturating_add(dst_lat);
                    let slot = best.entry(link.dest_node_id.clone()).or_insert(0);
                    if candidate > *slot {
                        *slot = candidate;
                    }
                }
            }
        }
        Ok(best.values().copied().max().unwrap_or(0))
    }

    pub fn total_critical_path_latency_us(&self) -> Result<u64, GraphSyncError> {
        if !is_valid_sample_rate(self.sample_rate_hz) {
            return Err(GraphSyncError::InvalidSampleRate(self.sample_rate_hz));
        }
        let frames = self.total_critical_path_latency_frames()?;
        Ok(u64::from(frames).saturating_mul(1_000_000) / u64::from(self.sample_rate_hz))
    }

    pub fn effective_graph_quantum_frames(
        &self,
        policy: &QuantumPolicy,
    ) -> Result<u32, GraphSyncError> {
        policy.validate()?;
        if self.sample_rate_hz != policy.sample_rate_hz {
            return Err(GraphSyncError::SampleRateMismatch {
                graph_hz: self.sample_rate_hz,
                policy_hz: policy.sample_rate_hz,
            });
        }
        let mut target = self.active_quantum_frames.max(policy.min_quantum_frames);
        for node in self.nodes.values() {
            if node.is_active
                && let Some(hint) = node.quantum_hint_frames
            {
                target = target.max(hint);
            }
        }
        target = target.min(policy.max_quantum_frames);
        policy.nearest_allowed_quantum(target)
    }

    pub fn has_physical_io_pair(&self) -> bool {
        let mut has_in = false;
        let mut has_out = false;
        for node in self.nodes.values() {
            if !node.is_active {
                continue;
            }
            if node.role == GraphNodeRole::HardwareInput {
                has_in = true;
            }
            if node.role == GraphNodeRole::HardwareOutput {
                has_out = true;
            }
        }
        has_in && has_out
    }

    pub fn active_node_count(&self) -> usize {
        self.nodes.values().filter(|n| n.is_active).count()
    }

    pub fn digest_fnv1a64(&self) -> u64 {
        let mut hash: u64 = 0xcbf29ce484222325;
        fnv_mix_u32(&mut hash, self.sample_rate_hz);
        fnv_mix_u32(&mut hash, self.active_quantum_frames);
        fnv_mix_u8(&mut hash, self.backend as u8);
        fnv_mix_u8(&mut hash, self.clock_mode as u8);
        for (node_id, node) in &self.nodes {
            fnv_mix_bytes(&mut hash, node_id.as_bytes());
            fnv_mix_u8(&mut hash, node.role as u8);
            fnv_mix_u32(&mut hash, node.internal_latency_frames);
            fnv_mix_u8(&mut hash, u8::from(node.is_active));
            fnv_mix_u32(&mut hash, node.quantum_hint_frames.unwrap_or(0));
            for (port_id, port) in &node.ports {
                fnv_mix_bytes(&mut hash, port_id.as_bytes());
                fnv_mix_u16(&mut hash, port.channel_index);
                fnv_mix_u8(&mut hash, port.format as u8);
                fnv_mix_u32(&mut hash, port.latency_max_frames);
            }
        }
        for (link_id, link) in &self.links {
            fnv_mix_bytes(&mut hash, link_id.as_bytes());
            fnv_mix_bytes(&mut hash, link.source_node_id.as_bytes());
            fnv_mix_bytes(&mut hash, link.source_port_id.as_bytes());
            fnv_mix_bytes(&mut hash, link.dest_node_id.as_bytes());
            fnv_mix_bytes(&mut hash, link.dest_port_id.as_bytes());
            fnv_mix_u32(&mut hash, link.extra_latency_frames);
        }
        hash
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XRunEvent {
    pub sequence_id: u64,
    pub timestamp_ms: u64,
    pub cause: XRunCause,
    pub callback_elapsed_us: u64,
    pub period_budget_us: u64,
    pub missed_frames: u32,
    pub drift_ppm_abs: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XRunWindowStats {
    pub total_xruns: u64,
    pub window_xruns: u32,
    pub consecutive_clean_callbacks: u32,
    pub max_elapsed_us: u64,
    pub avg_elapsed_us: u64,
    pub peak_drift_ppm: u32,
    pub cause_counts: BTreeMap<XRunCause, u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryPolicy {
    pub escalate_xrun_threshold: u32,
    pub escalate_window_ms: u64,
    pub severe_overrun_ratio_permille: u16,
    pub clean_callbacks_to_recover: u32,
    pub cooldown_ms: u64,
    pub max_auto_step_ups: u32,
    pub fade_out_frames: u32,
    pub fade_in_frames: u32,
    pub allow_auto_recovery: bool,
    pub preserve_driver_clock: bool,
}

impl RecoveryPolicy {
    pub fn conservative() -> Self {
        Self {
            escalate_xrun_threshold: 2,
            escalate_window_ms: 5_000,
            severe_overrun_ratio_permille: 1200,
            clean_callbacks_to_recover: 1200,
            cooldown_ms: 1_500,
            max_auto_step_ups: 4,
            fade_out_frames: 256,
            fade_in_frames: 256,
            allow_auto_recovery: true,
            preserve_driver_clock: true,
        }
    }

    pub fn balanced() -> Self {
        Self {
            escalate_xrun_threshold: 3,
            escalate_window_ms: 4_000,
            severe_overrun_ratio_permille: 1350,
            clean_callbacks_to_recover: 600,
            cooldown_ms: 1_000,
            max_auto_step_ups: 3,
            fade_out_frames: 128,
            fade_in_frames: 128,
            allow_auto_recovery: true,
            preserve_driver_clock: true,
        }
    }

    pub fn ultra_low_latency() -> Self {
        Self {
            escalate_xrun_threshold: 4,
            escalate_window_ms: 2_500,
            severe_overrun_ratio_permille: 1500,
            clean_callbacks_to_recover: 300,
            cooldown_ms: 600,
            max_auto_step_ups: 2,
            fade_out_frames: 64,
            fade_in_frames: 64,
            allow_auto_recovery: false,
            preserve_driver_clock: true,
        }
    }

    pub fn validate(&self) -> Result<(), GraphSyncError> {
        if self.escalate_xrun_threshold == 0 {
            return Err(GraphSyncError::InvalidRecoveryThreshold(
                self.escalate_xrun_threshold,
            ));
        }
        if self.clean_callbacks_to_recover == 0 {
            return Err(GraphSyncError::InvalidRecoveryThreshold(
                self.clean_callbacks_to_recover,
            ));
        }
        if self.cooldown_ms > 60_000 {
            return Err(GraphSyncError::InvalidCooldownMs(self.cooldown_ms));
        }
        if !(16..=4096).contains(&self.fade_out_frames) {
            return Err(GraphSyncError::InvalidFadeFrames(self.fade_out_frames));
        }
        if !(16..=4096).contains(&self.fade_in_frames) {
            return Err(GraphSyncError::InvalidFadeFrames(self.fade_in_frames));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryTransition {
    pub from_stage: DegradationStage,
    pub to_stage: DegradationStage,
    pub from_quantum_frames: u32,
    pub to_quantum_frames: u32,
    pub timestamp_ms: u64,
    pub actions: Vec<RecoveryAction>,
    pub reason_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphSyncStateMachine {
    policy: QuantumPolicy,
    recovery_policy: RecoveryPolicy,
    stage: DegradationStage,
    active_quantum_frames: u32,
    last_transition_ms: u64,
    step_up_count: u32,
    consecutive_clean_callbacks: u32,
    xrun_history: VecDeque<XRunEvent>,
    cause_totals: BTreeMap<XRunCause, u32>,
    total_xruns: u64,
    max_elapsed_us: u64,
    sum_elapsed_us: u128,
    sample_count: u64,
    peak_drift_ppm: u32,
    transition_log: Vec<RecoveryTransition>,
}

impl GraphSyncStateMachine {
    pub fn new(
        policy: QuantumPolicy,
        recovery_policy: RecoveryPolicy,
    ) -> Result<Self, GraphSyncError> {
        policy.validate()?;
        recovery_policy.validate()?;
        let active_quantum_frames = policy.preferred_quantum_frames;
        Ok(Self {
            policy,
            recovery_policy,
            stage: DegradationStage::Nominal,
            active_quantum_frames,
            last_transition_ms: 0,
            step_up_count: 0,
            consecutive_clean_callbacks: 0,
            xrun_history: VecDeque::new(),
            cause_totals: BTreeMap::new(),
            total_xruns: 0,
            max_elapsed_us: 0,
            sum_elapsed_us: 0,
            sample_count: 0,
            peak_drift_ppm: 0,
            transition_log: Vec::new(),
        })
    }

    pub fn stage(&self) -> DegradationStage {
        self.stage
    }

    pub fn active_quantum_frames(&self) -> u32 {
        self.active_quantum_frames
    }

    pub fn policy(&self) -> &QuantumPolicy {
        &self.policy
    }

    pub fn recovery_policy(&self) -> &RecoveryPolicy {
        &self.recovery_policy
    }

    pub fn transition_log(&self) -> &[RecoveryTransition] {
        &self.transition_log
    }

    pub fn sync_with_topology(
        &mut self,
        topology: &mut AudioGraphTopology,
        timestamp_ms: u64,
    ) -> Result<Vec<RecoveryAction>, GraphSyncError> {
        topology.validate()?;
        let effective = topology.effective_graph_quantum_frames(&self.policy)?;
        let target = effective.max(self.active_quantum_frames);
        let mut actions = Vec::new();
        if topology.active_quantum_frames != target {
            topology.active_quantum_frames = target;
            actions.push(RecoveryAction::ForceQuantumFrames(target));
        }
        if self.active_quantum_frames != target {
            let from_q = self.active_quantum_frames;
            self.active_quantum_frames = target;
            self.last_transition_ms = timestamp_ms;
            self.transition_log.push(RecoveryTransition {
                from_stage: self.stage,
                to_stage: self.stage,
                from_quantum_frames: from_q,
                to_quantum_frames: target,
                timestamp_ms,
                actions: vec![RecoveryAction::ForceQuantumFrames(target)],
                reason_zh: format!("根据音频图拓扑同步量子帧数：{from_q} -> {target}"),
            });
        }
        if actions.is_empty() {
            actions.push(RecoveryAction::KeepNominal);
        }
        Ok(actions)
    }

    pub fn record_clean_callback(
        &mut self,
        elapsed_us: u64,
        drift_ppm_abs: u32,
        timestamp_ms: u64,
    ) -> Result<Option<RecoveryTransition>, GraphSyncError> {
        self.max_elapsed_us = self.max_elapsed_us.max(elapsed_us);
        self.sum_elapsed_us = self.sum_elapsed_us.saturating_add(u128::from(elapsed_us));
        self.sample_count = self.sample_count.saturating_add(1);
        self.peak_drift_ppm = self.peak_drift_ppm.max(drift_ppm_abs);
        self.consecutive_clean_callbacks = self.consecutive_clean_callbacks.saturating_add(1);
        self.prune_window(timestamp_ms);

        if !self.recovery_policy.allow_auto_recovery {
            return Ok(None);
        }
        if self.stage == DegradationStage::Nominal
            && self.active_quantum_frames == self.policy.preferred_quantum_frames
        {
            return Ok(None);
        }
        if self.consecutive_clean_callbacks < self.recovery_policy.clean_callbacks_to_recover {
            return Ok(None);
        }
        if timestamp_ms.saturating_sub(self.last_transition_ms) < self.recovery_policy.cooldown_ms {
            return Ok(None);
        }

        let from_stage = self.stage;
        let from_q = self.active_quantum_frames;
        let to_stage = from_stage.prev_sharper();
        let to_q = if to_stage == DegradationStage::Nominal
            && from_q > self.policy.preferred_quantum_frames
        {
            self.policy
                .step_down_quantum(from_q)
                .map_or(self.policy.preferred_quantum_frames, |q| {
                    q.max(self.policy.preferred_quantum_frames)
                })
        } else {
            from_q
        };

        self.stage = to_stage;
        self.active_quantum_frames = to_q;
        self.last_transition_ms = timestamp_ms;
        self.consecutive_clean_callbacks = 0;
        if to_q < from_q {
            self.step_up_count = self.step_up_count.saturating_sub(1);
        }

        let mut actions = Vec::new();
        if to_q != from_q {
            actions.push(RecoveryAction::ForceQuantumFrames(to_q));
        }
        if to_stage == DegradationStage::Nominal && actions.is_empty() {
            actions.push(RecoveryAction::KeepNominal);
        } else if from_stage == DegradationStage::GraphSuspend {
            actions.push(RecoveryAction::RebuildGraphLinks);
        }

        let transition = RecoveryTransition {
            from_stage,
            to_stage,
            from_quantum_frames: from_q,
            to_quantum_frames: to_q,
            timestamp_ms,
            actions,
            reason_zh: format!(
                "连续无 XRun 回调达标，从「{}」渐进恢复至「{}」",
                from_stage.label_zh(),
                to_stage.label_zh()
            ),
        };
        self.transition_log.push(transition.clone());
        Ok(Some(transition))
    }

    pub fn record_xrun(
        &mut self,
        event: XRunEvent,
    ) -> Result<Option<RecoveryTransition>, GraphSyncError> {
        let now_ms = event.timestamp_ms;
        self.total_xruns = self.total_xruns.saturating_add(1);
        self.consecutive_clean_callbacks = 0;
        self.max_elapsed_us = self.max_elapsed_us.max(event.callback_elapsed_us);
        self.sum_elapsed_us = self
            .sum_elapsed_us
            .saturating_add(u128::from(event.callback_elapsed_us));
        self.sample_count = self.sample_count.saturating_add(1);
        self.peak_drift_ppm = self.peak_drift_ppm.max(event.drift_ppm_abs);
        let counter = self.cause_totals.entry(event.cause).or_insert(0);
        *counter = counter.saturating_add(1);

        let is_severe = event.period_budget_us > 0
            && u128::from(event.callback_elapsed_us).saturating_mul(1000)
                >= u128::from(event.period_budget_us).saturating_mul(u128::from(
                    self.recovery_policy.severe_overrun_ratio_permille,
                ));
        let is_clock_drift_fault = event.drift_ppm_abs > self.policy.max_drift_ppm;

        self.xrun_history.push_back(event.clone());
        self.prune_window(now_ms);

        let in_window = self.xrun_history.len() as u32;
        let should_escalate = is_severe
            || is_clock_drift_fault
            || in_window >= self.recovery_policy.escalate_xrun_threshold;
        if !should_escalate {
            return Ok(None);
        }
        if !is_severe
            && !is_clock_drift_fault
            && self.last_transition_ms > 0
            && now_ms.saturating_sub(self.last_transition_ms) < self.recovery_policy.cooldown_ms
        {
            return Ok(None);
        }

        let from_stage = self.stage;
        let from_q = self.active_quantum_frames;
        let mut to_stage = from_stage.next_safer();
        let mut to_q = from_q;

        if self.step_up_count < self.recovery_policy.max_auto_step_ups
            && let Some(next_q) = self.policy.step_up_quantum(from_q)
        {
            to_q = next_q;
            self.step_up_count = self.step_up_count.saturating_add(1);
            if from_stage == DegradationStage::Nominal {
                to_stage = DegradationStage::QuantumStepUp;
            }
        }

        self.stage = to_stage;
        self.active_quantum_frames = to_q;
        self.last_transition_ms = now_ms;

        let mut actions = Vec::new();
        if to_q != from_q {
            actions.push(RecoveryAction::ForceQuantumFrames(to_q));
        }
        match to_stage {
            DegradationStage::Nominal => actions.push(RecoveryAction::KeepNominal),
            DegradationStage::QuantumStepUp => {}
            DegradationStage::NonEssentialBypass => {
                actions.push(RecoveryAction::BypassAuxiliaryBuses);
            }
            DegradationStage::OversamplingReduced => {
                actions.push(RecoveryAction::BypassAuxiliaryBuses);
                actions.push(RecoveryAction::CapOversamplingFactor(1));
            }
            DegradationStage::SafeMuteHold => {
                actions.push(RecoveryAction::EngageSoftMuteFade(
                    self.recovery_policy.fade_out_frames,
                ));
            }
            DegradationStage::GraphSuspend => {
                actions.push(RecoveryAction::EngageSoftMuteFade(
                    self.recovery_policy.fade_out_frames,
                ));
                actions.push(RecoveryAction::RebuildGraphLinks);
            }
        }
        if is_clock_drift_fault && !self.recovery_policy.preserve_driver_clock {
            actions.push(RecoveryAction::ResetTransportClock);
        }
        if actions.is_empty() {
            actions.push(RecoveryAction::RebuildGraphLinks);
        }

        let reason_zh = if is_clock_drift_fault {
            format!(
                "检测到时钟漂移 {} ppm 超出上限 {} ppm（{}），升级至「{}」",
                event.drift_ppm_abs,
                self.policy.max_drift_ppm,
                event.cause.label_zh(),
                to_stage.label_zh()
            )
        } else if is_severe {
            format!(
                "检测到严重回调超时（{} us / {} us，{}），紧急升级至「{}」",
                event.callback_elapsed_us,
                event.period_budget_us,
                event.cause.label_zh(),
                to_stage.label_zh()
            )
        } else {
            format!(
                "窗口内累计 {in_window} 次 XRun 达到阈值（{}），升级至「{}」",
                event.cause.label_zh(),
                to_stage.label_zh()
            )
        };

        let transition = RecoveryTransition {
            from_stage,
            to_stage,
            from_quantum_frames: from_q,
            to_quantum_frames: to_q,
            timestamp_ms: now_ms,
            actions,
            reason_zh,
        };
        self.transition_log.push(transition.clone());
        Ok(Some(transition))
    }

    pub fn reset_to_nominal(&mut self, timestamp_ms: u64) -> RecoveryTransition {
        let from_stage = self.stage;
        let from_q = self.active_quantum_frames;
        self.stage = DegradationStage::Nominal;
        self.active_quantum_frames = self.policy.preferred_quantum_frames;
        self.step_up_count = 0;
        self.consecutive_clean_callbacks = 0;
        self.last_transition_ms = timestamp_ms;
        self.xrun_history.clear();
        let transition = RecoveryTransition {
            from_stage,
            to_stage: DegradationStage::Nominal,
            from_quantum_frames: from_q,
            to_quantum_frames: self.active_quantum_frames,
            timestamp_ms,
            actions: vec![
                RecoveryAction::ForceQuantumFrames(self.active_quantum_frames),
                RecoveryAction::KeepNominal,
            ],
            reason_zh: "手动重置至标称低延迟运行状态".to_string(),
        };
        self.transition_log.push(transition.clone());
        transition
    }

    pub fn snapshot_stats(&self, now_ms: u64) -> XRunWindowStats {
        let cutoff = now_ms.saturating_sub(self.recovery_policy.escalate_window_ms);
        let window_xruns = self
            .xrun_history
            .iter()
            .filter(|ev| ev.timestamp_ms >= cutoff)
            .count() as u32;
        let avg_elapsed_us = if self.sample_count > 0 {
            (self.sum_elapsed_us / u128::from(self.sample_count)) as u64
        } else {
            0
        };
        XRunWindowStats {
            total_xruns: self.total_xruns,
            window_xruns,
            consecutive_clean_callbacks: self.consecutive_clean_callbacks,
            max_elapsed_us: self.max_elapsed_us,
            avg_elapsed_us,
            peak_drift_ppm: self.peak_drift_ppm,
            cause_counts: self.cause_totals.clone(),
        }
    }

    pub fn recommended_actions(&self) -> Vec<RecoveryAction> {
        match self.stage {
            DegradationStage::Nominal => vec![RecoveryAction::KeepNominal],
            DegradationStage::QuantumStepUp => {
                vec![RecoveryAction::ForceQuantumFrames(
                    self.active_quantum_frames,
                )]
            }
            DegradationStage::NonEssentialBypass => vec![
                RecoveryAction::ForceQuantumFrames(self.active_quantum_frames),
                RecoveryAction::BypassAuxiliaryBuses,
            ],
            DegradationStage::OversamplingReduced => vec![
                RecoveryAction::ForceQuantumFrames(self.active_quantum_frames),
                RecoveryAction::BypassAuxiliaryBuses,
                RecoveryAction::CapOversamplingFactor(1),
            ],
            DegradationStage::SafeMuteHold => vec![RecoveryAction::EngageSoftMuteFade(
                self.recovery_policy.fade_out_frames,
            )],
            DegradationStage::GraphSuspend => vec![
                RecoveryAction::EngageSoftMuteFade(self.recovery_policy.fade_out_frames),
                RecoveryAction::RebuildGraphLinks,
            ],
        }
    }

    pub fn export_report_zh(&self, now_ms: u64) -> String {
        let stats = self.snapshot_stats(now_ms);
        format!(
            "当前阶段：{} | 量子帧数：{} | 累计 XRun：{} | 窗口 XRun：{} | 最大耗时：{} us | 峰值漂移：{} ppm",
            self.stage.label_zh(),
            self.active_quantum_frames,
            stats.total_xruns,
            stats.window_xruns,
            stats.max_elapsed_us,
            stats.peak_drift_ppm
        )
    }

    fn prune_window(&mut self, now_ms: u64) {
        let cutoff = now_ms.saturating_sub(self.recovery_policy.escalate_window_ms);
        while let Some(front) = self.xrun_history.front() {
            if front.timestamp_ms < cutoff {
                self.xrun_history.pop_front();
            } else {
                break;
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncComplianceSummary {
    pub is_compliant: bool,
    pub issues_zh: Vec<String>,
    pub effective_quantum_frames: u32,
    pub critical_path_latency_us: u64,
    pub period_budget_us: u64,
    pub headroom_us: i64,
    pub stage: DegradationStage,
    pub topology_digest: u64,
}

pub fn audit_graph_sync(
    topology: &AudioGraphTopology,
    state_machine: &GraphSyncStateMachine,
    now_ms: u64,
) -> Result<SyncComplianceSummary, GraphSyncError> {
    topology.validate()?;
    let policy = state_machine.policy();
    let effective_quantum_frames = topology.effective_graph_quantum_frames(policy)?;
    let critical_path_latency_us = topology.total_critical_path_latency_us()?;
    let period_budget_us = policy.deadline_us(effective_quantum_frames)?;
    let stats = state_machine.snapshot_stats(now_ms);
    let mut issues_zh = Vec::new();

    if !topology.has_physical_io_pair() {
        issues_zh.push("音频图缺少完整的物理输入与物理输出节点对".to_string());
    }
    if topology.active_quantum_frames != effective_quantum_frames {
        issues_zh.push(format!(
            "当前活动量子帧数 {} 与图协商有效量子帧数 {} 不一致",
            topology.active_quantum_frames, effective_quantum_frames
        ));
    }
    if state_machine.stage().severity_rank() >= DegradationStage::SafeMuteHold.severity_rank() {
        issues_zh.push(format!(
            "状态机处于严重降级阶段：{}",
            state_machine.stage().label_zh()
        ));
    }
    if stats.peak_drift_ppm > policy.max_drift_ppm {
        issues_zh.push(format!(
            "峰值时钟漂移 {} ppm 超过策略上限 {} ppm",
            stats.peak_drift_ppm, policy.max_drift_ppm
        ));
    }

    let headroom_us = (period_budget_us as i64).saturating_sub(stats.max_elapsed_us as i64);
    if headroom_us < 0 {
        issues_zh.push(format!(
            "最大回调耗时 {} us 超出截止时间预算 {} us",
            stats.max_elapsed_us, period_budget_us
        ));
    }

    Ok(SyncComplianceSummary {
        is_compliant: issues_zh.is_empty(),
        issues_zh,
        effective_quantum_frames,
        critical_path_latency_us,
        period_budget_us,
        headroom_us,
        stage: state_machine.stage(),
        topology_digest: topology.digest_fnv1a64(),
    })
}

fn is_valid_sample_rate(hz: u32) -> bool {
    matches!(
        hz,
        44_100 | 48_000 | 88_200 | 96_000 | 176_400 | 192_000 | 352_800 | 384_000
    )
}

fn is_valid_quantum(frames: u32) -> bool {
    (16..=8192).contains(&frames) && frames.is_power_of_two()
}

fn fnv_mix_bytes(hash: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(0x100000001b3);
    }
}

fn fnv_mix_u8(hash: &mut u64, value: u8) {
    fnv_mix_bytes(hash, &[value]);
}

fn fnv_mix_u16(hash: &mut u64, value: u16) {
    fnv_mix_bytes(hash, &value.to_le_bytes());
}

fn fnv_mix_u32(hash: &mut u64, value: u32) {
    fnv_mix_bytes(hash, &value.to_le_bytes());
}

#[cfg(test)]
mod tests;

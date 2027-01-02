use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::f64::consts::FRAC_PI_2;
use std::fmt;

const MAX_GRAPH_NODES: usize = 4096;
const MAX_PLUGINS_PER_NODE: usize = 256;
const MAX_SAMPLE_RATE_HZ: u32 = 768_000;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SINGLE_PLUGIN_LATENCY: u32 = 1_048_576;
const MAX_TOTAL_PDC_LATENCY: u32 = 4_194_304;
const MAX_CROSSFADE_SAMPLES: u32 = 96_000;
const MIN_CROSSFADE_SAMPLES: u32 = 4;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x100000001b3;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct NodeId(pub u64);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct SlotId(pub u64);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct EdgeId(pub u64);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct TransitionId(pub u64);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum NodeKind {
    AudioTrack,
    InstrumentTrack,
    GroupBus,
    AuxSendBus,
    MasterBus,
}

impl NodeKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AudioTrack => "音频轨道",
            Self::InstrumentTrack => "乐器轨道",
            Self::GroupBus => "编组总线",
            Self::AuxSendBus => "辅助发送总线",
            Self::MasterBus => "主输出总线",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum BypassMode {
    Active,
    SoftBypassKeepLatency,
    HardBypassZeroLatency,
    OfflineFrozen,
}

impl BypassMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Active => "启用处理",
            Self::SoftBypassKeepLatency => "软旁路（保持延迟对齐）",
            Self::HardBypassZeroLatency => "硬旁路（归零延迟）",
            Self::OfflineFrozen => "离线冻结",
        }
    }

    pub fn contributes_latency(self) -> bool {
        matches!(self, Self::Active | Self::SoftBypassKeepLatency)
    }

    pub fn processes_wet_audio(self) -> bool {
        matches!(self, Self::Active)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum TapPoint {
    PreFx,
    PreFader,
    PostFader,
    Sidechain,
}

impl TapPoint {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::PreFx => "效果器前取点",
            Self::PreFader => "推子前取点",
            Self::PostFader => "推子后取点",
            Self::Sidechain => "侧链键控取点",
        }
    }

    pub fn includes_insert_chain(self) -> bool {
        !matches!(self, Self::PreFx)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum CrossfadeCurve {
    Linear,
    EqualPowerCosine,
    EqualPowerSqrt,
    SCurveSmoothstep,
}

impl CrossfadeCurve {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Linear => "线性交叉淡变",
            Self::EqualPowerCosine => "等功率余弦淡变",
            Self::EqualPowerSqrt => "等功率平方根淡变",
            Self::SCurveSmoothstep => "S 型平滑淡变",
        }
    }

    pub fn eval_gains(self, progress: f64) -> (f64, f64) {
        let t = if !progress.is_finite() {
            0.0
        } else {
            progress.clamp(0.0, 1.0)
        };
        match self {
            Self::Linear => (1.0 - t, t),
            Self::EqualPowerCosine => {
                let angle = t * FRAC_PI_2;
                (angle.cos(), angle.sin())
            }
            Self::EqualPowerSqrt => ((1.0 - t).sqrt(), t.sqrt()),
            Self::SCurveSmoothstep => {
                let s = t * t * (3.0 - 2.0 * t);
                (1.0 - s, s)
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum DelayRetimeStrategy {
    NoRetimeNeeded,
    InstantDryWetCrossfade,
    DualDelayLineCrossfade,
    FractionalSlewRetime,
    ZeroCrossingAlignedSwitch,
    TransportPauseDeferred,
}

impl DelayRetimeStrategy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::NoRetimeNeeded => "无需重定时",
            Self::InstantDryWetCrossfade => "等延迟干湿交叉淡变",
            Self::DualDelayLineCrossfade => "双抽头延迟线无爆音交叉淡变",
            Self::FractionalSlewRetime => "微幅延迟平滑斜坡过渡",
            Self::ZeroCrossingAlignedSwitch => "过零点对齐切换",
            Self::TransportPauseDeferred => "延后至走带停止边界重定时",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum TransitionSeverity {
    NoOp,
    LocalDryWetOnly,
    LocalDelayRetime,
    GraphWideRetime,
    DeferredByBudget,
}

impl TransitionSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::NoOp => "无变化",
            Self::LocalDryWetOnly => "仅局部干湿切换（延迟不变）",
            Self::LocalDelayRetime => "局部延迟线重定时",
            Self::GraphWideRetime => "全图并行总线延迟重定时",
            Self::DeferredByBudget => "超出实时预算已延后重定时",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum PhaseHazardKind {
    ParallelBusSkew,
    SidechainKeySkew,
    MasterLatencyJump,
    PolarityMismatch,
    TailTruncationRisk,
}

impl PhaseHazardKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ParallelBusSkew => "并行合流总线相位偏斜风险",
            Self::SidechainKeySkew => "侧链键控信号时间偏斜风险",
            Self::MasterLatencyJump => "主输出总延迟跳变风险",
            Self::PolarityMismatch => "极性反转引发相位抵消风险",
            Self::TailTruncationRisk => "效果尾音截断爆音风险",
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum PdcBypassDiffError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidLatencyBudget {
        budget_samples: u32,
    },
    InvalidCrossfadeDuration {
        samples: u32,
    },
    InvalidSlewParameters {
        max_slew_samples: u32,
        max_slew_ratio_ppm: u32,
    },
    InvalidNodeName {
        node_id: NodeId,
    },
    DuplicateNodeId {
        node_id: NodeId,
    },
    NodeNotFound {
        node_id: NodeId,
    },
    NodeLimitExceeded {
        limit: usize,
    },
    DuplicateSlotId {
        slot_id: SlotId,
    },
    SlotNotFound {
        slot_id: SlotId,
    },
    SlotLimitExceeded {
        node_id: NodeId,
        limit: usize,
    },
    PluginLatencyOutOfRange {
        slot_id: SlotId,
        latency_samples: u32,
    },
    DuplicateEdgeId {
        edge_id: EdgeId,
    },
    SelfLoopEdge {
        node_id: NodeId,
    },
    EdgeEndpointNotFound {
        edge_id: EdgeId,
        missing_node_id: NodeId,
    },
    RoutingCycleDetected {
        cycle_nodes: Vec<NodeId>,
    },
    EmptyToggleBatch,
    DuplicateToggleTarget {
        slot_id: SlotId,
    },
    SoftBypassUnsupported {
        slot_id: SlotId,
    },
    TotalLatencyOverflow {
        node_id: NodeId,
        computed_samples: u64,
    },
    BudgetExceeded {
        required_samples: u32,
        budget_samples: u32,
    },
    BufferLengthMismatch {
        left_len: usize,
        right_len: usize,
    },
    EmptyAudioBuffer,
    InvalidDelayLineCapacity {
        capacity: usize,
    },
    NonFiniteAudioSample {
        index: usize,
    },
    SnapshotNotFound {
        transition_id: TransitionId,
    },
    SnapshotChecksumMismatch {
        expected: u64,
        actual: u64,
    },
}

impl PdcBypassDiffError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => format!(
                "采样率无效：{} Hz，必须在 {} Hz 至 {} Hz 之间",
                sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ
            ),
            Self::InvalidLatencyBudget { budget_samples } => format!(
                "延迟补偿预算无效：{} 采样，必须不超过 {} 采样",
                budget_samples, MAX_TOTAL_PDC_LATENCY
            ),
            Self::InvalidCrossfadeDuration { samples } => format!(
                "交叉淡变时长无效：{} 采样，必须在 {} 至 {} 采样之间",
                samples, MIN_CROSSFADE_SAMPLES, MAX_CROSSFADE_SAMPLES
            ),
            Self::InvalidSlewParameters {
                max_slew_samples,
                max_slew_ratio_ppm,
            } => format!(
                "微幅斜坡参数无效：最大斜坡 {} 采样，最大速率 {} ppm（均需为正且速率不超过 50000 ppm）",
                max_slew_samples, max_slew_ratio_ppm
            ),
            Self::InvalidNodeName { node_id } => {
                format!("节点 {:?} 的名称不能为空或仅含空白字符", node_id)
            }
            Self::DuplicateNodeId { node_id } => format!("混音图中存在重复节点编号：{:?}", node_id),
            Self::NodeNotFound { node_id } => format!("混音图中未找到指定节点：{:?}", node_id),
            Self::NodeLimitExceeded { limit } => {
                format!("混音图节点数量超出上限：最多允许 {} 个节点", limit)
            }
            Self::DuplicateSlotId { slot_id } => format!("存在重复插件插槽编号：{:?}", slot_id),
            Self::SlotNotFound { slot_id } => format!("混音图中未找到指定插件插槽：{:?}", slot_id),
            Self::SlotLimitExceeded { node_id, limit } => format!(
                "节点 {:?} 的插件插槽数量超出上限：最多允许 {} 个插槽",
                node_id, limit
            ),
            Self::PluginLatencyOutOfRange {
                slot_id,
                latency_samples,
            } => format!(
                "插件插槽 {:?} 报告的延迟 {} 采样超出单插件上限 {} 采样",
                slot_id, latency_samples, MAX_SINGLE_PLUGIN_LATENCY
            ),
            Self::DuplicateEdgeId { edge_id } => {
                format!("混音图中存在重复路由边编号：{:?}", edge_id)
            }
            Self::SelfLoopEdge { node_id } => {
                format!("禁止节点 {:?} 创建指向自身的反馈路由环路", node_id)
            }
            Self::EdgeEndpointNotFound {
                edge_id,
                missing_node_id,
            } => format!(
                "路由边 {:?} 引用的端点节点 {:?} 不存在",
                edge_id, missing_node_id
            ),
            Self::RoutingCycleDetected { cycle_nodes } => {
                format!("检测到混音路由反馈环路，涉及节点：{:?}", cycle_nodes)
            }
            Self::EmptyToggleBatch => String::from("旁路切换请求批次不能为空"),
            Self::DuplicateToggleTarget { slot_id } => {
                format!("同一批次内对插件插槽 {:?} 存在重复的旁路切换请求", slot_id)
            }
            Self::SoftBypassUnsupported { slot_id } => {
                format!("插件插槽 {:?} 不支持内部干声延迟线软旁路模式", slot_id)
            }
            Self::TotalLatencyOverflow {
                node_id,
                computed_samples,
            } => format!(
                "节点 {:?} 累计延迟 {} 采样超出最大延迟补偿上限 {} 采样",
                node_id, computed_samples, MAX_TOTAL_PDC_LATENCY
            ),
            Self::BudgetExceeded {
                required_samples,
                budget_samples,
            } => format!(
                "所需延迟补偿 {} 采样超出配置的预算上限 {} 采样",
                required_samples, budget_samples
            ),
            Self::BufferLengthMismatch {
                left_len,
                right_len,
            } => format!(
                "输入音频缓冲区长度不一致：基准通道 {} 采样，对比通道 {} 采样",
                left_len, right_len
            ),
            Self::EmptyAudioBuffer => String::from("输入音频缓冲区不能为空"),
            Self::InvalidDelayLineCapacity { capacity } => {
                format!("延迟线环形缓冲容量无效：{} 采样，必须至少为 1", capacity)
            }
            Self::NonFiniteAudioSample { index } => {
                format!(
                    "音频缓冲区第 {} 个采样包含非有限数值（NaN 或无穷大）",
                    index
                )
            }
            Self::SnapshotNotFound { transition_id } => {
                format!("未找到编号为 {:?} 的旁路切换回滚快照", transition_id)
            }
            Self::SnapshotChecksumMismatch { expected, actual } => format!(
                "快照校验和不匹配：期望 {:#018x}，实际 {:#018x}，疑似数据损坏",
                expected, actual
            ),
        }
    }
}

impl fmt::Display for PdcBypassDiffError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl std::error::Error for PdcBypassDiffError {}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PluginSlotSpec {
    pub slot_id: SlotId,
    pub plugin_name: String,
    pub reported_latency_samples: u32,
    pub bypass_mode: BypassMode,
    pub supports_internal_dry_delay: bool,
    pub tail_samples: u32,
    pub phase_invert: bool,
}

impl PluginSlotSpec {
    pub fn effective_latency_samples(&self) -> u32 {
        if self.bypass_mode.contributes_latency() {
            self.reported_latency_samples
        } else {
            0
        }
    }

    pub fn validate(&self) -> Result<(), PdcBypassDiffError> {
        if self.reported_latency_samples > MAX_SINGLE_PLUGIN_LATENCY {
            return Err(PdcBypassDiffError::PluginLatencyOutOfRange {
                slot_id: self.slot_id,
                latency_samples: self.reported_latency_samples,
            });
        }
        if matches!(self.bypass_mode, BypassMode::SoftBypassKeepLatency)
            && !self.supports_internal_dry_delay
        {
            return Err(PdcBypassDiffError::SoftBypassUnsupported {
                slot_id: self.slot_id,
            });
        }
        Ok(())
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct BusNodeSpec {
    pub node_id: NodeId,
    pub name: String,
    pub kind: NodeKind,
    pub slots: Vec<PluginSlotSpec>,
    pub hardware_io_latency_samples: u32,
    pub manual_offset_samples: i32,
}

impl BusNodeSpec {
    pub fn insert_chain_latency(&self) -> Result<u32, PdcBypassDiffError> {
        let mut total: u64 = 0;
        for slot in &self.slots {
            total += u64::from(slot.effective_latency_samples());
            if total > u64::from(MAX_TOTAL_PDC_LATENCY) {
                return Err(PdcBypassDiffError::TotalLatencyOverflow {
                    node_id: self.node_id,
                    computed_samples: total,
                });
            }
        }
        Ok(total as u32)
    }

    pub fn validate(&self) -> Result<(), PdcBypassDiffError> {
        if self.name.trim().is_empty() {
            return Err(PdcBypassDiffError::InvalidNodeName {
                node_id: self.node_id,
            });
        }
        if self.slots.len() > MAX_PLUGINS_PER_NODE {
            return Err(PdcBypassDiffError::SlotLimitExceeded {
                node_id: self.node_id,
                limit: MAX_PLUGINS_PER_NODE,
            });
        }
        for slot in &self.slots {
            slot.validate()?;
        }
        let _ = self.insert_chain_latency()?;
        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct RoutingEdgeSpec {
    pub edge_id: EdgeId,
    pub from_node: NodeId,
    pub to_node: NodeId,
    pub tap_point: TapPoint,
    pub extra_send_latency_samples: u32,
    pub invert_polarity: bool,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PdcGraph {
    pub sample_rate_hz: u32,
    pub max_latency_budget_samples: u32,
    pub nodes: BTreeMap<NodeId, BusNodeSpec>,
    pub edges: BTreeMap<EdgeId, RoutingEdgeSpec>,
}

impl PdcGraph {
    pub fn new(
        sample_rate_hz: u32,
        max_latency_budget_samples: u32,
    ) -> Result<Self, PdcBypassDiffError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
            return Err(PdcBypassDiffError::InvalidSampleRate { sample_rate_hz });
        }
        if max_latency_budget_samples > MAX_TOTAL_PDC_LATENCY {
            return Err(PdcBypassDiffError::InvalidLatencyBudget {
                budget_samples: max_latency_budget_samples,
            });
        }
        Ok(Self {
            sample_rate_hz,
            max_latency_budget_samples,
            nodes: BTreeMap::new(),
            edges: BTreeMap::new(),
        })
    }

    pub fn add_node(&mut self, node: BusNodeSpec) -> Result<(), PdcBypassDiffError> {
        if self.nodes.len() >= MAX_GRAPH_NODES {
            return Err(PdcBypassDiffError::NodeLimitExceeded {
                limit: MAX_GRAPH_NODES,
            });
        }
        if self.nodes.contains_key(&node.node_id) {
            return Err(PdcBypassDiffError::DuplicateNodeId {
                node_id: node.node_id,
            });
        }
        node.validate()?;
        let existing_slots = self.collect_all_slot_ids();
        let mut local_slots = BTreeSet::new();
        for slot in &node.slots {
            if existing_slots.contains(&slot.slot_id) || !local_slots.insert(slot.slot_id) {
                return Err(PdcBypassDiffError::DuplicateSlotId {
                    slot_id: slot.slot_id,
                });
            }
        }
        self.nodes.insert(node.node_id, node);
        Ok(())
    }

    pub fn add_edge(&mut self, edge: RoutingEdgeSpec) -> Result<(), PdcBypassDiffError> {
        if self.edges.contains_key(&edge.edge_id) {
            return Err(PdcBypassDiffError::DuplicateEdgeId {
                edge_id: edge.edge_id,
            });
        }
        if edge.from_node == edge.to_node {
            return Err(PdcBypassDiffError::SelfLoopEdge {
                node_id: edge.from_node,
            });
        }
        if !self.nodes.contains_key(&edge.from_node) {
            return Err(PdcBypassDiffError::EdgeEndpointNotFound {
                edge_id: edge.edge_id,
                missing_node_id: edge.from_node,
            });
        }
        if !self.nodes.contains_key(&edge.to_node) {
            return Err(PdcBypassDiffError::EdgeEndpointNotFound {
                edge_id: edge.edge_id,
                missing_node_id: edge.to_node,
            });
        }
        self.edges.insert(edge.edge_id, edge);
        if let Err(err) = self.topological_order() {
            self.edges.remove(&edge.edge_id);
            return Err(err);
        }
        Ok(())
    }

    pub fn find_slot(&self, slot_id: SlotId) -> Option<(NodeId, &PluginSlotSpec)> {
        for (node_id, node) in &self.nodes {
            for slot in &node.slots {
                if slot.slot_id == slot_id {
                    return Some((*node_id, slot));
                }
            }
        }
        None
    }

    pub fn find_slot_mut(&mut self, slot_id: SlotId) -> Option<(NodeId, &mut PluginSlotSpec)> {
        for (node_id, node) in &mut self.nodes {
            for slot in &mut node.slots {
                if slot.slot_id == slot_id {
                    return Some((*node_id, slot));
                }
            }
        }
        None
    }

    fn collect_all_slot_ids(&self) -> BTreeSet<SlotId> {
        let mut set = BTreeSet::new();
        for node in self.nodes.values() {
            for slot in &node.slots {
                set.insert(slot.slot_id);
            }
        }
        set
    }

    pub fn topological_order(&self) -> Result<Vec<NodeId>, PdcBypassDiffError> {
        let mut indegree: BTreeMap<NodeId, usize> = BTreeMap::new();
        let mut outgoing: BTreeMap<NodeId, Vec<NodeId>> = BTreeMap::new();
        for &node_id in self.nodes.keys() {
            indegree.insert(node_id, 0);
            outgoing.insert(node_id, Vec::new());
        }
        for edge in self.edges.values() {
            if let Some(deg) = indegree.get_mut(&edge.to_node) {
                *deg += 1;
            }
            if let Some(list) = outgoing.get_mut(&edge.from_node) {
                list.push(edge.to_node);
            }
        }
        for list in outgoing.values_mut() {
            list.sort();
        }
        let mut ready = BTreeSet::new();
        for (&node_id, &deg) in &indegree {
            if deg == 0 {
                ready.insert(node_id);
            }
        }
        let mut order = Vec::with_capacity(self.nodes.len());
        while let Some(current) = ready.pop_first() {
            order.push(current);
            if let Some(neighbors) = outgoing.get(&current) {
                for &next in neighbors {
                    if let Some(deg) = indegree.get_mut(&next) {
                        *deg -= 1;
                        if *deg == 0 {
                            ready.insert(next);
                        }
                    }
                }
            }
        }
        if order.len() != self.nodes.len() {
            let mut cycle_nodes = Vec::new();
            for (&node_id, &deg) in &indegree {
                if deg > 0 {
                    cycle_nodes.push(node_id);
                }
            }
            return Err(PdcBypassDiffError::RoutingCycleDetected { cycle_nodes });
        }
        Ok(order)
    }

    pub fn solve_pdc(&self) -> Result<PdcSolution, PdcBypassDiffError> {
        let topo = self.topological_order()?;
        let mut incoming_by_node: BTreeMap<NodeId, Vec<&RoutingEdgeSpec>> = BTreeMap::new();
        for &node_id in self.nodes.keys() {
            incoming_by_node.insert(node_id, Vec::new());
        }
        for edge in self.edges.values() {
            if let Some(list) = incoming_by_node.get_mut(&edge.to_node) {
                list.push(edge);
            }
        }

        let mut node_timings: BTreeMap<NodeId, NodePdcTiming> = BTreeMap::new();
        let mut edge_compensations: BTreeMap<EdgeId, EdgeCompensation> = BTreeMap::new();

        for &node_id in &topo {
            let Some(node) = self.nodes.get(&node_id) else {
                return Err(PdcBypassDiffError::NodeNotFound { node_id });
            };
            let incoming = incoming_by_node
                .get(&node_id)
                .map(|v| v.as_slice())
                .unwrap_or(&[]);

            let mut max_arrival: u64 = 0;
            let mut arrivals: Vec<(EdgeId, u64)> = Vec::with_capacity(incoming.len());

            for edge in incoming {
                let Some(src_timing) = node_timings.get(&edge.from_node) else {
                    return Err(PdcBypassDiffError::NodeNotFound {
                        node_id: edge.from_node,
                    });
                };
                let tap_latency = if edge.tap_point.includes_insert_chain() {
                    u64::from(src_timing.output_latency_samples)
                } else {
                    u64::from(src_timing.aligned_input_latency_samples)
                };
                let arrival = tap_latency + u64::from(edge.extra_send_latency_samples);
                if arrival > max_arrival {
                    max_arrival = arrival;
                }
                arrivals.push((edge.edge_id, arrival));
            }

            if max_arrival > u64::from(MAX_TOTAL_PDC_LATENCY) {
                return Err(PdcBypassDiffError::TotalLatencyOverflow {
                    node_id,
                    computed_samples: max_arrival,
                });
            }

            for (edge_id, arrival) in arrivals {
                let comp_delay = max_arrival.saturating_sub(arrival);
                if comp_delay > u64::from(self.max_latency_budget_samples) {
                    return Err(PdcBypassDiffError::BudgetExceeded {
                        required_samples: comp_delay as u32,
                        budget_samples: self.max_latency_budget_samples,
                    });
                }
                edge_compensations.insert(
                    edge_id,
                    EdgeCompensation {
                        edge_id,
                        raw_arrival_samples: arrival as u32,
                        target_aligned_samples: max_arrival as u32,
                        compensation_delay_samples: comp_delay as u32,
                    },
                );
            }

            let insert_latency = node.insert_chain_latency()?;
            let raw_output = max_arrival
                + u64::from(insert_latency)
                + u64::from(node.hardware_io_latency_samples);
            let adjusted_output = if node.manual_offset_samples >= 0 {
                raw_output + u64::from(node.manual_offset_samples as u32)
            } else {
                raw_output.saturating_sub(u64::from(node.manual_offset_samples.unsigned_abs()))
            };

            if adjusted_output > u64::from(MAX_TOTAL_PDC_LATENCY) {
                return Err(PdcBypassDiffError::TotalLatencyOverflow {
                    node_id,
                    computed_samples: adjusted_output,
                });
            }
            if adjusted_output > u64::from(self.max_latency_budget_samples) {
                return Err(PdcBypassDiffError::BudgetExceeded {
                    required_samples: adjusted_output as u32,
                    budget_samples: self.max_latency_budget_samples,
                });
            }

            node_timings.insert(
                node_id,
                NodePdcTiming {
                    node_id,
                    aligned_input_latency_samples: max_arrival as u32,
                    insert_chain_latency_samples: insert_latency,
                    hardware_io_latency_samples: node.hardware_io_latency_samples,
                    output_latency_samples: adjusted_output as u32,
                    terminal_compensation_samples: 0,
                },
            );
        }

        let mut nodes_with_outgoing = BTreeSet::new();
        for edge in self.edges.values() {
            nodes_with_outgoing.insert(edge.from_node);
        }
        let mut global_max_latency: u32 = 0;
        for (&node_id, timing) in &node_timings {
            if !nodes_with_outgoing.contains(&node_id)
                && timing.output_latency_samples > global_max_latency
            {
                global_max_latency = timing.output_latency_samples;
            }
        }
        for (&node_id, timing) in &mut node_timings {
            if !nodes_with_outgoing.contains(&node_id) {
                timing.terminal_compensation_samples =
                    global_max_latency.saturating_sub(timing.output_latency_samples);
            }
        }

        let fingerprint = compute_solution_fingerprint(
            self.sample_rate_hz,
            global_max_latency,
            &node_timings,
            &edge_compensations,
        );

        Ok(PdcSolution {
            sample_rate_hz: self.sample_rate_hz,
            global_max_latency_samples: global_max_latency,
            topological_order: topo,
            node_timings,
            edge_compensations,
            fingerprint,
        })
    }

    pub fn fingerprint(&self) -> u64 {
        let mut hash = FNV1A_OFFSET_BASIS;
        fnv_u32(&mut hash, self.sample_rate_hz);
        fnv_u32(&mut hash, self.max_latency_budget_samples);
        for (node_id, node) in &self.nodes {
            fnv_u64(&mut hash, node_id.0);
            fnv_bytes(&mut hash, node.name.as_bytes());
            fnv_u32(&mut hash, node.hardware_io_latency_samples);
            fnv_i32(&mut hash, node.manual_offset_samples);
            for slot in &node.slots {
                fnv_u64(&mut hash, slot.slot_id.0);
                fnv_u32(&mut hash, slot.reported_latency_samples);
                fnv_u8(&mut hash, bypass_mode_code(slot.bypass_mode));
                fnv_u8(&mut hash, u8::from(slot.supports_internal_dry_delay));
                fnv_u32(&mut hash, slot.tail_samples);
                fnv_u8(&mut hash, u8::from(slot.phase_invert));
            }
        }
        for (edge_id, edge) in &self.edges {
            fnv_u64(&mut hash, edge_id.0);
            fnv_u64(&mut hash, edge.from_node.0);
            fnv_u64(&mut hash, edge.to_node.0);
            fnv_u8(&mut hash, tap_point_code(edge.tap_point));
            fnv_u32(&mut hash, edge.extra_send_latency_samples);
            fnv_u8(&mut hash, u8::from(edge.invert_polarity));
        }
        hash
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct NodePdcTiming {
    pub node_id: NodeId,
    pub aligned_input_latency_samples: u32,
    pub insert_chain_latency_samples: u32,
    pub hardware_io_latency_samples: u32,
    pub output_latency_samples: u32,
    pub terminal_compensation_samples: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct EdgeCompensation {
    pub edge_id: EdgeId,
    pub raw_arrival_samples: u32,
    pub target_aligned_samples: u32,
    pub compensation_delay_samples: u32,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PdcSolution {
    pub sample_rate_hz: u32,
    pub global_max_latency_samples: u32,
    pub topological_order: Vec<NodeId>,
    pub node_timings: BTreeMap<NodeId, NodePdcTiming>,
    pub edge_compensations: BTreeMap<EdgeId, EdgeCompensation>,
    pub fingerprint: u64,
}

impl PdcSolution {
    pub fn global_latency_ms(&self) -> f64 {
        f64::from(self.global_max_latency_samples) * 1000.0 / f64::from(self.sample_rate_hz)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct BypassToggleRequest {
    pub slot_id: SlotId,
    pub target_mode: BypassMode,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SlotBypassDiff {
    pub slot_id: SlotId,
    pub node_id: NodeId,
    pub before_mode: BypassMode,
    pub after_mode: BypassMode,
    pub before_effective_latency: u32,
    pub after_effective_latency: u32,
    pub latency_delta_samples: i64,
    pub tail_samples: u32,
    pub polarity_flipped: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct NodeLatencyDiff {
    pub node_id: NodeId,
    pub before_insert_latency: u32,
    pub after_insert_latency: u32,
    pub before_output_latency: u32,
    pub after_output_latency: u32,
    pub output_latency_delta_samples: i64,
    pub before_terminal_comp: u32,
    pub after_terminal_comp: u32,
    pub terminal_comp_delta_samples: i64,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct EdgeCompensationDiff {
    pub edge_id: EdgeId,
    pub from_node: NodeId,
    pub to_node: NodeId,
    pub tap_point: TapPoint,
    pub before_comp_delay: u32,
    pub after_comp_delay: u32,
    pub comp_delay_delta_samples: i64,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PhaseSkewHazard {
    pub kind: PhaseHazardKind,
    pub affected_node_id: NodeId,
    pub skew_samples: u32,
    pub description_zh: String,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PdcDiffPlan {
    pub before_fingerprint: u64,
    pub after_fingerprint: u64,
    pub before_global_latency_samples: u32,
    pub after_global_latency_samples: u32,
    pub global_latency_delta_samples: i64,
    pub is_latency_invariant: bool,
    pub severity: TransitionSeverity,
    pub slot_diffs: Vec<SlotBypassDiff>,
    pub node_diffs: BTreeMap<NodeId, NodeLatencyDiff>,
    pub edge_diffs: BTreeMap<EdgeId, EdgeCompensationDiff>,
    pub hazards: Vec<PhaseSkewHazard>,
    pub summary_zh: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ClicklessTransitionPolicy {
    pub crossfade_curve: CrossfadeCurve,
    pub default_crossfade_samples: u32,
    pub max_slew_samples: u32,
    pub max_slew_ratio_ppm: u32,
    pub zero_crossing_window_samples: u32,
    pub realtime_retime_budget_samples: u32,
    pub defer_if_over_realtime_budget: bool,
    pub preserve_tail_on_bypass: bool,
}

impl ClicklessTransitionPolicy {
    pub fn studio_default(sample_rate_hz: u32) -> Result<Self, PdcBypassDiffError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
            return Err(PdcBypassDiffError::InvalidSampleRate { sample_rate_hz });
        }
        let crossfade = ((u64::from(sample_rate_hz) * 5) / 1000).clamp(
            u64::from(MIN_CROSSFADE_SAMPLES),
            u64::from(MAX_CROSSFADE_SAMPLES),
        ) as u32;
        let policy = Self {
            crossfade_curve: CrossfadeCurve::EqualPowerCosine,
            default_crossfade_samples: crossfade,
            max_slew_samples: 32,
            max_slew_ratio_ppm: 5_000,
            zero_crossing_window_samples: 64,
            realtime_retime_budget_samples: 8_192,
            defer_if_over_realtime_budget: false,
            preserve_tail_on_bypass: true,
        };
        policy.validate()?;
        Ok(policy)
    }

    pub fn live_low_glitch(sample_rate_hz: u32) -> Result<Self, PdcBypassDiffError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
            return Err(PdcBypassDiffError::InvalidSampleRate { sample_rate_hz });
        }
        let crossfade = ((u64::from(sample_rate_hz) * 10) / 1000).clamp(
            u64::from(MIN_CROSSFADE_SAMPLES),
            u64::from(MAX_CROSSFADE_SAMPLES),
        ) as u32;
        let policy = Self {
            crossfade_curve: CrossfadeCurve::SCurveSmoothstep,
            default_crossfade_samples: crossfade,
            max_slew_samples: 16,
            max_slew_ratio_ppm: 2_500,
            zero_crossing_window_samples: 128,
            realtime_retime_budget_samples: 2_048,
            defer_if_over_realtime_budget: true,
            preserve_tail_on_bypass: true,
        };
        policy.validate()?;
        Ok(policy)
    }

    pub fn validate(&self) -> Result<(), PdcBypassDiffError> {
        if !(MIN_CROSSFADE_SAMPLES..=MAX_CROSSFADE_SAMPLES)
            .contains(&self.default_crossfade_samples)
        {
            return Err(PdcBypassDiffError::InvalidCrossfadeDuration {
                samples: self.default_crossfade_samples,
            });
        }
        if self.max_slew_ratio_ppm == 0 || self.max_slew_ratio_ppm > 50_000 {
            return Err(PdcBypassDiffError::InvalidSlewParameters {
                max_slew_samples: self.max_slew_samples,
                max_slew_ratio_ppm: self.max_slew_ratio_ppm,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct EdgeRetimeAction {
    pub edge_id: EdgeId,
    pub strategy: DelayRetimeStrategy,
    pub old_delay_samples: u32,
    pub new_delay_samples: u32,
    pub crossfade_start_sample: u64,
    pub crossfade_duration_samples: u32,
    pub slew_duration_samples: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SlotCrossfadeAction {
    pub slot_id: SlotId,
    pub node_id: NodeId,
    pub strategy: DelayRetimeStrategy,
    pub crossfade_start_sample: u64,
    pub crossfade_duration_samples: u32,
    pub tail_drain_samples: u32,
    pub wet_to_dry: bool,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TransitionSchedule {
    pub curve: CrossfadeCurve,
    pub severity: TransitionSeverity,
    pub deferred_to_transport_stop: bool,
    pub pre_roll_samples: u32,
    pub total_transition_samples: u32,
    pub slot_actions: Vec<SlotCrossfadeAction>,
    pub edge_actions: Vec<EdgeRetimeAction>,
    pub schedule_fingerprint: u64,
    pub summary_zh: String,
}

pub fn compute_bypass_diff(
    graph: &PdcGraph,
    requests: &[BypassToggleRequest],
) -> Result<(PdcGraph, PdcDiffPlan), PdcBypassDiffError> {
    if requests.is_empty() {
        return Err(PdcBypassDiffError::EmptyToggleBatch);
    }
    let mut seen_slots = BTreeSet::new();
    for req in requests {
        if !seen_slots.insert(req.slot_id) {
            return Err(PdcBypassDiffError::DuplicateToggleTarget {
                slot_id: req.slot_id,
            });
        }
    }

    let before_solution = graph.solve_pdc()?;
    let mut next_graph = graph.clone();
    let mut slot_diffs = Vec::with_capacity(requests.len());

    for req in requests {
        let Some((node_id, slot)) = next_graph.find_slot_mut(req.slot_id) else {
            return Err(PdcBypassDiffError::SlotNotFound {
                slot_id: req.slot_id,
            });
        };
        if matches!(req.target_mode, BypassMode::SoftBypassKeepLatency)
            && !slot.supports_internal_dry_delay
        {
            return Err(PdcBypassDiffError::SoftBypassUnsupported {
                slot_id: req.slot_id,
            });
        }
        let before_mode = slot.bypass_mode;
        let before_eff = slot.effective_latency_samples();
        let before_wet = before_mode.processes_wet_audio();
        slot.bypass_mode = req.target_mode;
        let after_eff = slot.effective_latency_samples();
        let after_wet = req.target_mode.processes_wet_audio();
        let polarity_flipped = slot.phase_invert && (before_wet != after_wet);

        slot_diffs.push(SlotBypassDiff {
            slot_id: req.slot_id,
            node_id,
            before_mode,
            after_mode: req.target_mode,
            before_effective_latency: before_eff,
            after_effective_latency: after_eff,
            latency_delta_samples: i64::from(after_eff) - i64::from(before_eff),
            tail_samples: slot.tail_samples,
            polarity_flipped,
        });
    }

    let after_solution = next_graph.solve_pdc()?;

    let mut node_diffs = BTreeMap::new();
    for (&node_id, before_t) in &before_solution.node_timings {
        let Some(after_t) = after_solution.node_timings.get(&node_id) else {
            return Err(PdcBypassDiffError::NodeNotFound { node_id });
        };
        let out_delta =
            i64::from(after_t.output_latency_samples) - i64::from(before_t.output_latency_samples);
        let term_delta = i64::from(after_t.terminal_compensation_samples)
            - i64::from(before_t.terminal_compensation_samples);
        if before_t.insert_chain_latency_samples != after_t.insert_chain_latency_samples
            || out_delta != 0
            || term_delta != 0
        {
            node_diffs.insert(
                node_id,
                NodeLatencyDiff {
                    node_id,
                    before_insert_latency: before_t.insert_chain_latency_samples,
                    after_insert_latency: after_t.insert_chain_latency_samples,
                    before_output_latency: before_t.output_latency_samples,
                    after_output_latency: after_t.output_latency_samples,
                    output_latency_delta_samples: out_delta,
                    before_terminal_comp: before_t.terminal_compensation_samples,
                    after_terminal_comp: after_t.terminal_compensation_samples,
                    terminal_comp_delta_samples: term_delta,
                },
            );
        }
    }

    let mut edge_diffs = BTreeMap::new();
    for (&edge_id, edge) in &next_graph.edges {
        let Some(before_c) = before_solution.edge_compensations.get(&edge_id) else {
            continue;
        };
        let Some(after_c) = after_solution.edge_compensations.get(&edge_id) else {
            continue;
        };
        let delta = i64::from(after_c.compensation_delay_samples)
            - i64::from(before_c.compensation_delay_samples);
        if delta != 0 {
            edge_diffs.insert(
                edge_id,
                EdgeCompensationDiff {
                    edge_id,
                    from_node: edge.from_node,
                    to_node: edge.to_node,
                    tap_point: edge.tap_point,
                    before_comp_delay: before_c.compensation_delay_samples,
                    after_comp_delay: after_c.compensation_delay_samples,
                    comp_delay_delta_samples: delta,
                },
            );
        }
    }

    let global_delta = i64::from(after_solution.global_max_latency_samples)
        - i64::from(before_solution.global_max_latency_samples);
    let any_slot_mode_changed = slot_diffs.iter().any(|d| d.before_mode != d.after_mode);
    let any_latency_changed = !node_diffs.is_empty() || !edge_diffs.is_empty() || global_delta != 0;

    let mut hazards = Vec::new();
    for diff in &slot_diffs {
        if diff.polarity_flipped {
            hazards.push(PhaseSkewHazard {
                kind: PhaseHazardKind::PolarityMismatch,
                affected_node_id: diff.node_id,
                skew_samples: 0,
                description_zh: format!(
                    "插槽 {:?} 启用了极性反转，旁路切换时将出现反相交叉淡变，建议缩短或过零对齐淡变窗口",
                    diff.slot_id
                ),
            });
        }
        if diff.before_mode.processes_wet_audio()
            && !diff.after_mode.processes_wet_audio()
            && diff.tail_samples > 0
        {
            hazards.push(PhaseSkewHazard {
                kind: PhaseHazardKind::TailTruncationRisk,
                affected_node_id: diff.node_id,
                skew_samples: diff.tail_samples,
                description_zh: format!(
                    "插槽 {:?} 含 {} 采样残余尾音，旁路切换需平滑淡出避免尾音硬截断爆音",
                    diff.slot_id, diff.tail_samples
                ),
            });
        }
    }
    for edge_diff in edge_diffs.values() {
        let abs_delta = edge_diff.comp_delay_delta_samples.unsigned_abs() as u32;
        if matches!(edge_diff.tap_point, TapPoint::Sidechain) {
            hazards.push(PhaseSkewHazard {
                kind: PhaseHazardKind::SidechainKeySkew,
                affected_node_id: edge_diff.to_node,
                skew_samples: abs_delta,
                description_zh: format!(
                    "侧链路由 {:?} 需重定时 {} 采样以维持键控包络相位对齐",
                    edge_diff.edge_id, abs_delta
                ),
            });
        } else {
            hazards.push(PhaseSkewHazard {
                kind: PhaseHazardKind::ParallelBusSkew,
                affected_node_id: edge_diff.to_node,
                skew_samples: abs_delta,
                description_zh: format!(
                    "并行合流路由 {:?}（至节点 {:?}）补偿延迟变化 {} 采样，直接跳变将产生梳状滤波与爆音",
                    edge_diff.edge_id, edge_diff.to_node, abs_delta
                ),
            });
        }
    }
    if global_delta != 0 {
        let abs_global = global_delta.unsigned_abs() as u32;
        hazards.push(PhaseSkewHazard {
            kind: PhaseHazardKind::MasterLatencyJump,
            affected_node_id: after_solution
                .topological_order
                .last()
                .copied()
                .unwrap_or(NodeId(0)),
            skew_samples: abs_global,
            description_zh: format!(
                "主输出全局延迟变化 {:+} 采样（{} -> {}），需同步重定时总线延迟线",
                global_delta,
                before_solution.global_max_latency_samples,
                after_solution.global_max_latency_samples
            ),
        });
    }

    let severity = if !any_slot_mode_changed {
        TransitionSeverity::NoOp
    } else if !any_latency_changed {
        TransitionSeverity::LocalDryWetOnly
    } else if edge_diffs.is_empty() && global_delta == 0 {
        TransitionSeverity::LocalDelayRetime
    } else {
        TransitionSeverity::GraphWideRetime
    };

    let summary_zh = format!(
        "旁路差分分析完成：涉及 {} 个插槽、{} 个节点延迟变更、{} 条路由补偿重定时，全局延迟变化 {:+} 采样，等级：{}。",
        slot_diffs.len(),
        node_diffs.len(),
        edge_diffs.len(),
        global_delta,
        severity.label_zh()
    );

    let plan = PdcDiffPlan {
        before_fingerprint: before_solution.fingerprint,
        after_fingerprint: after_solution.fingerprint,
        before_global_latency_samples: before_solution.global_max_latency_samples,
        after_global_latency_samples: after_solution.global_max_latency_samples,
        global_latency_delta_samples: global_delta,
        is_latency_invariant: !any_latency_changed,
        severity,
        slot_diffs,
        node_diffs,
        edge_diffs,
        hazards,
        summary_zh,
    };

    Ok((next_graph, plan))
}

pub fn build_clickless_transition_schedule(
    diff: &PdcDiffPlan,
    policy: &ClicklessTransitionPolicy,
    start_sample_position: u64,
) -> Result<TransitionSchedule, PdcBypassDiffError> {
    policy.validate()?;

    let max_edge_delta = diff
        .edge_diffs
        .values()
        .map(|d| d.comp_delay_delta_samples.unsigned_abs() as u32)
        .max()
        .unwrap_or(0);
    let max_global_delta = diff.global_latency_delta_samples.unsigned_abs() as u32;
    let max_retime_jump = max_edge_delta.max(max_global_delta);

    let deferred = policy.defer_if_over_realtime_budget
        && max_retime_jump > policy.realtime_retime_budget_samples;

    let effective_severity = if deferred {
        TransitionSeverity::DeferredByBudget
    } else {
        diff.severity
    };

    let pre_roll_samples = if deferred || matches!(diff.severity, TransitionSeverity::NoOp) {
        0
    } else {
        policy.zero_crossing_window_samples
    };

    let aligned_start = start_sample_position.saturating_add(u64::from(pre_roll_samples));

    let mut slot_actions = Vec::with_capacity(diff.slot_diffs.len());
    let mut max_span: u32 = 0;

    for sd in &diff.slot_diffs {
        let strategy = if sd.before_mode == sd.after_mode {
            DelayRetimeStrategy::NoRetimeNeeded
        } else if deferred {
            DelayRetimeStrategy::TransportPauseDeferred
        } else if sd.latency_delta_samples == 0 {
            if sd.polarity_flipped && policy.zero_crossing_window_samples > 0 {
                DelayRetimeStrategy::ZeroCrossingAlignedSwitch
            } else {
                DelayRetimeStrategy::InstantDryWetCrossfade
            }
        } else {
            let abs_delta = sd.latency_delta_samples.unsigned_abs() as u32;
            if abs_delta <= policy.max_slew_samples {
                DelayRetimeStrategy::FractionalSlewRetime
            } else {
                DelayRetimeStrategy::DualDelayLineCrossfade
            }
        };

        let duration = match strategy {
            DelayRetimeStrategy::NoRetimeNeeded | DelayRetimeStrategy::TransportPauseDeferred => 0,
            _ => policy.default_crossfade_samples,
        };
        let tail_drain = if policy.preserve_tail_on_bypass
            && sd.before_mode.processes_wet_audio()
            && !sd.after_mode.processes_wet_audio()
        {
            sd.tail_samples
        } else {
            0
        };
        let span = pre_roll_samples.saturating_add(duration.max(tail_drain));
        if span > max_span {
            max_span = span;
        }
        slot_actions.push(SlotCrossfadeAction {
            slot_id: sd.slot_id,
            node_id: sd.node_id,
            strategy,
            crossfade_start_sample: aligned_start,
            crossfade_duration_samples: duration,
            tail_drain_samples: tail_drain,
            wet_to_dry: sd.before_mode.processes_wet_audio()
                && !sd.after_mode.processes_wet_audio(),
        });
    }

    let mut edge_actions = Vec::with_capacity(diff.edge_diffs.len());
    for ed in diff.edge_diffs.values() {
        let abs_delta = ed.comp_delay_delta_samples.unsigned_abs() as u32;
        let (strategy, fade_dur, slew_dur) = if deferred {
            (DelayRetimeStrategy::TransportPauseDeferred, 0, 0)
        } else if abs_delta <= policy.max_slew_samples {
            let slew = compute_slew_duration_samples(abs_delta, policy.max_slew_ratio_ppm);
            (DelayRetimeStrategy::FractionalSlewRetime, 0, slew)
        } else {
            (
                DelayRetimeStrategy::DualDelayLineCrossfade,
                policy.default_crossfade_samples,
                0,
            )
        };
        let span = pre_roll_samples.saturating_add(fade_dur.max(slew_dur));
        if span > max_span {
            max_span = span;
        }
        edge_actions.push(EdgeRetimeAction {
            edge_id: ed.edge_id,
            strategy,
            old_delay_samples: ed.before_comp_delay,
            new_delay_samples: ed.after_comp_delay,
            crossfade_start_sample: aligned_start,
            crossfade_duration_samples: fade_dur,
            slew_duration_samples: slew_dur,
        });
    }

    let mut hash = FNV1A_OFFSET_BASIS;
    fnv_u64(&mut hash, diff.before_fingerprint);
    fnv_u64(&mut hash, diff.after_fingerprint);
    fnv_u8(&mut hash, u8::from(deferred));
    fnv_u32(&mut hash, pre_roll_samples);
    fnv_u32(&mut hash, max_span);
    for act in &slot_actions {
        fnv_u64(&mut hash, act.slot_id.0);
        fnv_u32(&mut hash, act.crossfade_duration_samples);
        fnv_u32(&mut hash, act.tail_drain_samples);
    }
    for act in &edge_actions {
        fnv_u64(&mut hash, act.edge_id.0);
        fnv_u32(&mut hash, act.old_delay_samples);
        fnv_u32(&mut hash, act.new_delay_samples);
        fnv_u32(&mut hash, act.crossfade_duration_samples);
        fnv_u32(&mut hash, act.slew_duration_samples);
    }

    let summary_zh = if deferred {
        format!(
            "最大重定时跳变 {} 采样超出实时预算 {} 采样，已安排延后至走带停止边界执行无爆音切换。",
            max_retime_jump, policy.realtime_retime_budget_samples
        )
    } else {
        format!(
            "无爆音相位对齐调度已生成：曲线 {}，前滚 {} 采样，总过渡 {} 采样，含 {} 项插槽淡变与 {} 条延迟线重定时动作。",
            policy.crossfade_curve.label_zh(),
            pre_roll_samples,
            max_span,
            slot_actions.len(),
            edge_actions.len()
        )
    };

    Ok(TransitionSchedule {
        curve: policy.crossfade_curve,
        severity: effective_severity,
        deferred_to_transport_stop: deferred,
        pre_roll_samples,
        total_transition_samples: max_span,
        slot_actions,
        edge_actions,
        schedule_fingerprint: hash,
        summary_zh,
    })
}

fn compute_slew_duration_samples(delta_samples: u32, max_slew_ratio_ppm: u32) -> u32 {
    if delta_samples == 0 {
        return 0;
    }
    let numerator = u64::from(delta_samples) * 1_000_000;
    let denom = u64::from(max_slew_ratio_ppm);
    let ceil_div = numerator.div_ceil(denom);
    ceil_div.clamp(
        u64::from(MIN_CROSSFADE_SAMPLES),
        u64::from(MAX_CROSSFADE_SAMPLES),
    ) as u32
}

#[derive(Clone, Debug)]
pub struct DualTapDelayCrossfader {
    ring: Vec<f64>,
    write_pos: usize,
    active_delay: usize,
    target_delay: usize,
    crossfade_curve: CrossfadeCurve,
    crossfade_len: u32,
    crossfade_elapsed: u32,
    in_transition: bool,
}

impl DualTapDelayCrossfader {
    pub fn new(
        max_delay_samples: usize,
        initial_delay_samples: usize,
        curve: CrossfadeCurve,
    ) -> Result<Self, PdcBypassDiffError> {
        let cap = max_delay_samples.saturating_add(1);
        if cap < 2 || initial_delay_samples > max_delay_samples {
            return Err(PdcBypassDiffError::InvalidDelayLineCapacity {
                capacity: max_delay_samples,
            });
        }
        Ok(Self {
            ring: vec![0.0; cap],
            write_pos: 0,
            active_delay: initial_delay_samples,
            target_delay: initial_delay_samples,
            crossfade_curve: curve,
            crossfade_len: 0,
            crossfade_elapsed: 0,
            in_transition: false,
        })
    }

    pub fn active_delay_samples(&self) -> usize {
        self.active_delay
    }

    pub fn is_in_transition(&self) -> bool {
        self.in_transition
    }

    pub fn begin_retime(
        &mut self,
        new_delay_samples: usize,
        crossfade_samples: u32,
    ) -> Result<(), PdcBypassDiffError> {
        if new_delay_samples >= self.ring.len() {
            return Err(PdcBypassDiffError::InvalidDelayLineCapacity {
                capacity: self.ring.len().saturating_sub(1),
            });
        }
        if !(MIN_CROSSFADE_SAMPLES..=MAX_CROSSFADE_SAMPLES).contains(&crossfade_samples) {
            return Err(PdcBypassDiffError::InvalidCrossfadeDuration {
                samples: crossfade_samples,
            });
        }
        if new_delay_samples == self.active_delay && !self.in_transition {
            return Ok(());
        }
        self.target_delay = new_delay_samples;
        self.crossfade_len = crossfade_samples;
        self.crossfade_elapsed = 0;
        self.in_transition = true;
        Ok(())
    }

    fn read_tap(&self, delay_samples: usize) -> f64 {
        let len = self.ring.len();
        let idx = (self.write_pos + len - delay_samples) % len;
        self.ring[idx]
    }

    pub fn process_sample(&mut self, input: f64) -> f64 {
        let clean = if input.is_finite() { input } else { 0.0 };
        self.ring[self.write_pos] = clean;

        let out = if !self.in_transition {
            self.read_tap(self.active_delay)
        } else {
            let old_val = self.read_tap(self.active_delay);
            let new_val = self.read_tap(self.target_delay);
            let progress = f64::from(self.crossfade_elapsed) / f64::from(self.crossfade_len);
            let (g_old, g_new) = self.crossfade_curve.eval_gains(progress);
            self.crossfade_elapsed += 1;
            if self.crossfade_elapsed >= self.crossfade_len {
                self.active_delay = self.target_delay;
                self.in_transition = false;
            }
            old_val * g_old + new_val * g_new
        };

        self.write_pos = (self.write_pos + 1) % self.ring.len();
        out
    }

    pub fn process_block(&mut self, input: &[f64]) -> Result<Vec<f64>, PdcBypassDiffError> {
        if input.is_empty() {
            return Err(PdcBypassDiffError::EmptyAudioBuffer);
        }
        let mut out = Vec::with_capacity(input.len());
        for (idx, &sample) in input.iter().enumerate() {
            if !sample.is_finite() {
                return Err(PdcBypassDiffError::NonFiniteAudioSample { index: idx });
            }
            out.push(self.process_sample(sample));
        }
        Ok(out)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct ClickAuditMetrics {
    pub max_first_diff: f64,
    pub max_second_diff: f64,
    pub dc_offset_abs: f64,
    pub measured_lag_samples: i64,
    pub click_free_passed: bool,
    pub phase_aligned_passed: bool,
}

pub fn audit_clickless_and_phase(
    reference_signal: &[f64],
    compensated_signal: &[f64],
    max_allowed_second_diff: f64,
) -> Result<ClickAuditMetrics, PdcBypassDiffError> {
    if reference_signal.is_empty() || compensated_signal.is_empty() {
        return Err(PdcBypassDiffError::EmptyAudioBuffer);
    }
    if reference_signal.len() != compensated_signal.len() {
        return Err(PdcBypassDiffError::BufferLengthMismatch {
            left_len: reference_signal.len(),
            right_len: compensated_signal.len(),
        });
    }
    for (idx, &s) in reference_signal.iter().enumerate() {
        if !s.is_finite() {
            return Err(PdcBypassDiffError::NonFiniteAudioSample { index: idx });
        }
    }
    for (idx, &s) in compensated_signal.iter().enumerate() {
        if !s.is_finite() {
            return Err(PdcBypassDiffError::NonFiniteAudioSample { index: idx });
        }
    }

    let mut max_first_diff = 0.0_f64;
    let mut max_second_diff = 0.0_f64;
    let mut sum = 0.0_f64;

    for i in 0..compensated_signal.len() {
        sum += compensated_signal[i];
        if i >= 1 {
            let d1 = (compensated_signal[i] - compensated_signal[i - 1]).abs();
            if d1 > max_first_diff {
                max_first_diff = d1;
            }
        }
        if i >= 2 {
            let d2 = (compensated_signal[i] - 2.0 * compensated_signal[i - 1]
                + compensated_signal[i - 2])
                .abs();
            if d2 > max_second_diff {
                max_second_diff = d2;
            }
        }
    }

    let dc_offset_abs = (sum / compensated_signal.len() as f64).abs();
    let ref_peak = find_peak_index(reference_signal);
    let comp_peak = find_peak_index(compensated_signal);
    let measured_lag_samples = comp_peak as i64 - ref_peak as i64;

    let click_free_passed = max_second_diff <= max_allowed_second_diff;
    let phase_aligned_passed = measured_lag_samples == 0;

    Ok(ClickAuditMetrics {
        max_first_diff,
        max_second_diff,
        dc_offset_abs,
        measured_lag_samples,
        click_free_passed,
        phase_aligned_passed,
    })
}

fn find_peak_index(samples: &[f64]) -> usize {
    let mut best_idx = 0usize;
    let mut best_val = -1.0_f64;
    for (idx, &s) in samples.iter().enumerate() {
        let a = s.abs();
        if a > best_val {
            best_val = a;
            best_idx = idx;
        }
    }
    best_idx
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TransitionRecord {
    pub transition_id: TransitionId,
    pub sample_position: u64,
    pub diff_plan: PdcDiffPlan,
    pub schedule: TransitionSchedule,
    pub rollback_checksum: u64,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PdcAuditReport {
    pub graph_fingerprint: u64,
    pub solution_fingerprint: u64,
    pub node_count: usize,
    pub edge_count: usize,
    pub global_max_latency_samples: u32,
    pub total_transitions_recorded: usize,
    pub latency_invariant_transitions: usize,
    pub graph_wide_retime_transitions: usize,
    pub deferred_transitions: usize,
    pub summary_zh: String,
}

#[derive(Clone, Debug)]
pub struct PdcBypassCoordinator {
    graph: PdcGraph,
    policy: ClicklessTransitionPolicy,
    next_transition_id: u64,
    history: BTreeMap<TransitionId, TransitionRecord>,
    snapshots: BTreeMap<TransitionId, (PdcGraph, u64)>,
    max_history: usize,
    history_order: VecDeque<TransitionId>,
}

impl PdcBypassCoordinator {
    pub fn new(
        graph: PdcGraph,
        policy: ClicklessTransitionPolicy,
        max_history: usize,
    ) -> Result<Self, PdcBypassDiffError> {
        policy.validate()?;
        let _ = graph.solve_pdc()?;
        Ok(Self {
            graph,
            policy,
            next_transition_id: 1,
            history: BTreeMap::new(),
            snapshots: BTreeMap::new(),
            max_history: max_history.max(1),
            history_order: VecDeque::new(),
        })
    }

    pub fn graph(&self) -> &PdcGraph {
        &self.graph
    }

    pub fn policy(&self) -> ClicklessTransitionPolicy {
        self.policy
    }

    pub fn set_policy(
        &mut self,
        policy: ClicklessTransitionPolicy,
    ) -> Result<(), PdcBypassDiffError> {
        policy.validate()?;
        self.policy = policy;
        Ok(())
    }

    pub fn preview_toggle(
        &self,
        requests: &[BypassToggleRequest],
        sample_position: u64,
    ) -> Result<(PdcDiffPlan, TransitionSchedule), PdcBypassDiffError> {
        let (_next_graph, diff) = compute_bypass_diff(&self.graph, requests)?;
        let schedule = build_clickless_transition_schedule(&diff, &self.policy, sample_position)?;
        Ok((diff, schedule))
    }

    pub fn apply_toggle(
        &mut self,
        requests: &[BypassToggleRequest],
        sample_position: u64,
    ) -> Result<TransitionRecord, PdcBypassDiffError> {
        let (next_graph, diff) = compute_bypass_diff(&self.graph, requests)?;
        let schedule = build_clickless_transition_schedule(&diff, &self.policy, sample_position)?;
        let transition_id = TransitionId(self.next_transition_id);
        self.next_transition_id += 1;

        let rollback_checksum = self.graph.fingerprint();
        self.snapshots
            .insert(transition_id, (self.graph.clone(), rollback_checksum));
        self.graph = next_graph;

        let record = TransitionRecord {
            transition_id,
            sample_position,
            diff_plan: diff,
            schedule,
            rollback_checksum,
        };
        self.history.insert(transition_id, record.clone());
        self.history_order.push_back(transition_id);

        while self.history_order.len() > self.max_history {
            if let Some(evicted) = self.history_order.pop_front() {
                self.history.remove(&evicted);
                self.snapshots.remove(&evicted);
            }
        }

        Ok(record)
    }

    pub fn rollback_to(
        &mut self,
        transition_id: TransitionId,
    ) -> Result<PdcSolution, PdcBypassDiffError> {
        let Some((snap, expected_checksum)) = self.snapshots.get(&transition_id) else {
            return Err(PdcBypassDiffError::SnapshotNotFound { transition_id });
        };
        let actual_checksum = snap.fingerprint();
        if actual_checksum != *expected_checksum {
            return Err(PdcBypassDiffError::SnapshotChecksumMismatch {
                expected: *expected_checksum,
                actual: actual_checksum,
            });
        }
        let restored = snap.clone();
        let solution = restored.solve_pdc()?;
        self.graph = restored;
        Ok(solution)
    }

    pub fn history(&self) -> &BTreeMap<TransitionId, TransitionRecord> {
        &self.history
    }

    pub fn audit_report(&self) -> Result<PdcAuditReport, PdcBypassDiffError> {
        let sol = self.graph.solve_pdc()?;
        let mut invariant_count = 0usize;
        let mut graph_wide_count = 0usize;
        let mut deferred_count = 0usize;
        for rec in self.history.values() {
            if rec.diff_plan.is_latency_invariant {
                invariant_count += 1;
            }
            if matches!(rec.schedule.severity, TransitionSeverity::GraphWideRetime) {
                graph_wide_count += 1;
            }
            if rec.schedule.deferred_to_transport_stop {
                deferred_count += 1;
            }
        }
        let summary_zh = format!(
            "PDC 旁路协调器审计：节点 {} 个、路由 {} 条、全局最大延迟 {} 采样（{:.2} ms）；已记录 {} 次切换（延迟不变 {} 次、全图重定时 {} 次、延后执行 {} 次）。",
            self.graph.nodes.len(),
            self.graph.edges.len(),
            sol.global_max_latency_samples,
            sol.global_latency_ms(),
            self.history.len(),
            invariant_count,
            graph_wide_count,
            deferred_count
        );
        Ok(PdcAuditReport {
            graph_fingerprint: self.graph.fingerprint(),
            solution_fingerprint: sol.fingerprint,
            node_count: self.graph.nodes.len(),
            edge_count: self.graph.edges.len(),
            global_max_latency_samples: sol.global_max_latency_samples,
            total_transitions_recorded: self.history.len(),
            latency_invariant_transitions: invariant_count,
            graph_wide_retime_transitions: graph_wide_count,
            deferred_transitions: deferred_count,
            summary_zh,
        })
    }
}

fn compute_solution_fingerprint(
    sample_rate_hz: u32,
    global_max_latency: u32,
    node_timings: &BTreeMap<NodeId, NodePdcTiming>,
    edge_compensations: &BTreeMap<EdgeId, EdgeCompensation>,
) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    fnv_u32(&mut hash, sample_rate_hz);
    fnv_u32(&mut hash, global_max_latency);
    for (node_id, t) in node_timings {
        fnv_u64(&mut hash, node_id.0);
        fnv_u32(&mut hash, t.aligned_input_latency_samples);
        fnv_u32(&mut hash, t.insert_chain_latency_samples);
        fnv_u32(&mut hash, t.output_latency_samples);
        fnv_u32(&mut hash, t.terminal_compensation_samples);
    }
    for (edge_id, c) in edge_compensations {
        fnv_u64(&mut hash, edge_id.0);
        fnv_u32(&mut hash, c.raw_arrival_samples);
        fnv_u32(&mut hash, c.target_aligned_samples);
        fnv_u32(&mut hash, c.compensation_delay_samples);
    }
    hash
}

fn bypass_mode_code(mode: BypassMode) -> u8 {
    match mode {
        BypassMode::Active => 1,
        BypassMode::SoftBypassKeepLatency => 2,
        BypassMode::HardBypassZeroLatency => 3,
        BypassMode::OfflineFrozen => 4,
    }
}

fn tap_point_code(tap: TapPoint) -> u8 {
    match tap {
        TapPoint::PreFx => 1,
        TapPoint::PreFader => 2,
        TapPoint::PostFader => 3,
        TapPoint::Sidechain => 4,
    }
}

fn fnv_u8(hash: &mut u64, byte: u8) {
    *hash ^= u64::from(byte);
    *hash = hash.wrapping_mul(FNV1A_PRIME);
}

fn fnv_u32(hash: &mut u64, value: u32) {
    for b in value.to_le_bytes() {
        fnv_u8(hash, b);
    }
}

fn fnv_i32(hash: &mut u64, value: i32) {
    for b in value.to_le_bytes() {
        fnv_u8(hash, b);
    }
}

fn fnv_u64(hash: &mut u64, value: u64) {
    for b in value.to_le_bytes() {
        fnv_u8(hash, b);
    }
}

fn fnv_bytes(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        fnv_u8(hash, b);
    }
}

#[cfg(test)]
mod tests;

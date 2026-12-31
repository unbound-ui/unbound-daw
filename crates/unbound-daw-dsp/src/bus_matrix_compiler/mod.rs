use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::FRAC_PI_2;
use std::fmt;

#[cfg(test)]
mod tests;

pub const MAX_BUS_NODES: usize = 64;
pub const MAX_ROUTING_EDGES: usize = 256;
pub const MAX_LAYERS: usize = MAX_BUS_NODES;
pub const MAX_CHANNELS: u16 = 64;
pub const MIN_SEND_GAIN_DB: f64 = -96.0;
pub const MAX_SEND_GAIN_DB: f64 = 24.0;
pub const MIN_PAN: f64 = -1.0;
pub const MAX_PAN: f64 = 1.0;
pub const DEFAULT_MAX_PDC_SAMPLES: u32 = 192_000;
const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_64_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum BusNodeKind {
    #[default]
    Track,
    SubGroup,
    AuxFx,
    Sidechain,
    Master,
}

impl BusNodeKind {
    pub const ALL: [Self; 5] = [
        Self::Track,
        Self::SubGroup,
        Self::AuxFx,
        Self::Sidechain,
        Self::Master,
    ];

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Track => "轨道",
            Self::SubGroup => "编组总线",
            Self::AuxFx => "效果辅助总线",
            Self::Sidechain => "侧链总线",
            Self::Master => "主输出总线",
        }
    }

    const fn tag_byte(self) -> u8 {
        match self {
            Self::Track => 1,
            Self::SubGroup => 2,
            Self::AuxFx => 3,
            Self::Sidechain => 4,
            Self::Master => 5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum TapPoint {
    PreFader,
    #[default]
    PostFader,
    PostFx,
}

impl TapPoint {
    pub const ALL: [Self; 3] = [Self::PreFader, Self::PostFader, Self::PostFx];

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::PreFader => "推子前",
            Self::PostFader => "推子后",
            Self::PostFx => "效果器后",
        }
    }

    const fn tag_byte(self) -> u8 {
        match self {
            Self::PreFader => 1,
            Self::PostFader => 2,
            Self::PostFx => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum EdgeRouteKind {
    #[default]
    MainRoute,
    PreFaderSend,
    PostFaderSend,
    SidechainKey,
}

impl EdgeRouteKind {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::MainRoute => "主路由",
            Self::PreFaderSend => "推子前发送",
            Self::PostFaderSend => "推子后发送",
            Self::SidechainKey => "侧链触发",
        }
    }

    const fn tag_byte(self) -> u8 {
        match self {
            Self::MainRoute => 1,
            Self::PreFaderSend => 2,
            Self::PostFaderSend => 3,
            Self::SidechainKey => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NodeSpec {
    pub id: u64,
    pub kind: BusNodeKind,
    pub channels: u16,
    pub pre_fader_latency_samples: u32,
    pub post_fader_latency_samples: u32,
    pub muted: bool,
    pub solo: bool,
    pub solo_safe: bool,
}

impl NodeSpec {
    pub const fn new(id: u64, kind: BusNodeKind, channels: u16, latency_samples: u32) -> Self {
        Self {
            id,
            kind,
            channels,
            pre_fader_latency_samples: 0,
            post_fader_latency_samples: latency_samples,
            muted: false,
            solo: false,
            solo_safe: false,
        }
    }

    pub const fn with_split_latency(
        id: u64,
        kind: BusNodeKind,
        channels: u16,
        pre_fader_latency_samples: u32,
        post_fader_latency_samples: u32,
    ) -> Self {
        Self {
            id,
            kind,
            channels,
            pre_fader_latency_samples,
            post_fader_latency_samples,
            muted: false,
            solo: false,
            solo_safe: false,
        }
    }

    pub fn total_latency_samples(&self) -> Result<u32, CompileError> {
        self.pre_fader_latency_samples
            .checked_add(self.post_fader_latency_samples)
            .ok_or(CompileError::LatencyOverflow { node_id: self.id })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EdgeSpec {
    pub id: u64,
    pub source: u64,
    pub target: u64,
    pub gain_db: f64,
    pub pan: f64,
    pub tap_point: TapPoint,
    pub phase_invert: bool,
    pub enabled: bool,
}

impl EdgeSpec {
    pub const fn new(
        id: u64,
        source: u64,
        target: u64,
        gain_db: f64,
        pan: f64,
        tap_point: TapPoint,
    ) -> Self {
        Self {
            id,
            source,
            target,
            gain_db,
            pan,
            tap_point,
            phase_invert: false,
            enabled: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CompilerConfig {
    pub max_pdc_samples: u32,
    pub allow_master_out: bool,
}

impl Default for CompilerConfig {
    fn default() -> Self {
        Self {
            max_pdc_samples: DEFAULT_MAX_PDC_SAMPLES,
            allow_master_out: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CompiledNodeSlot {
    pub node_id: u64,
    pub slot_index: u16,
    pub layer_index: u16,
    pub kind: BusNodeKind,
    pub channels: u16,
    pub input_arrival_latency_samples: u32,
    pub pre_fader_latency_samples: u32,
    pub post_fader_latency_samples: u32,
    pub output_latency_samples: u32,
    pub muted: bool,
    pub solo_active: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CompiledEdgeOp {
    pub edge_id: u64,
    pub source_node_id: u64,
    pub target_node_id: u64,
    pub source_slot: u16,
    pub target_slot: u16,
    pub route_kind: EdgeRouteKind,
    pub tap_point: TapPoint,
    pub gain_linear: f64,
    pub left_gain: f64,
    pub right_gain: f64,
    pub pan: f64,
    pub phase_invert: bool,
    pub source_latency_samples: u32,
    pub target_arrival_latency_samples: u32,
    pub compensation_samples: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CompiledLayer {
    pub start: u16,
    pub len: u16,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompiledRoutingPlan {
    nodes: [CompiledNodeSlot; MAX_BUS_NODES],
    node_count: usize,
    edges: [CompiledEdgeOp; MAX_ROUTING_EDGES],
    edge_count: usize,
    layers: [CompiledLayer; MAX_LAYERS],
    layer_count: usize,
    pub total_latency_samples: u32,
    pub max_edge_compensation_samples: u32,
    pub digest_fnv1a64: u64,
}

impl CompiledRoutingPlan {
    pub fn nodes(&self) -> &[CompiledNodeSlot] {
        &self.nodes[..self.node_count]
    }

    pub fn edges(&self) -> &[CompiledEdgeOp] {
        &self.edges[..self.edge_count]
    }

    pub fn layers(&self) -> &[CompiledLayer] {
        &self.layers[..self.layer_count]
    }

    pub fn layer_nodes(&self, layer_index: usize) -> Option<&[CompiledNodeSlot]> {
        let layer = self.layers.get(layer_index)?;
        if layer_index >= self.layer_count {
            return None;
        }
        let start = usize::from(layer.start);
        let end = start.checked_add(usize::from(layer.len))?;
        if end > self.node_count {
            return None;
        }
        Some(&self.nodes[start..end])
    }

    pub fn node_by_id(&self, node_id: u64) -> Option<&CompiledNodeSlot> {
        self.nodes().iter().find(|slot| slot.node_id == node_id)
    }

    pub fn edge_by_id(&self, edge_id: u64) -> Option<&CompiledEdgeOp> {
        self.edges().iter().find(|edge| edge.edge_id == edge_id)
    }

    pub fn cumulative_latency_map(&self) -> BTreeMap<u64, u32> {
        let mut map = BTreeMap::new();
        for slot in self.nodes() {
            map.insert(slot.node_id, slot.output_latency_samples);
        }
        map
    }

    pub fn compensation_delay_map(&self) -> BTreeMap<u64, u32> {
        let mut map = BTreeMap::new();
        for edge in self.edges() {
            map.insert(edge.edge_id, edge.compensation_samples);
        }
        map
    }

    pub fn digest_hex(&self) -> String {
        format!("{:016x}", self.digest_fnv1a64)
    }

    pub fn verify_digest(&self) -> bool {
        compute_plan_digest(
            self.nodes(),
            self.edges(),
            self.layers(),
            self.total_latency_samples,
            self.max_edge_compensation_samples,
        ) == self.digest_fnv1a64
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum CompileError {
    NodeLimitExceeded {
        count: usize,
        limit: usize,
    },
    EdgeLimitExceeded {
        count: usize,
        limit: usize,
    },
    DuplicateNodeId {
        node_id: u64,
    },
    DuplicateEdgeId {
        edge_id: u64,
    },
    UnknownSourceNode {
        edge_id: u64,
        node_id: u64,
    },
    UnknownTargetNode {
        edge_id: u64,
        node_id: u64,
    },
    InvalidChannelCount {
        node_id: u64,
        channels: u16,
    },
    MasterCannotRouteOut {
        edge_id: u64,
        node_id: u64,
    },
    SelfLoop {
        edge_id: u64,
        node_id: u64,
    },
    DuplicateRoute {
        source: u64,
        target: u64,
        tap_point: &'static str,
    },
    FeedbackCycleDetected {
        remaining_nodes: usize,
    },
    NonFiniteGain {
        edge_id: u64,
    },
    GainOutOfRange {
        edge_id: u64,
        gain_db: f64,
    },
    NonFinitePan {
        edge_id: u64,
    },
    PanOutOfRange {
        edge_id: u64,
        pan: f64,
    },
    LatencyOverflow {
        node_id: u64,
    },
    PdcLimitExceeded {
        edge_id: u64,
        required: u32,
        limit: u32,
    },
    InternalSlotOverflow,
}

impl fmt::Display for CompileError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NodeLimitExceeded { count, limit } => {
                write!(formatter, "总线节点数量 {} 超出定长上限 {}", count, limit)
            }
            Self::EdgeLimitExceeded { count, limit } => {
                write!(formatter, "路由连接数量 {} 超出定长上限 {}", count, limit)
            }
            Self::DuplicateNodeId { node_id } => {
                write!(formatter, "总线节点编号 {} 重复，无法编译", node_id)
            }
            Self::DuplicateEdgeId { edge_id } => {
                write!(formatter, "路由连接编号 {} 重复，无法编译", edge_id)
            }
            Self::UnknownSourceNode { edge_id, node_id } => {
                write!(
                    formatter,
                    "路由连接 {} 的源节点 {} 不存在",
                    edge_id, node_id
                )
            }
            Self::UnknownTargetNode { edge_id, node_id } => {
                write!(
                    formatter,
                    "路由连接 {} 的目标节点 {} 不存在",
                    edge_id, node_id
                )
            }
            Self::InvalidChannelCount { node_id, channels } => {
                write!(
                    formatter,
                    "总线节点 {} 的通道数 {} 无效，必须在 1 至 {} 之间",
                    node_id, channels, MAX_CHANNELS
                )
            }
            Self::MasterCannotRouteOut { edge_id, node_id } => {
                write!(
                    formatter,
                    "主输出总线 {} 不允许经由连接 {} 向外路由",
                    node_id, edge_id
                )
            }
            Self::SelfLoop { edge_id, node_id } => {
                write!(
                    formatter,
                    "检测到直接反馈自环：连接 {} 将节点 {} 路由到自身",
                    edge_id, node_id
                )
            }
            Self::DuplicateRoute {
                source,
                target,
                tap_point,
            } => {
                write!(
                    formatter,
                    "节点 {} 到 {} 在“{}”抽头位置存在重复路由",
                    source, target, tap_point
                )
            }
            Self::FeedbackCycleDetected { remaining_nodes } => {
                write!(
                    formatter,
                    "检测到多跳反馈环路，共拦截 {} 个未完成拓扑排序的节点",
                    remaining_nodes
                )
            }
            Self::NonFiniteGain { edge_id } => {
                write!(formatter, "路由连接 {} 的增益参数非有限数值", edge_id)
            }
            Self::GainOutOfRange { edge_id, gain_db } => {
                write!(
                    formatter,
                    "路由连接 {} 的增益 {:.2} dB 超出有效范围（{:.0} 至 +{:.0} dB）",
                    edge_id, gain_db, MIN_SEND_GAIN_DB, MAX_SEND_GAIN_DB
                )
            }
            Self::NonFinitePan { edge_id } => {
                write!(formatter, "路由连接 {} 的声像参数非有限数值", edge_id)
            }
            Self::PanOutOfRange { edge_id, pan } => {
                write!(
                    formatter,
                    "路由连接 {} 的声像 {:.2} 超出有效范围（{:.1} 至 +{:.1}）",
                    edge_id, pan, MIN_PAN, MAX_PAN
                )
            }
            Self::LatencyOverflow { node_id } => {
                write!(formatter, "总线节点 {} 的累计延迟发生整数溢出", node_id)
            }
            Self::PdcLimitExceeded {
                edge_id,
                required,
                limit,
            } => {
                write!(
                    formatter,
                    "路由连接 {} 所需前导延迟补偿 {} 采样点超出上限 {}",
                    edge_id, required, limit
                )
            }
            Self::InternalSlotOverflow => {
                write!(formatter, "编译器内部槽位索引超出定长容量")
            }
        }
    }
}

impl std::error::Error for CompileError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BusMatrixCompiler {
    config: CompilerConfig,
}

impl Default for BusMatrixCompiler {
    fn default() -> Self {
        Self::new(CompilerConfig::default())
    }
}

impl BusMatrixCompiler {
    pub const fn new(config: CompilerConfig) -> Self {
        Self { config }
    }

    pub fn with_default_config() -> Self {
        Self::default()
    }

    pub fn config(&self) -> CompilerConfig {
        self.config
    }

    pub fn compile(
        &self,
        nodes: &[NodeSpec],
        edges: &[EdgeSpec],
    ) -> Result<CompiledRoutingPlan, CompileError> {
        if nodes.len() > MAX_BUS_NODES {
            return Err(CompileError::NodeLimitExceeded {
                count: nodes.len(),
                limit: MAX_BUS_NODES,
            });
        }
        if edges.len() > MAX_ROUTING_EDGES {
            return Err(CompileError::EdgeLimitExceeded {
                count: edges.len(),
                limit: MAX_ROUTING_EDGES,
            });
        }

        let mut node_map: BTreeMap<u64, NodeSpec> = BTreeMap::new();
        let mut any_solo = false;
        for node in nodes {
            if !(1..=MAX_CHANNELS).contains(&node.channels) {
                return Err(CompileError::InvalidChannelCount {
                    node_id: node.id,
                    channels: node.channels,
                });
            }
            let _ = node.total_latency_samples()?;
            if node_map.insert(node.id, *node).is_some() {
                return Err(CompileError::DuplicateNodeId { node_id: node.id });
            }
            if node.solo {
                any_solo = true;
            }
        }

        let mut seen_edge_ids: BTreeSet<u64> = BTreeSet::new();
        let mut seen_route_keys: BTreeSet<(u64, u64, TapPoint)> = BTreeSet::new();
        let mut indegree: BTreeMap<u64, usize> = BTreeMap::new();
        let mut outgoing: BTreeMap<u64, BTreeMap<u64, EdgeSpec>> = BTreeMap::new();
        let mut incoming: BTreeMap<u64, BTreeMap<u64, EdgeSpec>> = BTreeMap::new();

        for &node_id in node_map.keys() {
            indegree.insert(node_id, 0);
            outgoing.insert(node_id, BTreeMap::new());
            incoming.insert(node_id, BTreeMap::new());
        }

        for edge in edges {
            if !seen_edge_ids.insert(edge.id) {
                return Err(CompileError::DuplicateEdgeId { edge_id: edge.id });
            }
            validate_edge_params(edge)?;
            let source_node =
                node_map
                    .get(&edge.source)
                    .ok_or(CompileError::UnknownSourceNode {
                        edge_id: edge.id,
                        node_id: edge.source,
                    })?;
            if !node_map.contains_key(&edge.target) {
                return Err(CompileError::UnknownTargetNode {
                    edge_id: edge.id,
                    node_id: edge.target,
                });
            }
            if !self.config.allow_master_out && source_node.kind == BusNodeKind::Master {
                return Err(CompileError::MasterCannotRouteOut {
                    edge_id: edge.id,
                    node_id: edge.source,
                });
            }
            if edge.source == edge.target {
                return Err(CompileError::SelfLoop {
                    edge_id: edge.id,
                    node_id: edge.source,
                });
            }
            if !seen_route_keys.insert((edge.source, edge.target, edge.tap_point)) {
                return Err(CompileError::DuplicateRoute {
                    source: edge.source,
                    target: edge.target,
                    tap_point: edge.tap_point.label_zh(),
                });
            }
            if !edge.enabled {
                continue;
            }
            if let Some(bucket) = outgoing.get_mut(&edge.source) {
                bucket.insert(edge.id, *edge);
            }
            if let Some(bucket) = incoming.get_mut(&edge.target) {
                bucket.insert(edge.id, *edge);
            }
            if let Some(deg) = indegree.get_mut(&edge.target) {
                *deg += 1;
            }
        }

        let mut ready: BTreeSet<u64> = indegree
            .iter()
            .filter_map(|(&id, &deg)| if deg == 0 { Some(id) } else { None })
            .collect();

        let mut compiled_nodes = [CompiledNodeSlot::default(); MAX_BUS_NODES];
        let mut compiled_layers = [CompiledLayer::default(); MAX_LAYERS];
        let mut node_slot_by_id: BTreeMap<u64, u16> = BTreeMap::new();
        let mut node_count: usize = 0;
        let mut layer_count: usize = 0;
        let mut total_latency_samples: u32 = 0;

        while !ready.is_empty() {
            if layer_count >= MAX_LAYERS {
                return Err(CompileError::InternalSlotOverflow);
            }
            let current_layer: Vec<u64> = ready.iter().copied().collect();
            ready.clear();

            let layer_start =
                u16::try_from(node_count).map_err(|_| CompileError::InternalSlotOverflow)?;
            let layer_len = u16::try_from(current_layer.len())
                .map_err(|_| CompileError::InternalSlotOverflow)?;
            let layer_idx_u16 =
                u16::try_from(layer_count).map_err(|_| CompileError::InternalSlotOverflow)?;

            for node_id in &current_layer {
                let spec = node_map
                    .get(node_id)
                    .ok_or(CompileError::UnknownSourceNode {
                        edge_id: 0,
                        node_id: *node_id,
                    })?;
                let slot_idx_u16 =
                    u16::try_from(node_count).map_err(|_| CompileError::InternalSlotOverflow)?;

                let mut arrival_latency: u32 = 0;
                if let Some(in_edges) = incoming.get(node_id) {
                    for edge in in_edges.values() {
                        let src_slot_idx = *node_slot_by_id.get(&edge.source).ok_or(
                            CompileError::UnknownSourceNode {
                                edge_id: edge.id,
                                node_id: edge.source,
                            },
                        )?;
                        let src_slot = compiled_nodes
                            .get(usize::from(src_slot_idx))
                            .ok_or(CompileError::InternalSlotOverflow)?;
                        let src_latency = edge_source_latency(src_slot, edge.tap_point)?;
                        if src_latency > arrival_latency {
                            arrival_latency = src_latency;
                        }
                    }
                }

                let own_total = spec.total_latency_samples()?;
                let output_latency = arrival_latency
                    .checked_add(own_total)
                    .ok_or(CompileError::LatencyOverflow { node_id: *node_id })?;
                if output_latency > total_latency_samples {
                    total_latency_samples = output_latency;
                }

                let solo_active = if any_solo {
                    spec.solo || spec.solo_safe
                } else {
                    true
                };

                let slot = compiled_nodes
                    .get_mut(node_count)
                    .ok_or(CompileError::InternalSlotOverflow)?;
                *slot = CompiledNodeSlot {
                    node_id: spec.id,
                    slot_index: slot_idx_u16,
                    layer_index: layer_idx_u16,
                    kind: spec.kind,
                    channels: spec.channels,
                    input_arrival_latency_samples: arrival_latency,
                    pre_fader_latency_samples: spec.pre_fader_latency_samples,
                    post_fader_latency_samples: spec.post_fader_latency_samples,
                    output_latency_samples: output_latency,
                    muted: spec.muted,
                    solo_active,
                };
                node_slot_by_id.insert(spec.id, slot_idx_u16);
                node_count += 1;
            }

            for node_id in &current_layer {
                if let Some(out_edges) = outgoing.get(node_id) {
                    for edge in out_edges.values() {
                        if let Some(deg) = indegree.get_mut(&edge.target) {
                            *deg = deg.saturating_sub(1);
                            if *deg == 0 {
                                ready.insert(edge.target);
                            }
                        }
                    }
                }
            }

            let layer_entry = compiled_layers
                .get_mut(layer_count)
                .ok_or(CompileError::InternalSlotOverflow)?;
            *layer_entry = CompiledLayer {
                start: layer_start,
                len: layer_len,
            };
            layer_count += 1;
        }

        if node_count < node_map.len() {
            return Err(CompileError::FeedbackCycleDetected {
                remaining_nodes: node_map.len() - node_count,
            });
        }

        let mut compiled_edges = [CompiledEdgeOp::default(); MAX_ROUTING_EDGES];
        let mut edge_count: usize = 0;
        let mut max_edge_compensation_samples: u32 = 0;

        for dst_slot_idx in 0..node_count {
            let dst_node = compiled_nodes[dst_slot_idx];
            if let Some(in_edges) = incoming.get(&dst_node.node_id) {
                for edge in in_edges.values() {
                    let src_slot_idx = *node_slot_by_id.get(&edge.source).ok_or(
                        CompileError::UnknownSourceNode {
                            edge_id: edge.id,
                            node_id: edge.source,
                        },
                    )?;
                    let src_slot = compiled_nodes
                        .get(usize::from(src_slot_idx))
                        .ok_or(CompileError::InternalSlotOverflow)?;
                    let src_latency = edge_source_latency(src_slot, edge.tap_point)?;
                    let target_arrival = dst_node.input_arrival_latency_samples;
                    let compensation = target_arrival.saturating_sub(src_latency);
                    if compensation > self.config.max_pdc_samples {
                        return Err(CompileError::PdcLimitExceeded {
                            edge_id: edge.id,
                            required: compensation,
                            limit: self.config.max_pdc_samples,
                        });
                    }
                    if compensation > max_edge_compensation_samples {
                        max_edge_compensation_samples = compensation;
                    }

                    let gain_linear = db_to_linear(edge.gain_db);
                    let pan_norm = normalize_zero(edge.pan);
                    let (mut left_gain, mut right_gain) = equal_power_pan(gain_linear, pan_norm);
                    if edge.phase_invert {
                        left_gain = normalize_zero(-left_gain);
                        right_gain = normalize_zero(-right_gain);
                    }
                    let route_kind = classify_route_kind(dst_node.kind, edge.tap_point);

                    let edge_slot = compiled_edges
                        .get_mut(edge_count)
                        .ok_or(CompileError::InternalSlotOverflow)?;
                    *edge_slot = CompiledEdgeOp {
                        edge_id: edge.id,
                        source_node_id: edge.source,
                        target_node_id: edge.target,
                        source_slot: src_slot_idx,
                        target_slot: dst_node.slot_index,
                        route_kind,
                        tap_point: edge.tap_point,
                        gain_linear: normalize_zero(gain_linear),
                        left_gain: normalize_zero(left_gain),
                        right_gain: normalize_zero(right_gain),
                        pan: pan_norm,
                        phase_invert: edge.phase_invert,
                        source_latency_samples: src_latency,
                        target_arrival_latency_samples: target_arrival,
                        compensation_samples: compensation,
                    };
                    edge_count += 1;
                }
            }
        }

        let digest_fnv1a64 = compute_plan_digest(
            &compiled_nodes[..node_count],
            &compiled_edges[..edge_count],
            &compiled_layers[..layer_count],
            total_latency_samples,
            max_edge_compensation_samples,
        );

        Ok(CompiledRoutingPlan {
            nodes: compiled_nodes,
            node_count,
            edges: compiled_edges,
            edge_count,
            layers: compiled_layers,
            layer_count,
            total_latency_samples,
            max_edge_compensation_samples,
            digest_fnv1a64,
        })
    }
}

fn validate_edge_params(edge: &EdgeSpec) -> Result<(), CompileError> {
    if !edge.gain_db.is_finite() {
        return Err(CompileError::NonFiniteGain { edge_id: edge.id });
    }
    if !(MIN_SEND_GAIN_DB..=MAX_SEND_GAIN_DB).contains(&edge.gain_db) {
        return Err(CompileError::GainOutOfRange {
            edge_id: edge.id,
            gain_db: edge.gain_db,
        });
    }
    if !edge.pan.is_finite() {
        return Err(CompileError::NonFinitePan { edge_id: edge.id });
    }
    if !(MIN_PAN..=MAX_PAN).contains(&edge.pan) {
        return Err(CompileError::PanOutOfRange {
            edge_id: edge.id,
            pan: edge.pan,
        });
    }
    Ok(())
}

fn edge_source_latency(src: &CompiledNodeSlot, tap_point: TapPoint) -> Result<u32, CompileError> {
    match tap_point {
        TapPoint::PreFader => src
            .input_arrival_latency_samples
            .checked_add(src.pre_fader_latency_samples)
            .ok_or(CompileError::LatencyOverflow {
                node_id: src.node_id,
            }),
        TapPoint::PostFader | TapPoint::PostFx => Ok(src.output_latency_samples),
    }
}

fn classify_route_kind(target_kind: BusNodeKind, tap_point: TapPoint) -> EdgeRouteKind {
    if target_kind == BusNodeKind::Sidechain {
        return EdgeRouteKind::SidechainKey;
    }
    match tap_point {
        TapPoint::PreFader => EdgeRouteKind::PreFaderSend,
        TapPoint::PostFader => EdgeRouteKind::PostFaderSend,
        TapPoint::PostFx => EdgeRouteKind::MainRoute,
    }
}

fn db_to_linear(gain_db: f64) -> f64 {
    if gain_db <= MIN_SEND_GAIN_DB {
        return 0.0;
    }
    10.0_f64.powf(gain_db / 20.0)
}

fn equal_power_pan(gain_linear: f64, pan: f64) -> (f64, f64) {
    let angle = (pan + 1.0) * 0.5 * FRAC_PI_2;
    (gain_linear * angle.cos(), gain_linear * angle.sin())
}

fn normalize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn hash_u8(hash: &mut u64, value: u8) {
    *hash ^= u64::from(value);
    *hash = hash.wrapping_mul(FNV1A_64_PRIME);
}

fn hash_u16(hash: &mut u64, value: u16) {
    for byte in value.to_le_bytes() {
        hash_u8(hash, byte);
    }
}

fn hash_u32(hash: &mut u64, value: u32) {
    for byte in value.to_le_bytes() {
        hash_u8(hash, byte);
    }
}

fn hash_u64(hash: &mut u64, value: u64) {
    for byte in value.to_le_bytes() {
        hash_u8(hash, byte);
    }
}

fn hash_f64(hash: &mut u64, value: f64) {
    hash_u64(hash, normalize_zero(value).to_bits());
}

fn compute_plan_digest(
    nodes: &[CompiledNodeSlot],
    edges: &[CompiledEdgeOp],
    layers: &[CompiledLayer],
    total_latency_samples: u32,
    max_edge_compensation_samples: u32,
) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    hash_u32(&mut hash, total_latency_samples);
    hash_u32(&mut hash, max_edge_compensation_samples);
    hash_u64(&mut hash, nodes.len() as u64);
    hash_u64(&mut hash, edges.len() as u64);
    hash_u64(&mut hash, layers.len() as u64);

    for layer in layers {
        hash_u16(&mut hash, layer.start);
        hash_u16(&mut hash, layer.len);
    }

    for node in nodes {
        hash_u64(&mut hash, node.node_id);
        hash_u16(&mut hash, node.slot_index);
        hash_u16(&mut hash, node.layer_index);
        hash_u8(&mut hash, node.kind.tag_byte());
        hash_u16(&mut hash, node.channels);
        hash_u32(&mut hash, node.input_arrival_latency_samples);
        hash_u32(&mut hash, node.pre_fader_latency_samples);
        hash_u32(&mut hash, node.post_fader_latency_samples);
        hash_u32(&mut hash, node.output_latency_samples);
        hash_u8(&mut hash, u8::from(node.muted));
        hash_u8(&mut hash, u8::from(node.solo_active));
    }

    for edge in edges {
        hash_u64(&mut hash, edge.edge_id);
        hash_u64(&mut hash, edge.source_node_id);
        hash_u64(&mut hash, edge.target_node_id);
        hash_u16(&mut hash, edge.source_slot);
        hash_u16(&mut hash, edge.target_slot);
        hash_u8(&mut hash, edge.route_kind.tag_byte());
        hash_u8(&mut hash, edge.tap_point.tag_byte());
        hash_f64(&mut hash, edge.gain_linear);
        hash_f64(&mut hash, edge.left_gain);
        hash_f64(&mut hash, edge.right_gain);
        hash_f64(&mut hash, edge.pan);
        hash_u8(&mut hash, u8::from(edge.phase_invert));
        hash_u32(&mut hash, edge.source_latency_samples);
        hash_u32(&mut hash, edge.target_arrival_latency_samples);
        hash_u32(&mut hash, edge.compensation_samples);
    }

    hash
}

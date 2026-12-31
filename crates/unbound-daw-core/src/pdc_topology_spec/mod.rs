use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

pub const MIN_SUPPORTED_SAMPLE_RATE_HZ: u32 = 8_000;
pub const MAX_SUPPORTED_SAMPLE_RATE_HZ: u32 = 384_000;
pub const DEFAULT_SAMPLE_RATE_HZ: u32 = 48_000;
pub const DEFAULT_MAX_LOOKAHEAD_BUFFER_SAMPLES: u64 = 48_000;
pub const MAX_GRAPH_NODES: usize = 4_096;
pub const MAX_GRAPH_EDGES: usize = 16_384;
pub const HIGH_WATER_PERCENT: u128 = 80;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct NodeId(pub u32);

impl NodeId {
    pub const fn new(value: u32) -> Self {
        Self(value)
    }

    pub const fn get(self) -> u32 {
        self.0
    }
}

impl fmt::Display for NodeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "节点#{}", self.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum NodeKind {
    Track,
    SubBus,
    AuxSend,
    Sidechain,
    Master,
}

impl NodeKind {
    pub const fn code(self) -> u8 {
        match self {
            Self::Track => 1,
            Self::SubBus => 2,
            Self::AuxSend => 3,
            Self::Sidechain => 4,
            Self::Master => 5,
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Track => "音轨",
            Self::SubBus => "编组总线",
            Self::AuxSend => "辅助发送",
            Self::Sidechain => "侧链输入",
            Self::Master => "主输出总线",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TapPoint {
    PreFader,
    PostFader,
    PostInsert,
}

impl TapPoint {
    pub const fn code(self) -> u8 {
        match self {
            Self::PreFader => 1,
            Self::PostFader => 2,
            Self::PostInsert => 3,
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::PreFader => "推子前",
            Self::PostFader => "推子后",
            Self::PostInsert => "效果器后",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PdcNode {
    pub id: NodeId,
    pub name: String,
    pub kind: NodeKind,
    pub intrinsic_latency_samples: u64,
    pub bypass: bool,
}

impl PdcNode {
    pub fn new(
        id: NodeId,
        name: impl Into<String>,
        kind: NodeKind,
        intrinsic_latency_samples: u64,
    ) -> Self {
        Self {
            id,
            name: name.into(),
            kind,
            intrinsic_latency_samples,
            bypass: false,
        }
    }

    pub const fn effective_latency_samples(&self) -> u64 {
        if self.bypass {
            0
        } else {
            self.intrinsic_latency_samples
        }
    }

    pub fn display_label_zh(&self) -> String {
        format!("{}({})", self.name.trim(), self.id.get())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct PdcEdge {
    pub from: NodeId,
    pub to: NodeId,
    pub tap_point: TapPoint,
    pub is_send: bool,
    pub enabled: bool,
}

impl PdcEdge {
    pub const fn new(from: NodeId, to: NodeId, tap_point: TapPoint, is_send: bool) -> Self {
        Self {
            from,
            to,
            tap_point,
            is_send,
            enabled: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PdcConfig {
    pub sample_rate_hz: u32,
    pub max_lookahead_buffer_samples: u64,
    pub reject_master_outgoing: bool,
}

impl Default for PdcConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            max_lookahead_buffer_samples: DEFAULT_MAX_LOOKAHEAD_BUFFER_SAMPLES,
            reject_master_outgoing: true,
        }
    }
}

impl PdcConfig {
    pub fn validate(&self) -> Result<(), PdcError> {
        if !(MIN_SUPPORTED_SAMPLE_RATE_HZ..=MAX_SUPPORTED_SAMPLE_RATE_HZ)
            .contains(&self.sample_rate_hz)
        {
            return Err(PdcError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.max_lookahead_buffer_samples == 0 {
            return Err(PdcError::InvalidBufferLimit);
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PdcError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidBufferLimit,
    EmptyNodeName {
        node: NodeId,
    },
    DuplicateNode {
        node: NodeId,
    },
    NodeNotFound {
        node: NodeId,
    },
    SelfLoop {
        node: NodeId,
    },
    DuplicateEdge {
        from: NodeId,
        to: NodeId,
        tap_point: &'static str,
        is_send: bool,
    },
    MasterOutgoingForbidden {
        node: NodeId,
    },
    CycleDetected {
        path: Vec<NodeId>,
        summary: String,
    },
    TooManyNodes {
        count: usize,
        max: usize,
    },
    TooManyEdges {
        count: usize,
        max: usize,
    },
    LatencyOverflow {
        node: NodeId,
    },
}

impl fmt::Display for PdcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => write!(
                f,
                "采样率 {sample_rate_hz} Hz 无效，必须位于 {MIN_SUPPORTED_SAMPLE_RATE_HZ} 至 {MAX_SUPPORTED_SAMPLE_RATE_HZ} Hz 之间"
            ),
            Self::InvalidBufferLimit => write!(f, "前瞻补偿缓冲上限必须大于 0 采样点"),
            Self::EmptyNodeName { node } => write!(f, "{node} 名称不能为空"),
            Self::DuplicateNode { node } => write!(f, "{node} 已存在，禁止重复注册"),
            Self::NodeNotFound { node } => write!(f, "未找到 {node}"),
            Self::SelfLoop { node } => write!(f, "检测到自环路由：{node} 不能连接到自身"),
            Self::DuplicateEdge {
                from,
                to,
                tap_point,
                is_send,
            } => {
                let edge_kind = if *is_send {
                    "并行发送"
                } else {
                    "主路由"
                };
                write!(
                    f,
                    "{from} 到 {to} 在抽头位置“{tap_point}”下已存在{edge_kind}连接"
                )
            }
            Self::MasterOutgoingForbidden { node } => {
                write!(f, "主输出总线 {node} 禁止作为信号源向外路由")
            }
            Self::CycleDetected { summary, .. } => {
                write!(f, "检测到反馈环路，无法完成拓扑排序：{summary}")
            }
            Self::TooManyNodes { count, max } => {
                write!(f, "节点数量 {count} 超出上限 {max}")
            }
            Self::TooManyEdges { count, max } => {
                write!(f, "连接数量 {count} 超出上限 {max}")
            }
            Self::LatencyOverflow { node } => {
                write!(f, "{node} 累计延迟传播计算发生整数溢出")
            }
        }
    }
}

impl Error for PdcError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PdcWarningKind {
    HighBufferUtilization,
    BranchDelayExceedsBuffer,
    TotalLatencyExceedsBuffer,
}

impl PdcWarningKind {
    pub const fn code(self) -> u8 {
        match self {
            Self::HighBufferUtilization => 1,
            Self::BranchDelayExceedsBuffer => 2,
            Self::TotalLatencyExceedsBuffer => 3,
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::HighBufferUtilization => "前瞻缓冲高水位告警",
            Self::BranchDelayExceedsBuffer => "支路补偿超出缓冲上限",
            Self::TotalLatencyExceedsBuffer => "全图累计延迟超出缓冲上限",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PdcWarning {
    pub kind: PdcWarningKind,
    pub node: NodeId,
    pub from: Option<NodeId>,
    pub required_samples: u64,
    pub limit_samples: u64,
    pub message_zh: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BranchAlignment {
    pub from: NodeId,
    pub to: NodeId,
    pub tap_point: TapPoint,
    pub is_send: bool,
    pub source_arrival_samples: u64,
    pub target_aligned_input_samples: u64,
    pub delay_compensation_samples: u64,
    pub exceeds_buffer_limit: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NodeAlignmentPlan {
    pub node: NodeId,
    pub kind: NodeKind,
    pub topological_layer: usize,
    pub effective_own_latency_samples: u64,
    pub max_upstream_arrival_samples: u64,
    pub output_arrival_samples: u64,
    pub max_branch_compensation_samples: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PdcTopologyPlan {
    pub sample_rate_hz: u32,
    pub max_lookahead_buffer_samples: u64,
    pub topological_order: Vec<NodeId>,
    pub layers: Vec<Vec<NodeId>>,
    pub node_plans: BTreeMap<NodeId, NodeAlignmentPlan>,
    pub branch_alignments: Vec<BranchAlignment>,
    pub total_graph_latency_samples: u64,
    pub max_branch_compensation_samples: u64,
    pub required_lookahead_buffer_samples: u64,
    pub warnings: Vec<PdcWarning>,
    pub zero_aligned: bool,
    pub digest_fnv1a64: u64,
    pub digest_hex: String,
}

impl PdcTopologyPlan {
    pub fn has_buffer_overflow(&self) -> bool {
        self.warnings.iter().any(|warning| {
            matches!(
                warning.kind,
                PdcWarningKind::BranchDelayExceedsBuffer
                    | PdcWarningKind::TotalLatencyExceedsBuffer
            )
        })
    }

    pub fn summary_zh(&self) -> String {
        let aligned_text = if self.zero_aligned {
            "已零对齐"
        } else {
            "未对齐"
        };
        format!(
            "PDC 拓扑规划：节点 {} 个，分层 {} 层，连接 {} 条，全图最大延迟 {} 采样点，最大支路补偿 {} 采样点，前瞻缓冲上限 {} 采样点，告警 {} 条，状态：{}，摘要：{}",
            self.topological_order.len(),
            self.layers.len(),
            self.branch_alignments.len(),
            self.total_graph_latency_samples,
            self.max_branch_compensation_samples,
            self.max_lookahead_buffer_samples,
            self.warnings.len(),
            aligned_text,
            self.digest_hex
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PdcTopologyGraph {
    config: PdcConfig,
    nodes: BTreeMap<NodeId, PdcNode>,
    edges: Vec<PdcEdge>,
}

impl Default for PdcTopologyGraph {
    fn default() -> Self {
        Self::with_default_config()
    }
}

impl PdcTopologyGraph {
    pub fn new(config: PdcConfig) -> Result<Self, PdcError> {
        config.validate()?;
        Ok(Self {
            config,
            nodes: BTreeMap::new(),
            edges: Vec::new(),
        })
    }

    pub fn with_default_config() -> Self {
        Self {
            config: PdcConfig::default(),
            nodes: BTreeMap::new(),
            edges: Vec::new(),
        }
    }

    pub const fn config(&self) -> &PdcConfig {
        &self.config
    }

    pub fn nodes(&self) -> &BTreeMap<NodeId, PdcNode> {
        &self.nodes
    }

    pub fn node(&self, id: NodeId) -> Option<&PdcNode> {
        self.nodes.get(&id)
    }

    pub fn edges(&self) -> &[PdcEdge] {
        &self.edges
    }

    pub fn add_node(&mut self, node: PdcNode) -> Result<(), PdcError> {
        if node.name.trim().is_empty() {
            return Err(PdcError::EmptyNodeName { node: node.id });
        }
        if self.nodes.contains_key(&node.id) {
            return Err(PdcError::DuplicateNode { node: node.id });
        }
        if self.nodes.len() >= MAX_GRAPH_NODES {
            return Err(PdcError::TooManyNodes {
                count: self.nodes.len() + 1,
                max: MAX_GRAPH_NODES,
            });
        }
        self.nodes.insert(node.id, node);
        Ok(())
    }

    pub fn remove_node(&mut self, id: NodeId) -> Result<PdcNode, PdcError> {
        let removed = self
            .nodes
            .remove(&id)
            .ok_or(PdcError::NodeNotFound { node: id })?;
        self.edges.retain(|edge| edge.from != id && edge.to != id);
        Ok(removed)
    }

    pub fn set_node_latency(
        &mut self,
        id: NodeId,
        intrinsic_latency_samples: u64,
    ) -> Result<(), PdcError> {
        let node = self
            .nodes
            .get_mut(&id)
            .ok_or(PdcError::NodeNotFound { node: id })?;
        node.intrinsic_latency_samples = intrinsic_latency_samples;
        Ok(())
    }

    pub fn set_node_bypass(&mut self, id: NodeId, bypass: bool) -> Result<(), PdcError> {
        let node = self
            .nodes
            .get_mut(&id)
            .ok_or(PdcError::NodeNotFound { node: id })?;
        node.bypass = bypass;
        Ok(())
    }

    pub fn add_edge(&mut self, edge: PdcEdge) -> Result<(), PdcError> {
        let from_node = self
            .nodes
            .get(&edge.from)
            .ok_or(PdcError::NodeNotFound { node: edge.from })?;
        if !self.nodes.contains_key(&edge.to) {
            return Err(PdcError::NodeNotFound { node: edge.to });
        }
        if edge.from == edge.to {
            return Err(PdcError::SelfLoop { node: edge.from });
        }
        if self.config.reject_master_outgoing && from_node.kind == NodeKind::Master {
            return Err(PdcError::MasterOutgoingForbidden { node: edge.from });
        }
        if self.edges.iter().any(|existing| {
            existing.from == edge.from
                && existing.to == edge.to
                && existing.tap_point == edge.tap_point
                && existing.is_send == edge.is_send
        }) {
            return Err(PdcError::DuplicateEdge {
                from: edge.from,
                to: edge.to,
                tap_point: edge.tap_point.label_zh(),
                is_send: edge.is_send,
            });
        }
        if self.edges.len() >= MAX_GRAPH_EDGES {
            return Err(PdcError::TooManyEdges {
                count: self.edges.len() + 1,
                max: MAX_GRAPH_EDGES,
            });
        }
        self.edges.push(edge);
        self.edges.sort();
        Ok(())
    }

    pub fn set_edge_enabled(
        &mut self,
        from: NodeId,
        to: NodeId,
        tap_point: TapPoint,
        is_send: bool,
        enabled: bool,
    ) -> bool {
        if let Some(edge) = self.edges.iter_mut().find(|existing| {
            existing.from == from
                && existing.to == to
                && existing.tap_point == tap_point
                && existing.is_send == is_send
        }) {
            edge.enabled = enabled;
            true
        } else {
            false
        }
    }

    pub fn plan(&self) -> Result<PdcTopologyPlan, PdcError> {
        self.config.validate()?;

        let mut indegree: BTreeMap<NodeId, usize> = BTreeMap::new();
        let mut outgoing: BTreeMap<NodeId, Vec<PdcEdge>> = BTreeMap::new();
        let mut incoming: BTreeMap<NodeId, Vec<PdcEdge>> = BTreeMap::new();

        for id in self.nodes.keys() {
            indegree.insert(*id, 0);
            outgoing.insert(*id, Vec::new());
            incoming.insert(*id, Vec::new());
        }

        for edge in &self.edges {
            if !edge.enabled {
                continue;
            }
            if !self.nodes.contains_key(&edge.from) {
                return Err(PdcError::NodeNotFound { node: edge.from });
            }
            if !self.nodes.contains_key(&edge.to) {
                return Err(PdcError::NodeNotFound { node: edge.to });
            }
            if let Some(list) = outgoing.get_mut(&edge.from) {
                list.push(*edge);
            }
            if let Some(list) = incoming.get_mut(&edge.to) {
                list.push(*edge);
            }
            if let Some(deg) = indegree.get_mut(&edge.to) {
                *deg += 1;
            }
        }

        for list in outgoing.values_mut() {
            list.sort();
        }
        for list in incoming.values_mut() {
            list.sort_by_key(|edge| (edge.to, edge.from, edge.tap_point, edge.is_send));
        }

        let mut ready: BTreeSet<NodeId> = indegree
            .iter()
            .filter_map(|(id, deg)| if *deg == 0 { Some(*id) } else { None })
            .collect();

        let mut topological_order = Vec::with_capacity(self.nodes.len());
        let mut layers = Vec::new();
        let mut layer_of: BTreeMap<NodeId, usize> = BTreeMap::new();

        while !ready.is_empty() {
            let current_layer: Vec<NodeId> = ready.iter().copied().collect();
            ready.clear();
            let layer_index = layers.len();

            for node_id in &current_layer {
                topological_order.push(*node_id);
                layer_of.insert(*node_id, layer_index);
                if let Some(edges) = outgoing.get(node_id) {
                    for edge in edges {
                        if let Some(deg) = indegree.get_mut(&edge.to) {
                            *deg = deg.saturating_sub(1);
                            if *deg == 0 {
                                ready.insert(edge.to);
                            }
                        }
                    }
                }
            }

            layers.push(current_layer);
        }

        if topological_order.len() < self.nodes.len() {
            let cycle_path = self.find_enabled_cycle(&outgoing);
            let summary = self.format_cycle_summary(&cycle_path);
            return Err(PdcError::CycleDetected {
                path: cycle_path,
                summary,
            });
        }

        let mut node_plans: BTreeMap<NodeId, NodeAlignmentPlan> = BTreeMap::new();
        let mut branch_alignments = Vec::new();
        let mut warnings = Vec::new();
        let mut total_graph_latency_samples: u64 = 0;
        let mut max_branch_compensation_samples: u64 = 0;
        let mut zero_aligned = true;

        let limit = self.config.max_lookahead_buffer_samples;

        for node_id in &topological_order {
            let node = self
                .nodes
                .get(node_id)
                .ok_or(PdcError::NodeNotFound { node: *node_id })?;
            let own_latency = node.effective_latency_samples();
            let in_edges = incoming
                .get(node_id)
                .map_or(&[][..], |list| list.as_slice());

            let mut max_upstream_arrival: u64 = 0;
            for edge in in_edges {
                if let Some(src_plan) = node_plans.get(&edge.from)
                    && src_plan.output_arrival_samples > max_upstream_arrival
                {
                    max_upstream_arrival = src_plan.output_arrival_samples;
                }
            }

            let output_arrival = max_upstream_arrival
                .checked_add(own_latency)
                .ok_or(PdcError::LatencyOverflow { node: *node_id })?;

            let mut node_max_comp: u64 = 0;
            for edge in in_edges {
                let src_arrival = node_plans
                    .get(&edge.from)
                    .map_or(0, |plan| plan.output_arrival_samples);
                let delta = max_upstream_arrival.saturating_sub(src_arrival);
                let exceeds = delta > limit;

                if src_arrival.checked_add(delta) != Some(max_upstream_arrival) {
                    zero_aligned = false;
                }
                if delta > node_max_comp {
                    node_max_comp = delta;
                }
                if delta > max_branch_compensation_samples {
                    max_branch_compensation_samples = delta;
                }

                if exceeds {
                    warnings.push(PdcWarning {
                        kind: PdcWarningKind::BranchDelayExceedsBuffer,
                        node: *node_id,
                        from: Some(edge.from),
                        required_samples: delta,
                        limit_samples: limit,
                        message_zh: format!(
                            "{} -> {} 的前瞻补偿延迟 {} 采样点超出上限 {} 采样点",
                            edge.from, node_id, delta, limit
                        ),
                    });
                } else if delta > 0 && is_high_water(delta, limit) {
                    warnings.push(PdcWarning {
                        kind: PdcWarningKind::HighBufferUtilization,
                        node: *node_id,
                        from: Some(edge.from),
                        required_samples: delta,
                        limit_samples: limit,
                        message_zh: format!(
                            "{} -> {} 的前瞻补偿延迟 {} 采样点已达缓冲上限 {} 采样点的 80% 及以上",
                            edge.from, node_id, delta, limit
                        ),
                    });
                }

                branch_alignments.push(BranchAlignment {
                    from: edge.from,
                    to: edge.to,
                    tap_point: edge.tap_point,
                    is_send: edge.is_send,
                    source_arrival_samples: src_arrival,
                    target_aligned_input_samples: max_upstream_arrival,
                    delay_compensation_samples: delta,
                    exceeds_buffer_limit: exceeds,
                });
            }

            if output_arrival > total_graph_latency_samples {
                total_graph_latency_samples = output_arrival;
            }

            let topological_layer = layer_of.get(node_id).copied().unwrap_or(0);
            node_plans.insert(
                *node_id,
                NodeAlignmentPlan {
                    node: *node_id,
                    kind: node.kind,
                    topological_layer,
                    effective_own_latency_samples: own_latency,
                    max_upstream_arrival_samples: max_upstream_arrival,
                    output_arrival_samples: output_arrival,
                    max_branch_compensation_samples: node_max_comp,
                },
            );
        }

        branch_alignments.sort_by_key(|item| (item.to, item.from, item.tap_point, item.is_send));

        if total_graph_latency_samples > limit {
            let target_node = node_plans
                .values()
                .max_by_key(|plan| (plan.output_arrival_samples, plan.node))
                .map_or(NodeId::new(0), |plan| plan.node);
            warnings.push(PdcWarning {
                kind: PdcWarningKind::TotalLatencyExceedsBuffer,
                node: target_node,
                from: None,
                required_samples: total_graph_latency_samples,
                limit_samples: limit,
                message_zh: format!(
                    "全图最大累计延迟 {} 采样点超出前瞻缓冲上限 {} 采样点（{}）",
                    total_graph_latency_samples, limit, target_node
                ),
            });
        }

        warnings.sort_by_key(|warning| {
            (
                warning.kind,
                warning.node,
                warning.from,
                warning.required_samples,
            )
        });

        let required_lookahead_buffer_samples =
            max_branch_compensation_samples.max(total_graph_latency_samples);

        let digest_fnv1a64 = compute_plan_digest(
            self.config.sample_rate_hz,
            limit,
            &topological_order,
            &node_plans,
            &branch_alignments,
            total_graph_latency_samples,
            max_branch_compensation_samples,
            required_lookahead_buffer_samples,
            &warnings,
            zero_aligned,
        );
        let digest_hex = format!("{digest_fnv1a64:016x}");

        Ok(PdcTopologyPlan {
            sample_rate_hz: self.config.sample_rate_hz,
            max_lookahead_buffer_samples: limit,
            topological_order,
            layers,
            node_plans,
            branch_alignments,
            total_graph_latency_samples,
            max_branch_compensation_samples,
            required_lookahead_buffer_samples,
            warnings,
            zero_aligned,
            digest_fnv1a64,
            digest_hex,
        })
    }

    fn find_enabled_cycle(&self, outgoing: &BTreeMap<NodeId, Vec<PdcEdge>>) -> Vec<NodeId> {
        let mut visit_state: BTreeMap<NodeId, u8> = BTreeMap::new();
        let mut stack = Vec::new();
        for node_id in self.nodes.keys() {
            if visit_state.get(node_id).copied() == Some(2) {
                continue;
            }
            if let Some(cycle) = dfs_cycle(*node_id, outgoing, &mut visit_state, &mut stack) {
                return cycle;
            }
        }
        Vec::new()
    }

    fn format_cycle_summary(&self, path: &[NodeId]) -> String {
        path.iter()
            .map(|id| match self.nodes.get(id) {
                Some(node) => node.display_label_zh(),
                None => format!("未知节点({})", id.get()),
            })
            .collect::<Vec<String>>()
            .join(" -> ")
    }
}

fn dfs_cycle(
    current: NodeId,
    outgoing: &BTreeMap<NodeId, Vec<PdcEdge>>,
    visit_state: &mut BTreeMap<NodeId, u8>,
    stack: &mut Vec<NodeId>,
) -> Option<Vec<NodeId>> {
    visit_state.insert(current, 1);
    stack.push(current);

    if let Some(edges) = outgoing.get(&current) {
        for edge in edges {
            let next = edge.to;
            match visit_state.get(&next).copied() {
                Some(1) => {
                    if let Some(pos) = stack.iter().position(|id| *id == next) {
                        let mut cycle = stack[pos..].to_vec();
                        cycle.push(next);
                        return Some(cycle);
                    }
                }
                Some(2) => {}
                _ => {
                    if let Some(cycle) = dfs_cycle(next, outgoing, visit_state, stack) {
                        return Some(cycle);
                    }
                }
            }
        }
    }

    stack.pop();
    visit_state.insert(current, 2);
    None
}

const fn is_high_water(required_samples: u64, limit_samples: u64) -> bool {
    (required_samples as u128) * 100 >= (limit_samples as u128) * HIGH_WATER_PERCENT
}

struct Fnv1a64 {
    state: u64,
}

impl Fnv1a64 {
    const OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0100_0000_01b3;

    const fn new() -> Self {
        Self {
            state: Self::OFFSET_BASIS,
        }
    }

    fn write_bytes(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.state ^= u64::from(*byte);
            self.state = self.state.wrapping_mul(Self::PRIME);
        }
    }

    fn write_u8(&mut self, value: u8) {
        self.write_bytes(&[value]);
    }

    fn write_u32(&mut self, value: u32) {
        self.write_bytes(&value.to_le_bytes());
    }

    fn write_u64(&mut self, value: u64) {
        self.write_bytes(&value.to_le_bytes());
    }

    fn write_usize(&mut self, value: usize) {
        self.write_u64(value as u64);
    }

    const fn finish(self) -> u64 {
        self.state
    }
}

#[allow(clippy::too_many_arguments)]
fn compute_plan_digest(
    sample_rate_hz: u32,
    max_lookahead_buffer_samples: u64,
    topological_order: &[NodeId],
    node_plans: &BTreeMap<NodeId, NodeAlignmentPlan>,
    branch_alignments: &[BranchAlignment],
    total_graph_latency_samples: u64,
    max_branch_compensation_samples: u64,
    required_lookahead_buffer_samples: u64,
    warnings: &[PdcWarning],
    zero_aligned: bool,
) -> u64 {
    let mut hasher = Fnv1a64::new();
    hasher.write_u32(sample_rate_hz);
    hasher.write_u64(max_lookahead_buffer_samples);
    hasher.write_usize(topological_order.len());
    for node_id in topological_order {
        hasher.write_u32(node_id.get());
    }
    hasher.write_usize(node_plans.len());
    for (id, plan) in node_plans {
        hasher.write_u32(id.get());
        hasher.write_u8(plan.kind.code());
        hasher.write_usize(plan.topological_layer);
        hasher.write_u64(plan.effective_own_latency_samples);
        hasher.write_u64(plan.max_upstream_arrival_samples);
        hasher.write_u64(plan.output_arrival_samples);
        hasher.write_u64(plan.max_branch_compensation_samples);
    }
    hasher.write_usize(branch_alignments.len());
    for branch in branch_alignments {
        hasher.write_u32(branch.from.get());
        hasher.write_u32(branch.to.get());
        hasher.write_u8(branch.tap_point.code());
        hasher.write_u8(u8::from(branch.is_send));
        hasher.write_u64(branch.source_arrival_samples);
        hasher.write_u64(branch.target_aligned_input_samples);
        hasher.write_u64(branch.delay_compensation_samples);
        hasher.write_u8(u8::from(branch.exceeds_buffer_limit));
    }
    hasher.write_u64(total_graph_latency_samples);
    hasher.write_u64(max_branch_compensation_samples);
    hasher.write_u64(required_lookahead_buffer_samples);
    hasher.write_usize(warnings.len());
    for warning in warnings {
        hasher.write_u8(warning.kind.code());
        hasher.write_u32(warning.node.get());
        match warning.from {
            Some(from_id) => {
                hasher.write_u8(1);
                hasher.write_u32(from_id.get());
            }
            None => hasher.write_u8(0),
        }
        hasher.write_u64(warning.required_samples);
        hasher.write_u64(warning.limit_samples);
    }
    hasher.write_u8(u8::from(zero_aligned));
    hasher.finish()
}

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt::{self, Write};

const DEFAULT_SAMPLE_RATE_HZ: u32 = 48_000;
const DEFAULT_MAX_LATENCY_BUDGET_SAMPLES: u64 = 16_384;
const DEFAULT_WARN_BUDGET_RATIO_PERMILLE: u32 = 800;
const DEFAULT_MAX_NODES: usize = 4_096;
const DEFAULT_MAX_EDGES: usize = 16_384;
const DEFAULT_LIVE_SAFE_LATENCY_SAMPLES: u64 = 256;
const MAX_GRAPH_NAME_BYTES: usize = 128;
const MS_PER_SECOND: f64 = 1_000.0;
const PERMILLE_SCALE: u64 = 1_000;
const REPORT_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NodeKind {
    Source,
    InsertChain,
    SendBus,
    GroupBus,
    SidechainTap,
    MasterBus,
}

impl NodeKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Source => "音轨源",
            Self::InsertChain => "插入效果链",
            Self::SendBus => "发送总线",
            Self::GroupBus => "编组总线",
            Self::SidechainTap => "旁链分接",
            Self::MasterBus => "母带总线",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EdgeKind {
    Audio,
    Sidechain,
    BusSend,
}

impl EdgeKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Audio => "主音频",
            Self::Sidechain => "旁链触发",
            Self::BusSend => "总线发送",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PdcWarningCode {
    NearBudgetThreshold,
    OverBudget,
    SidechainImbalance,
    BusImbalance,
    LiveSafeExceeded,
}

impl PdcWarningCode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::NearBudgetThreshold => "接近预算阈值",
            Self::OverBudget => "超出延迟预算",
            Self::SidechainImbalance => "旁链延迟失衡",
            Self::BusImbalance => "总线延迟失衡",
            Self::LiveSafeExceeded => "超出低延迟监听参考线",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PdcError {
    InvalidSampleRate(u32),
    InvalidBudgetSamples,
    InvalidWarnRatio(u32),
    InvalidGraphName,
    TooManyNodes { count: usize, limit: usize },
    TooManyEdges { count: usize, limit: usize },
    DuplicateNodeId(u32),
    MissingNode(u32),
    SelfLoop(u32),
    DuplicateEdge { from: u32, to: u32, kind: EdgeKind },
    CycleDetected { nodes: Vec<u32> },
    LatencyOverflow { node_id: u32 },
}

impl fmt::Display for PdcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate(rate) => {
                write!(f, "采样率必须大于 0，当前值为 {rate} Hz")
            }
            Self::InvalidBudgetSamples => {
                write!(f, "延迟预算上限必须大于 0 采样点")
            }
            Self::InvalidWarnRatio(ratio) => {
                write!(f, "预警阈值千分比必须位于 1 到 1000 之间，当前值为 {ratio}")
            }
            Self::InvalidGraphName => {
                write!(
                    f,
                    "拓扑名称不能为空且长度不能超过 {MAX_GRAPH_NAME_BYTES} 字节"
                )
            }
            Self::TooManyNodes { count, limit } => {
                write!(f, "路由节点数量 {count} 超过上限 {limit}")
            }
            Self::TooManyEdges { count, limit } => {
                write!(f, "路由连线数量 {count} 超过上限 {limit}")
            }
            Self::DuplicateNodeId(id) => {
                write!(f, "检测到重复的节点编号 {id}")
            }
            Self::MissingNode(id) => {
                write!(f, "找不到引用的节点编号 {id}")
            }
            Self::SelfLoop(id) => {
                write!(f, "节点 {id} 存在自环连接，无法执行延迟补偿")
            }
            Self::DuplicateEdge { from, to, kind } => {
                write!(
                    f,
                    "检测到重复的路由连线：{from} -> {to}（{}）",
                    kind.label_zh()
                )
            }
            Self::CycleDetected { nodes } => {
                let mut joined = String::new();
                for (index, id) in nodes.iter().enumerate() {
                    if index > 0 {
                        joined.push('、');
                    }
                    let _ = write!(&mut joined, "{id}");
                }
                write!(f, "检测到延迟补偿拓扑环路，涉及节点：{joined}")
            }
            Self::LatencyOverflow { node_id } => {
                write!(f, "节点 {node_id} 累计延迟计算发生整数溢出")
            }
        }
    }
}

impl Error for PdcError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdcConfig {
    pub sample_rate_hz: u32,
    pub max_latency_budget_samples: u64,
    pub warn_budget_ratio_permille: u32,
    pub balance_sidechains: bool,
    pub balance_buses: bool,
}

impl Default for PdcConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            max_latency_budget_samples: DEFAULT_MAX_LATENCY_BUDGET_SAMPLES,
            warn_budget_ratio_permille: DEFAULT_WARN_BUDGET_RATIO_PERMILLE,
            balance_sidechains: true,
            balance_buses: true,
        }
    }
}

impl PdcConfig {
    pub fn validate(&self) -> Result<(), PdcError> {
        if self.sample_rate_hz == 0 {
            return Err(PdcError::InvalidSampleRate(self.sample_rate_hz));
        }
        if self.max_latency_budget_samples == 0 {
            return Err(PdcError::InvalidBudgetSamples);
        }
        if self.warn_budget_ratio_permille == 0
            || u64::from(self.warn_budget_ratio_permille) > PERMILLE_SCALE
        {
            return Err(PdcError::InvalidWarnRatio(self.warn_budget_ratio_permille));
        }
        Ok(())
    }

    pub fn samples_to_ms(&self, samples: u64) -> f64 {
        if self.sample_rate_hz == 0 {
            return 0.0;
        }
        (samples as f64) * MS_PER_SECOND / f64::from(self.sample_rate_hz)
    }

    pub fn warn_threshold_samples(&self) -> u64 {
        let wide = u128::from(self.max_latency_budget_samples)
            * u128::from(self.warn_budget_ratio_permille);
        let scaled = wide / u128::from(PERMILLE_SCALE);
        match u64::try_from(scaled) {
            Ok(value) => value,
            Err(_) => u64::MAX,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdcNode {
    pub id: u32,
    pub name: String,
    pub kind: NodeKind,
    pub intrinsic_latency_samples: u64,
    pub bypassed: bool,
}

impl PdcNode {
    pub fn new(
        id: u32,
        name: impl Into<String>,
        kind: NodeKind,
        intrinsic_latency_samples: u64,
    ) -> Self {
        Self {
            id,
            name: name.into(),
            kind,
            intrinsic_latency_samples,
            bypassed: false,
        }
    }

    pub fn effective_latency(&self) -> u64 {
        if self.bypassed {
            0
        } else {
            self.intrinsic_latency_samples
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PdcEdge {
    pub from: u32,
    pub to: u32,
    pub kind: EdgeKind,
    pub extra_delay_samples: u64,
}

impl PdcEdge {
    pub fn new(from: u32, to: u32, kind: EdgeKind, extra_delay_samples: u64) -> Self {
        Self {
            from,
            to,
            kind,
            extra_delay_samples,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdcGraph {
    pub name: String,
    pub nodes: Vec<PdcNode>,
    pub edges: Vec<PdcEdge>,
}

impl PdcGraph {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            nodes: Vec::new(),
            edges: Vec::new(),
        }
    }

    pub fn add_node(&mut self, node: PdcNode) {
        self.nodes.push(node);
    }

    pub fn add_edge(&mut self, edge: PdcEdge) {
        self.edges.push(edge);
    }

    pub fn validate(&self) -> Result<(), PdcError> {
        if self.name.trim().is_empty() || self.name.len() > MAX_GRAPH_NAME_BYTES {
            return Err(PdcError::InvalidGraphName);
        }
        if self.nodes.len() > DEFAULT_MAX_NODES {
            return Err(PdcError::TooManyNodes {
                count: self.nodes.len(),
                limit: DEFAULT_MAX_NODES,
            });
        }
        if self.edges.len() > DEFAULT_MAX_EDGES {
            return Err(PdcError::TooManyEdges {
                count: self.edges.len(),
                limit: DEFAULT_MAX_EDGES,
            });
        }

        let mut node_ids = BTreeSet::new();
        for node in &self.nodes {
            if !node_ids.insert(node.id) {
                return Err(PdcError::DuplicateNodeId(node.id));
            }
        }

        let mut seen_edges = BTreeSet::new();
        for edge in &self.edges {
            if !node_ids.contains(&edge.from) {
                return Err(PdcError::MissingNode(edge.from));
            }
            if !node_ids.contains(&edge.to) {
                return Err(PdcError::MissingNode(edge.to));
            }
            if edge.from == edge.to {
                return Err(PdcError::SelfLoop(edge.from));
            }
            if !seen_edges.insert((edge.from, edge.to, edge.kind)) {
                return Err(PdcError::DuplicateEdge {
                    from: edge.from,
                    to: edge.to,
                    kind: edge.kind,
                });
            }
        }

        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdcWarning {
    pub code: PdcWarningCode,
    pub node_id: Option<u32>,
    pub samples: u64,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EdgeAlignment {
    pub from: u32,
    pub to: u32,
    pub kind: EdgeKind,
    pub arrival_latency_samples: u64,
    pub compensation_delay_samples: u64,
    pub aligned_latency_samples: u64,
    pub balanced: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NodeAlignment {
    pub id: u32,
    pub name: String,
    pub kind: NodeKind,
    pub intrinsic_latency_samples: u64,
    pub effective_intrinsic_samples: u64,
    pub max_input_arrival_samples: u64,
    pub total_output_latency_samples: u64,
    pub output_latency_ms: f64,
    pub topo_rank: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PdcSummary {
    pub schema_version: u32,
    pub sample_rate_hz: u32,
    pub node_count: usize,
    pub edge_count: usize,
    pub critical_path_latency_samples: u64,
    pub critical_path_latency_ms: f64,
    pub total_compensation_samples: u64,
    pub max_edge_compensation_samples: u64,
    pub budget_samples: u64,
    pub budget_utilization_permille: u32,
    pub over_budget: bool,
    pub sidechain_balanced: bool,
    pub bus_balanced: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PdcReport {
    pub graph_name: String,
    pub summary: PdcSummary,
    pub topo_order: Vec<u32>,
    pub nodes: Vec<NodeAlignment>,
    pub edge_alignments: Vec<EdgeAlignment>,
    pub warnings: Vec<PdcWarning>,
}

impl PdcReport {
    pub fn is_clean(&self) -> bool {
        self.warnings.is_empty()
    }

    pub fn format_text_report(&self) -> String {
        let mut out = String::new();
        let _ = writeln!(
            &mut out,
            "PDC 报告：{}（协议版本 v{}）",
            self.graph_name, self.summary.schema_version
        );
        let _ = writeln!(
            &mut out,
            "采样率：{} Hz，节点：{}，连线：{}",
            self.summary.sample_rate_hz, self.summary.node_count, self.summary.edge_count
        );
        let _ = writeln!(
            &mut out,
            "关键路径延迟：{} 采样点（{:.3} ms），预算：{} 采样点（占用 {}.{}%）",
            self.summary.critical_path_latency_samples,
            self.summary.critical_path_latency_ms,
            self.summary.budget_samples,
            self.summary.budget_utilization_permille / 10,
            self.summary.budget_utilization_permille % 10
        );
        let _ = writeln!(
            &mut out,
            "补偿总量：{} 采样点，单边最大补偿：{} 采样点",
            self.summary.total_compensation_samples, self.summary.max_edge_compensation_samples
        );
        for item in &self.nodes {
            let _ = writeln!(
                &mut out,
                "节点 #{} [{}] {}：拓扑序={}，有效固有延迟={}，汇合到达={}，输出累计={}（{:.3} ms）",
                item.id,
                item.kind.label_zh(),
                item.name,
                item.topo_rank,
                item.effective_intrinsic_samples,
                item.max_input_arrival_samples,
                item.total_output_latency_samples,
                item.output_latency_ms
            );
        }
        for edge in &self.edge_alignments {
            let _ = writeln!(
                &mut out,
                "连线 {} -> {} [{}]：到达={}，补偿={}，对齐后={}",
                edge.from,
                edge.to,
                edge.kind.label_zh(),
                edge.arrival_latency_samples,
                edge.compensation_delay_samples,
                edge.aligned_latency_samples
            );
        }
        if self.warnings.is_empty() {
            let _ = writeln!(&mut out, "预警：无");
        } else {
            for warning in &self.warnings {
                let _ = writeln!(
                    &mut out,
                    "预警 [{}]：{}",
                    warning.code.label_zh(),
                    warning.message
                );
            }
        }
        out
    }
}

fn edge_is_aligned(kind: EdgeKind, config: &PdcConfig) -> bool {
    match kind {
        EdgeKind::Audio => true,
        EdgeKind::Sidechain => config.balance_sidechains,
        EdgeKind::BusSend => config.balance_buses,
    }
}

fn compute_utilization_permille(latency: u64, budget: u64) -> u32 {
    if budget == 0 {
        return 0;
    }
    let wide = u128::from(latency) * u128::from(PERMILLE_SCALE);
    let rounded = wide / u128::from(budget);
    match u32::try_from(rounded.min(u128::from(u32::MAX))) {
        Ok(value) => value,
        Err(_) => u32::MAX,
    }
}

pub fn solve_pdc(graph: &PdcGraph, config: &PdcConfig) -> Result<PdcReport, PdcError> {
    config.validate()?;
    graph.validate()?;

    let mut node_map: BTreeMap<u32, &PdcNode> = BTreeMap::new();
    let mut in_degree: BTreeMap<u32, usize> = BTreeMap::new();
    let mut outgoing: BTreeMap<u32, Vec<PdcEdge>> = BTreeMap::new();
    let mut incoming: BTreeMap<u32, Vec<PdcEdge>> = BTreeMap::new();

    for node in &graph.nodes {
        node_map.insert(node.id, node);
        in_degree.insert(node.id, 0);
        outgoing.insert(node.id, Vec::new());
        incoming.insert(node.id, Vec::new());
    }

    for edge in &graph.edges {
        if let Some(list) = outgoing.get_mut(&edge.from) {
            list.push(*edge);
        }
        if let Some(list) = incoming.get_mut(&edge.to) {
            list.push(*edge);
        }
        if let Some(deg) = in_degree.get_mut(&edge.to) {
            *deg += 1;
        }
    }

    for list in outgoing.values_mut() {
        list.sort_by_key(|edge| (edge.to, edge.kind, edge.extra_delay_samples));
    }
    for list in incoming.values_mut() {
        list.sort_by_key(|edge| (edge.from, edge.kind, edge.extra_delay_samples));
    }

    let mut ready = BTreeSet::new();
    for (id, deg) in &in_degree {
        if *deg == 0 {
            ready.insert(*id);
        }
    }

    let mut topo_order = Vec::with_capacity(graph.nodes.len());
    while let Some(node_id) = ready.pop_first() {
        topo_order.push(node_id);
        if let Some(edges) = outgoing.get(&node_id) {
            for edge in edges {
                if let Some(deg) = in_degree.get_mut(&edge.to) {
                    *deg = deg.saturating_sub(1);
                    if *deg == 0 {
                        ready.insert(edge.to);
                    }
                }
            }
        }
    }

    if topo_order.len() < graph.nodes.len() {
        let mut cycle_nodes = Vec::new();
        for (id, deg) in &in_degree {
            if *deg > 0 {
                cycle_nodes.push(*id);
            }
        }
        return Err(PdcError::CycleDetected { nodes: cycle_nodes });
    }

    let mut output_latency: BTreeMap<u32, u64> = BTreeMap::new();
    let mut node_max_arrival: BTreeMap<u32, u64> = BTreeMap::new();
    let mut topo_rank_map: BTreeMap<u32, usize> = BTreeMap::new();
    let mut edge_alignments = Vec::with_capacity(graph.edges.len());
    let mut warnings = Vec::new();

    let mut total_compensation_samples: u64 = 0;
    let mut max_edge_compensation_samples: u64 = 0;
    let mut sidechain_balanced = true;
    let mut bus_balanced = true;

    for (rank, node_id) in topo_order.iter().copied().enumerate() {
        topo_rank_map.insert(node_id, rank);
        let Some(node) = node_map.get(&node_id).copied() else {
            return Err(PdcError::MissingNode(node_id));
        };

        let mut target_arrival: u64 = 0;
        let mut edge_arrivals = Vec::new();
        if let Some(in_edges) = incoming.get(&node_id) {
            for edge in in_edges {
                let src_out = match output_latency.get(&edge.from).copied() {
                    Some(value) => value,
                    None => 0,
                };
                let arrival = src_out
                    .checked_add(edge.extra_delay_samples)
                    .ok_or(PdcError::LatencyOverflow { node_id })?;
                if edge_is_aligned(edge.kind, config) && arrival > target_arrival {
                    target_arrival = arrival;
                }
                edge_arrivals.push((*edge, arrival));
            }
        }

        for (edge, arrival) in edge_arrivals {
            let aligned_flag = edge_is_aligned(edge.kind, config);
            let compensation = if aligned_flag {
                target_arrival.saturating_sub(arrival)
            } else {
                0
            };
            let aligned_latency = arrival
                .checked_add(compensation)
                .ok_or(PdcError::LatencyOverflow { node_id })?;

            if aligned_flag {
                total_compensation_samples =
                    total_compensation_samples.saturating_add(compensation);
                if compensation > max_edge_compensation_samples {
                    max_edge_compensation_samples = compensation;
                }
            } else if arrival != target_arrival {
                let diff = arrival.abs_diff(target_arrival);
                match edge.kind {
                    EdgeKind::Sidechain => {
                        sidechain_balanced = false;
                        warnings.push(PdcWarning {
                            code: PdcWarningCode::SidechainImbalance,
                            node_id: Some(node_id),
                            samples: diff,
                            message: format!(
                                "旁链连线 {} -> {} 未启用自动平衡，与节点 #{} 目标延迟相差 {diff} 采样点",
                                edge.from, edge.to, node_id
                            ),
                        });
                    }
                    EdgeKind::BusSend => {
                        bus_balanced = false;
                        warnings.push(PdcWarning {
                            code: PdcWarningCode::BusImbalance,
                            node_id: Some(node_id),
                            samples: diff,
                            message: format!(
                                "总线连线 {} -> {} 未启用自动平衡，与节点 #{} 目标延迟相差 {diff} 采样点",
                                edge.from, edge.to, node_id
                            ),
                        });
                    }
                    EdgeKind::Audio => {}
                }
            }

            edge_alignments.push(EdgeAlignment {
                from: edge.from,
                to: edge.to,
                kind: edge.kind,
                arrival_latency_samples: arrival,
                compensation_delay_samples: compensation,
                aligned_latency_samples: aligned_latency,
                balanced: aligned_flag || arrival == target_arrival,
            });
        }

        let effective = node.effective_latency();
        let out_total = target_arrival
            .checked_add(effective)
            .ok_or(PdcError::LatencyOverflow { node_id })?;
        node_max_arrival.insert(node_id, target_arrival);
        output_latency.insert(node_id, out_total);
    }

    let mut nodes = Vec::with_capacity(graph.nodes.len());
    let mut critical_path_latency_samples: u64 = 0;
    for (id, node) in &node_map {
        let max_arr = match node_max_arrival.get(id).copied() {
            Some(value) => value,
            None => 0,
        };
        let total_out = match output_latency.get(id).copied() {
            Some(value) => value,
            None => 0,
        };
        let rank = match topo_rank_map.get(id).copied() {
            Some(value) => value,
            None => 0,
        };
        if total_out > critical_path_latency_samples {
            critical_path_latency_samples = total_out;
        }
        nodes.push(NodeAlignment {
            id: *id,
            name: node.name.clone(),
            kind: node.kind,
            intrinsic_latency_samples: node.intrinsic_latency_samples,
            effective_intrinsic_samples: node.effective_latency(),
            max_input_arrival_samples: max_arr,
            total_output_latency_samples: total_out,
            output_latency_ms: config.samples_to_ms(total_out),
            topo_rank: rank,
        });
    }

    edge_alignments.sort_by_key(|edge| (edge.to, edge.from, edge.kind));

    let over_budget = critical_path_latency_samples > config.max_latency_budget_samples;
    let warn_threshold = config.warn_threshold_samples();
    if over_budget {
        warnings.push(PdcWarning {
            code: PdcWarningCode::OverBudget,
            node_id: None,
            samples: critical_path_latency_samples,
            message: format!(
                "关键路径总延迟 {critical_path_latency_samples} 采样点（{:.3} ms）已超过预算上限 {} 采样点",
                config.samples_to_ms(critical_path_latency_samples),
                config.max_latency_budget_samples
            ),
        });
    } else if critical_path_latency_samples >= warn_threshold {
        warnings.push(PdcWarning {
            code: PdcWarningCode::NearBudgetThreshold,
            node_id: None,
            samples: critical_path_latency_samples,
            message: format!(
                "关键路径总延迟 {critical_path_latency_samples} 采样点已达到预算预警阈值 {warn_threshold} 采样点",
            ),
        });
    }

    if critical_path_latency_samples > DEFAULT_LIVE_SAFE_LATENCY_SAMPLES {
        warnings.push(PdcWarning {
            code: PdcWarningCode::LiveSafeExceeded,
            node_id: None,
            samples: critical_path_latency_samples,
            message: format!(
                "关键路径总延迟 {critical_path_latency_samples} 采样点超出低延迟监听参考线 {DEFAULT_LIVE_SAFE_LATENCY_SAMPLES} 采样点"
            ),
        });
    }

    warnings.sort_by(|left, right| {
        (left.code, left.node_id, left.samples, left.message.as_str()).cmp(&(
            right.code,
            right.node_id,
            right.samples,
            right.message.as_str(),
        ))
    });

    let summary = PdcSummary {
        schema_version: REPORT_SCHEMA_VERSION,
        sample_rate_hz: config.sample_rate_hz,
        node_count: nodes.len(),
        edge_count: edge_alignments.len(),
        critical_path_latency_samples,
        critical_path_latency_ms: config.samples_to_ms(critical_path_latency_samples),
        total_compensation_samples,
        max_edge_compensation_samples,
        budget_samples: config.max_latency_budget_samples,
        budget_utilization_permille: compute_utilization_permille(
            critical_path_latency_samples,
            config.max_latency_budget_samples,
        ),
        over_budget,
        sidechain_balanced,
        bus_balanced,
    };

    Ok(PdcReport {
        graph_name: graph.name.clone(),
        summary,
        topo_order,
        nodes,
        edge_alignments,
        warnings,
    })
}

#[cfg(test)]
mod tests;

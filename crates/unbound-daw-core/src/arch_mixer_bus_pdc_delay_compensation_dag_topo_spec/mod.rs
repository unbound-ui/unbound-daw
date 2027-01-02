use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PdcError {
    EmptyNodeId,
    EmptyEdgeId,
    DuplicateNode {
        node_id: String,
    },
    DuplicateEdge {
        edge_id: String,
    },
    UnknownNode {
        node_id: String,
    },
    UnknownPlugin {
        node_id: String,
        plugin_id: String,
    },
    DuplicatePlugin {
        node_id: String,
        plugin_id: String,
    },
    SelfLoop {
        edge_id: String,
        node_id: String,
    },
    CycleDetected {
        cycle_nodes: Vec<String>,
        cycle_edges: Vec<String>,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidLowLatencyBudget {
        threshold_samples: u64,
    },
    LatencyOverflow {
        context: String,
    },
}

impl fmt::Display for PdcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyNodeId => write!(f, "节点标识不能为空"),
            Self::EmptyEdgeId => write!(f, "路由边标识不能为空"),
            Self::DuplicateNode { node_id } => {
                write!(f, "重复的调音台节点标识: {node_id}")
            }
            Self::DuplicateEdge { edge_id } => {
                write!(f, "重复的路由边标识: {edge_id}")
            }
            Self::UnknownNode { node_id } => {
                write!(f, "未找到调音台节点: {node_id}")
            }
            Self::UnknownPlugin { node_id, plugin_id } => {
                write!(f, "节点 {node_id} 上未找到插件: {plugin_id}")
            }
            Self::DuplicatePlugin { node_id, plugin_id } => {
                write!(f, "节点 {node_id} 上存在重复插件标识: {plugin_id}")
            }
            Self::SelfLoop { edge_id, node_id } => {
                write!(
                    f,
                    "检测到自环路由边 {edge_id}，起点与终点均为节点 {node_id}"
                )
            }
            Self::CycleDetected {
                cycle_nodes,
                cycle_edges,
            } => {
                write!(
                    f,
                    "检测到路由环路，涉及节点: [{}]，涉及边: [{}]",
                    cycle_nodes.join(" -> "),
                    cycle_edges.join(", ")
                )
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "无效的采样率: {sample_rate_hz} Hz，必须大于 0")
            }
            Self::InvalidLowLatencyBudget { threshold_samples } => {
                write!(f, "无效的低延迟阈值配置: {threshold_samples} 采样")
            }
            Self::LatencyOverflow { context } => {
                write!(f, "延迟累加发生整数溢出: {context}")
            }
        }
    }
}

impl Error for PdcError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NodeKind {
    AudioTrack,
    InstrumentTrack,
    AuxBus,
    GroupBus,
    VcaMaster,
    MasterOut,
}

impl NodeKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AudioTrack => "音频轨道",
            Self::InstrumentTrack => "乐器轨道",
            Self::AuxBus => "辅助总线",
            Self::GroupBus => "编组总线",
            Self::VcaMaster => "VCA 主控",
            Self::MasterOut => "主输出总线",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EdgeKind {
    MainAudio,
    AuxSendPreFader,
    AuxSendPostFader,
    SidechainKey,
}

impl EdgeKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MainAudio => "主音频路由",
            Self::AuxSendPreFader => "推子前辅助发送",
            Self::AuxSendPostFader => "推子后辅助发送",
            Self::SidechainKey => "侧链键入路",
        }
    }

    fn cut_preference(self) -> u8 {
        match self {
            Self::SidechainKey => 4,
            Self::AuxSendPostFader => 3,
            Self::AuxSendPreFader => 2,
            Self::MainAudio => 1,
        }
    }

    pub fn is_aux_send(self) -> bool {
        matches!(self, Self::AuxSendPreFader | Self::AuxSendPostFader)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PluginBypassReason {
    None,
    ManualBypass,
    LowLatencySingleExceeds,
    LowLatencyPathBudgetExceeded,
}

impl PluginBypassReason {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::None => "正常运行",
            Self::ManualBypass => "手动旁路",
            Self::LowLatencySingleExceeds => "低延迟模式：单插件延迟超阈值",
            Self::LowLatencyPathBudgetExceeded => "低延迟模式：路径累计延迟超预算",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginLatencySlot {
    pub plugin_id: String,
    pub display_name: String,
    pub latency_samples: u64,
    pub essential_for_monitoring: bool,
    pub manual_bypass: bool,
    pub low_latency_bypassed: bool,
    pub bypass_reason: PluginBypassReason,
}

impl PluginLatencySlot {
    pub fn new(
        plugin_id: impl Into<String>,
        display_name: impl Into<String>,
        latency_samples: u64,
        essential_for_monitoring: bool,
    ) -> Self {
        Self {
            plugin_id: plugin_id.into(),
            display_name: display_name.into(),
            latency_samples,
            essential_for_monitoring,
            manual_bypass: false,
            low_latency_bypassed: false,
            bypass_reason: PluginBypassReason::None,
        }
    }

    pub fn effective_latency_samples(&self) -> u64 {
        if self.manual_bypass || self.low_latency_bypassed {
            0
        } else {
            self.latency_samples
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MixerNode {
    pub node_id: String,
    pub display_name: String,
    pub kind: NodeKind,
    pub record_armed: bool,
    pub input_monitoring: bool,
    pub base_io_latency_samples: u64,
    pub manual_offset_samples: u64,
    pub plugins: Vec<PluginLatencySlot>,
}

impl MixerNode {
    pub fn new(
        node_id: impl Into<String>,
        display_name: impl Into<String>,
        kind: NodeKind,
        base_io_latency_samples: u64,
    ) -> Self {
        Self {
            node_id: node_id.into(),
            display_name: display_name.into(),
            kind,
            record_armed: false,
            input_monitoring: false,
            base_io_latency_samples,
            manual_offset_samples: 0,
            plugins: Vec::new(),
        }
    }

    pub fn add_plugin(&mut self, slot: PluginLatencySlot) -> Result<(), PdcError> {
        if self.plugins.iter().any(|p| p.plugin_id == slot.plugin_id) {
            return Err(PdcError::DuplicatePlugin {
                node_id: self.node_id.clone(),
                plugin_id: slot.plugin_id,
            });
        }
        self.plugins.push(slot);
        Ok(())
    }

    pub fn active_plugin_latency_samples(&self) -> Result<u64, PdcError> {
        let mut total = 0u64;
        for plugin in &self.plugins {
            total = total
                .checked_add(plugin.effective_latency_samples())
                .ok_or_else(|| PdcError::LatencyOverflow {
                    context: format!("节点 {} 插件延迟累加", self.node_id),
                })?;
        }
        Ok(total)
    }

    pub fn total_processing_latency_samples(&self) -> Result<u64, PdcError> {
        let plugin_total = self.active_plugin_latency_samples()?;
        self.base_io_latency_samples
            .checked_add(plugin_total)
            .and_then(|v| v.checked_add(self.manual_offset_samples))
            .ok_or_else(|| PdcError::LatencyOverflow {
                context: format!("节点 {} 总处理延迟累加", self.node_id),
            })
    }

    pub fn is_live_monitored(&self) -> bool {
        self.record_armed || self.input_monitoring
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoutingEdge {
    pub edge_id: String,
    pub from_node: String,
    pub to_node: String,
    pub kind: EdgeKind,
    pub edge_latency_samples: u64,
    pub priority: u32,
}

impl RoutingEdge {
    pub fn new(
        edge_id: impl Into<String>,
        from_node: impl Into<String>,
        to_node: impl Into<String>,
        kind: EdgeKind,
        edge_latency_samples: u64,
    ) -> Self {
        Self {
            edge_id: edge_id.into(),
            from_node: from_node.into(),
            to_node: to_node.into(),
            kind,
            edge_latency_samples,
            priority: 100,
        }
    }

    pub fn with_priority(mut self, priority: u32) -> Self {
        self.priority = priority;
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CycleDiagnostic {
    pub cycle_nodes: Vec<String>,
    pub cycle_edges: Vec<String>,
    pub suggested_cut_edge_id: String,
    pub reason_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CutEdgeRecord {
    pub edge_id: String,
    pub from_node: String,
    pub to_node: String,
    pub kind: EdgeKind,
    pub reason_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TruncatedGraphReport {
    pub kept_edges: Vec<String>,
    pub cut_edges: Vec<CutEdgeRecord>,
    pub topo_order: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TopoSortResult {
    pub order: Vec<String>,
    pub blocked_nodes: Vec<String>,
    pub cycles: Vec<CycleDiagnostic>,
}

impl TopoSortResult {
    pub fn is_dag(&self) -> bool {
        self.blocked_nodes.is_empty() && self.cycles.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BranchCompensationEntry {
    pub edge_id: String,
    pub from_node: String,
    pub to_node: String,
    pub kind: EdgeKind,
    pub source_output_latency_samples: u64,
    pub edge_latency_samples: u64,
    pub branch_arrival_samples: u64,
    pub target_aligned_arrival_samples: u64,
    pub inserted_delay_samples: u64,
    pub inserted_delay_ms: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeLatencySummary {
    pub node_id: String,
    pub incoming_edge_count: usize,
    pub max_upstream_arrival_samples: u64,
    pub node_processing_latency_samples: u64,
    pub total_output_latency_samples: u64,
    pub main_audio_arrival_samples: Option<u64>,
    pub sidechain_key_arrival_samples: Option<u64>,
    pub sidechain_compensation_samples: u64,
    pub aux_send_max_compensation_samples: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SidechainAlignmentRecord {
    pub target_node: String,
    pub sidechain_edge_id: String,
    pub from_node: String,
    pub raw_key_arrival_samples: u64,
    pub main_audio_arrival_samples: u64,
    pub inserted_key_delay_samples: u64,
    pub aligned_key_arrival_samples: u64,
    pub delta_before_comp_samples: i128,
    pub is_aligned: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuxSendAlignmentRecord {
    pub edge_id: String,
    pub from_node: String,
    pub to_node: String,
    pub pre_fader: bool,
    pub raw_arrival_samples: u64,
    pub bus_target_arrival_samples: u64,
    pub inserted_send_delay_samples: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PdcCompensationTable {
    pub topo_order: Vec<String>,
    pub node_summaries: BTreeMap<String, NodeLatencySummary>,
    pub branch_table: BTreeMap<String, BranchCompensationEntry>,
    pub sidechain_alignments: Vec<SidechainAlignmentRecord>,
    pub aux_send_alignments: Vec<AuxSendAlignmentRecord>,
    pub total_system_latency_samples: u64,
    pub total_system_latency_ms: f64,
    pub total_inserted_delay_samples: u64,
    pub fingerprint: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LowLatencyConfig {
    pub enabled: bool,
    pub plugin_threshold_samples: u64,
    pub path_budget_samples: u64,
    pub preserve_essential_plugins: bool,
    pub include_downstream_busses: bool,
}

impl LowLatencyConfig {
    pub fn default_recording(sample_rate_hz: u32) -> Result<Self, PdcError> {
        if sample_rate_hz == 0 {
            return Err(PdcError::InvalidSampleRate { sample_rate_hz });
        }
        let budget = u64::from(sample_rate_hz).saturating_mul(3) / 1000;
        let threshold = budget.max(64);
        Ok(Self {
            enabled: true,
            plugin_threshold_samples: threshold,
            path_budget_samples: threshold.saturating_mul(2),
            preserve_essential_plugins: true,
            include_downstream_busses: true,
        })
    }

    pub fn validate(&self) -> Result<(), PdcError> {
        if self.enabled && self.plugin_threshold_samples == 0 && self.path_budget_samples == 0 {
            return Err(PdcError::InvalidLowLatencyBudget {
                threshold_samples: self.plugin_threshold_samples,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BypassedPluginRecord {
    pub node_id: String,
    pub plugin_id: String,
    pub display_name: String,
    pub saved_latency_samples: u64,
    pub reason: PluginBypassReason,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LowLatencyPlan {
    pub monitored_nodes: BTreeSet<String>,
    pub affected_paths: BTreeSet<String>,
    pub bypassed_plugins: Vec<BypassedPluginRecord>,
    pub saved_latency_samples: u64,
    pub original_table: PdcCompensationTable,
    pub compensated_table: PdcCompensationTable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoutingGraph {
    sample_rate_hz: u32,
    pub nodes: BTreeMap<String, MixerNode>,
    pub edges: BTreeMap<String, RoutingEdge>,
}

impl RoutingGraph {
    pub fn new(sample_rate_hz: u32) -> Result<Self, PdcError> {
        if sample_rate_hz == 0 {
            return Err(PdcError::InvalidSampleRate { sample_rate_hz });
        }
        Ok(Self {
            sample_rate_hz,
            nodes: BTreeMap::new(),
            edges: BTreeMap::new(),
        })
    }

    pub fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    pub fn samples_to_ms(&self, samples: u64) -> f64 {
        (samples as f64) * 1000.0 / (self.sample_rate_hz as f64)
    }

    pub fn add_node(&mut self, node: MixerNode) -> Result<(), PdcError> {
        if node.node_id.trim().is_empty() {
            return Err(PdcError::EmptyNodeId);
        }
        if self.nodes.contains_key(&node.node_id) {
            return Err(PdcError::DuplicateNode {
                node_id: node.node_id,
            });
        }
        self.nodes.insert(node.node_id.clone(), node);
        Ok(())
    }

    pub fn add_edge(&mut self, edge: RoutingEdge) -> Result<(), PdcError> {
        if edge.edge_id.trim().is_empty() {
            return Err(PdcError::EmptyEdgeId);
        }
        if self.edges.contains_key(&edge.edge_id) {
            return Err(PdcError::DuplicateEdge {
                edge_id: edge.edge_id,
            });
        }
        if !self.nodes.contains_key(&edge.from_node) {
            return Err(PdcError::UnknownNode {
                node_id: edge.from_node,
            });
        }
        if !self.nodes.contains_key(&edge.to_node) {
            return Err(PdcError::UnknownNode {
                node_id: edge.to_node,
            });
        }
        if edge.from_node == edge.to_node {
            return Err(PdcError::SelfLoop {
                edge_id: edge.edge_id,
                node_id: edge.from_node,
            });
        }
        self.edges.insert(edge.edge_id.clone(), edge);
        Ok(())
    }

    pub fn set_record_armed(&mut self, node_id: &str, armed: bool) -> Result<(), PdcError> {
        let node = self
            .nodes
            .get_mut(node_id)
            .ok_or_else(|| PdcError::UnknownNode {
                node_id: node_id.to_owned(),
            })?;
        node.record_armed = armed;
        Ok(())
    }

    pub fn set_input_monitoring(
        &mut self,
        node_id: &str,
        monitoring: bool,
    ) -> Result<(), PdcError> {
        let node = self
            .nodes
            .get_mut(node_id)
            .ok_or_else(|| PdcError::UnknownNode {
                node_id: node_id.to_owned(),
            })?;
        node.input_monitoring = monitoring;
        Ok(())
    }

    fn adjacency_maps(&self) -> (BTreeMap<String, Vec<String>>, BTreeMap<String, Vec<String>>) {
        let mut outgoing: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut incoming: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for node_id in self.nodes.keys() {
            outgoing.insert(node_id.clone(), Vec::new());
            incoming.insert(node_id.clone(), Vec::new());
        }
        for (edge_id, edge) in &self.edges {
            if let Some(list) = outgoing.get_mut(&edge.from_node) {
                list.push(edge_id.clone());
            }
            if let Some(list) = incoming.get_mut(&edge.to_node) {
                list.push(edge_id.clone());
            }
        }
        (outgoing, incoming)
    }

    pub fn kahn_topological_sort(&self) -> TopoSortResult {
        let (outgoing, incoming) = self.adjacency_maps();
        let mut indegree: BTreeMap<String, usize> = BTreeMap::new();
        let mut ready: BTreeSet<String> = BTreeSet::new();

        for (node_id, inc) in &incoming {
            let deg = inc.len();
            indegree.insert(node_id.clone(), deg);
            if deg == 0 {
                ready.insert(node_id.clone());
            }
        }

        let mut order: Vec<String> = Vec::with_capacity(self.nodes.len());
        while let Some(current) = ready.pop_first() {
            order.push(current.clone());
            if let Some(out_edges) = outgoing.get(&current) {
                for edge_id in out_edges {
                    if let Some(edge) = self.edges.get(edge_id) {
                        if let Some(deg) = indegree.get_mut(&edge.to_node) {
                            *deg = deg.saturating_sub(1);
                            if *deg == 0 {
                                ready.insert(edge.to_node.clone());
                            }
                        }
                    }
                }
            }
        }

        let blocked_nodes: Vec<String> = indegree
            .into_iter()
            .filter_map(|(node_id, deg)| if deg > 0 { Some(node_id) } else { None })
            .collect();

        let cycles = if blocked_nodes.is_empty() {
            Vec::new()
        } else {
            self.detect_cycles_among(&blocked_nodes, &outgoing)
        };

        TopoSortResult {
            order,
            blocked_nodes,
            cycles,
        }
    }

    fn detect_cycles_among(
        &self,
        blocked_nodes: &[String],
        outgoing: &BTreeMap<String, Vec<String>>,
    ) -> Vec<CycleDiagnostic> {
        let blocked_set: BTreeSet<String> = blocked_nodes.iter().cloned().collect();
        let mut discovered_signatures: BTreeSet<String> = BTreeSet::new();
        let mut diagnostics: Vec<CycleDiagnostic> = Vec::new();
        let mut state: BTreeMap<String, u8> = BTreeMap::new();
        let mut node_stack: Vec<String> = Vec::new();
        let mut edge_stack: Vec<String> = Vec::new();

        for start in blocked_nodes {
            let visit_state = match state.get(start) {
                Some(&v) => v,
                None => 0,
            };
            if visit_state != 0 {
                continue;
            }
            self.dfs_find_cycles(
                start,
                &blocked_set,
                outgoing,
                &mut state,
                &mut node_stack,
                &mut edge_stack,
                &mut discovered_signatures,
                &mut diagnostics,
            );
        }

        diagnostics
    }

    #[allow(clippy::too_many_arguments)]
    fn dfs_find_cycles(
        &self,
        current: &str,
        blocked_set: &BTreeSet<String>,
        outgoing: &BTreeMap<String, Vec<String>>,
        state: &mut BTreeMap<String, u8>,
        node_stack: &mut Vec<String>,
        edge_stack: &mut Vec<String>,
        discovered_signatures: &mut BTreeSet<String>,
        diagnostics: &mut Vec<CycleDiagnostic>,
    ) {
        state.insert(current.to_owned(), 1);
        node_stack.push(current.to_owned());

        if let Some(out_edges) = outgoing.get(current) {
            for edge_id in out_edges {
                let Some(edge) = self.edges.get(edge_id) else {
                    continue;
                };
                if !blocked_set.contains(&edge.to_node) {
                    continue;
                }
                let next_state = match state.get(&edge.to_node) {
                    Some(&v) => v,
                    None => 0,
                };
                if next_state == 0 {
                    edge_stack.push(edge_id.clone());
                    self.dfs_find_cycles(
                        &edge.to_node,
                        blocked_set,
                        outgoing,
                        state,
                        node_stack,
                        edge_stack,
                        discovered_signatures,
                        diagnostics,
                    );
                    edge_stack.pop();
                } else if next_state == 1 {
                    if let Some(pos) = node_stack.iter().position(|n| n == &edge.to_node) {
                        let cycle_nodes = node_stack[pos..].to_vec();
                        let mut cycle_edges = edge_stack[pos..].to_vec();
                        cycle_edges.push(edge_id.clone());

                        let mut sorted_sig_edges = cycle_edges.clone();
                        sorted_sig_edges.sort();
                        let sig = sorted_sig_edges.join("|");
                        if discovered_signatures.insert(sig) {
                            let suggested_cut = self.select_cut_edge(&cycle_edges);
                            let reason_zh = match self.edges.get(&suggested_cut) {
                                Some(cut_edge) => format!(
                                    "优先截断{}边 {}（{} -> {}）以保留主干音频链路",
                                    cut_edge.kind.label_zh(),
                                    cut_edge.edge_id,
                                    cut_edge.from_node,
                                    cut_edge.to_node
                                ),
                                None => "截断环路中优先级最高的反馈边".to_owned(),
                            };
                            diagnostics.push(CycleDiagnostic {
                                cycle_nodes,
                                cycle_edges,
                                suggested_cut_edge_id: suggested_cut,
                                reason_zh,
                            });
                        }
                    }
                }
            }
        }

        node_stack.pop();
        state.insert(current.to_owned(), 2);
    }

    fn select_cut_edge(&self, cycle_edges: &[String]) -> String {
        let mut best_id = String::new();
        let mut best_key = (0u8, 0u32, String::new());
        for edge_id in cycle_edges {
            if let Some(edge) = self.edges.get(edge_id) {
                let candidate = (
                    edge.kind.cut_preference(),
                    edge.priority,
                    edge.edge_id.clone(),
                );
                if candidate > best_key {
                    best_key = candidate;
                    best_id = edge.edge_id.clone();
                }
            }
        }
        best_id
    }

    pub fn truncate_cycles_for_dag(&self) -> (RoutingGraph, TruncatedGraphReport) {
        let mut working = self.clone();
        let mut cut_edges: Vec<CutEdgeRecord> = Vec::new();

        loop {
            let topo = working.kahn_topological_sort();
            if topo.is_dag() {
                let kept_edges: Vec<String> = working.edges.keys().cloned().collect();
                let report = TruncatedGraphReport {
                    kept_edges,
                    cut_edges,
                    topo_order: topo.order,
                };
                return (working, report);
            }

            let cut_id = if let Some(first_cycle) = topo.cycles.first() {
                first_cycle.suggested_cut_edge_id.clone()
            } else {
                String::new()
            };

            if cut_id.is_empty() {
                let kept_edges: Vec<String> = working.edges.keys().cloned().collect();
                let report = TruncatedGraphReport {
                    kept_edges,
                    cut_edges,
                    topo_order: topo.order,
                };
                return (working, report);
            }

            if let Some(removed) = working.edges.remove(&cut_id) {
                cut_edges.push(CutEdgeRecord {
                    edge_id: removed.edge_id.clone(),
                    from_node: removed.from_node.clone(),
                    to_node: removed.to_node.clone(),
                    kind: removed.kind,
                    reason_zh: format!(
                        "检测到反馈环路，已截断{}边 {}（{} -> {}）",
                        removed.kind.label_zh(),
                        removed.edge_id,
                        removed.from_node,
                        removed.to_node
                    ),
                });
            }
        }
    }

    pub fn solve_pdc_delay_compensation(&self) -> Result<PdcCompensationTable, PdcError> {
        let topo = self.kahn_topological_sort();
        if !topo.is_dag() {
            let (cycle_nodes, cycle_edges) = match topo.cycles.first() {
                Some(c) => (c.cycle_nodes.clone(), c.cycle_edges.clone()),
                None => (topo.blocked_nodes.clone(), Vec::new()),
            };
            return Err(PdcError::CycleDetected {
                cycle_nodes,
                cycle_edges,
            });
        }

        let (_, incoming) = self.adjacency_maps();
        let mut node_summaries: BTreeMap<String, NodeLatencySummary> = BTreeMap::new();
        let mut branch_table: BTreeMap<String, BranchCompensationEntry> = BTreeMap::new();
        let mut sidechain_alignments: Vec<SidechainAlignmentRecord> = Vec::new();
        let mut aux_send_alignments: Vec<AuxSendAlignmentRecord> = Vec::new();
        let mut total_system_latency_samples = 0u64;
        let mut total_inserted_delay_samples = 0u64;

        for node_id in &topo.order {
            let node = self
                .nodes
                .get(node_id)
                .ok_or_else(|| PdcError::UnknownNode {
                    node_id: node_id.clone(),
                })?;
            let inc_edge_ids = match incoming.get(node_id) {
                Some(list) => list.as_slice(),
                None => &[],
            };

            let mut max_upstream_arrival = 0u64;
            let mut main_audio_arrival: Option<u64> = None;
            let mut sidechain_key_arrival: Option<u64> = None;
            let mut incoming_arrivals: Vec<(&RoutingEdge, u64, u64)> =
                Vec::with_capacity(inc_edge_ids.len());

            for edge_id in inc_edge_ids {
                let Some(edge) = self.edges.get(edge_id) else {
                    continue;
                };
                let src_out = match node_summaries.get(&edge.from_node) {
                    Some(s) => s.total_output_latency_samples,
                    None => 0,
                };
                let arrival = src_out
                    .checked_add(edge.edge_latency_samples)
                    .ok_or_else(|| PdcError::LatencyOverflow {
                        context: format!("路由边 {} 到达延迟累加", edge.edge_id),
                    })?;
                if arrival > max_upstream_arrival {
                    max_upstream_arrival = arrival;
                }
                match edge.kind {
                    EdgeKind::MainAudio => {
                        main_audio_arrival = Some(match main_audio_arrival {
                            Some(prev) => prev.max(arrival),
                            None => arrival,
                        });
                    }
                    EdgeKind::SidechainKey => {
                        sidechain_key_arrival = Some(match sidechain_key_arrival {
                            Some(prev) => prev.max(arrival),
                            None => arrival,
                        });
                    }
                    EdgeKind::AuxSendPreFader | EdgeKind::AuxSendPostFader => {}
                }
                incoming_arrivals.push((edge, src_out, arrival));
            }

            let mut sidechain_comp_max = 0u64;
            let mut aux_send_comp_max = 0u64;

            for (edge, src_out, arrival) in incoming_arrivals {
                let inserted_delay = max_upstream_arrival.saturating_sub(arrival);
                total_inserted_delay_samples = total_inserted_delay_samples
                    .checked_add(inserted_delay)
                    .ok_or_else(|| PdcError::LatencyOverflow {
                        context: "总补偿延迟统计".to_owned(),
                    })?;

                branch_table.insert(
                    edge.edge_id.clone(),
                    BranchCompensationEntry {
                        edge_id: edge.edge_id.clone(),
                        from_node: edge.from_node.clone(),
                        to_node: edge.to_node.clone(),
                        kind: edge.kind,
                        source_output_latency_samples: src_out,
                        edge_latency_samples: edge.edge_latency_samples,
                        branch_arrival_samples: arrival,
                        target_aligned_arrival_samples: max_upstream_arrival,
                        inserted_delay_samples: inserted_delay,
                        inserted_delay_ms: self.samples_to_ms(inserted_delay),
                    },
                );

                if edge.kind == EdgeKind::SidechainKey {
                    let ref_main = match main_audio_arrival {
                        Some(v) => v,
                        None => max_upstream_arrival,
                    };
                    let aligned_key = arrival.saturating_add(inserted_delay);
                    let delta = (arrival as i128) - (ref_main as i128);
                    sidechain_comp_max = sidechain_comp_max.max(inserted_delay);
                    sidechain_alignments.push(SidechainAlignmentRecord {
                        target_node: node_id.clone(),
                        sidechain_edge_id: edge.edge_id.clone(),
                        from_node: edge.from_node.clone(),
                        raw_key_arrival_samples: arrival,
                        main_audio_arrival_samples: ref_main,
                        inserted_key_delay_samples: inserted_delay,
                        aligned_key_arrival_samples: aligned_key,
                        delta_before_comp_samples: delta,
                        is_aligned: aligned_key == max_upstream_arrival,
                    });
                } else if edge.kind.is_aux_send() {
                    aux_send_comp_max = aux_send_comp_max.max(inserted_delay);
                    aux_send_alignments.push(AuxSendAlignmentRecord {
                        edge_id: edge.edge_id.clone(),
                        from_node: edge.from_node.clone(),
                        to_node: edge.to_node.clone(),
                        pre_fader: edge.kind == EdgeKind::AuxSendPreFader,
                        raw_arrival_samples: arrival,
                        bus_target_arrival_samples: max_upstream_arrival,
                        inserted_send_delay_samples: inserted_delay,
                    });
                }
            }

            let proc_latency = node.total_processing_latency_samples()?;
            let total_out = max_upstream_arrival
                .checked_add(proc_latency)
                .ok_or_else(|| PdcError::LatencyOverflow {
                    context: format!("节点 {} 输出总延迟累加", node_id),
                })?;

            if total_out > total_system_latency_samples {
                total_system_latency_samples = total_out;
            }

            node_summaries.insert(
                node_id.clone(),
                NodeLatencySummary {
                    node_id: node_id.clone(),
                    incoming_edge_count: inc_edge_ids.len(),
                    max_upstream_arrival_samples: max_upstream_arrival,
                    node_processing_latency_samples: proc_latency,
                    total_output_latency_samples: total_out,
                    main_audio_arrival_samples: main_audio_arrival,
                    sidechain_key_arrival_samples: sidechain_key_arrival,
                    sidechain_compensation_samples: sidechain_comp_max,
                    aux_send_max_compensation_samples: aux_send_comp_max,
                },
            );
        }

        let total_system_latency_ms = self.samples_to_ms(total_system_latency_samples);
        let fingerprint = compute_table_fingerprint(
            &topo.order,
            &node_summaries,
            &branch_table,
            total_system_latency_samples,
            total_inserted_delay_samples,
        );

        Ok(PdcCompensationTable {
            topo_order: topo.order,
            node_summaries,
            branch_table,
            sidechain_alignments,
            aux_send_alignments,
            total_system_latency_samples,
            total_system_latency_ms,
            total_inserted_delay_samples,
            fingerprint,
        })
    }

    pub fn collect_monitored_paths(
        &self,
        include_downstream_busses: bool,
    ) -> (BTreeSet<String>, BTreeSet<String>) {
        let (outgoing, _) = self.adjacency_maps();
        let mut monitored_nodes: BTreeSet<String> = BTreeSet::new();
        for (node_id, node) in &self.nodes {
            if node.is_live_monitored() {
                monitored_nodes.insert(node_id.clone());
            }
        }

        let mut affected_paths: BTreeSet<String> = monitored_nodes.clone();
        if include_downstream_busses {
            let mut queue: Vec<String> = monitored_nodes.iter().cloned().collect();
            while let Some(current) = queue.pop() {
                if let Some(out_edges) = outgoing.get(&current) {
                    for edge_id in out_edges {
                        if let Some(edge) = self.edges.get(edge_id) {
                            if affected_paths.insert(edge.to_node.clone()) {
                                queue.push(edge.to_node.clone());
                            }
                        }
                    }
                }
            }
        }

        (monitored_nodes, affected_paths)
    }

    pub fn apply_low_latency_mode(
        &mut self,
        config: &LowLatencyConfig,
    ) -> Result<LowLatencyPlan, PdcError> {
        config.validate()?;
        let original_table = self.solve_pdc_delay_compensation()?;

        if !config.enabled {
            return Ok(LowLatencyPlan {
                monitored_nodes: BTreeSet::new(),
                affected_paths: BTreeSet::new(),
                bypassed_plugins: Vec::new(),
                saved_latency_samples: 0,
                compensated_table: original_table.clone(),
                original_table,
            });
        }

        let (monitored_nodes, affected_paths) =
            self.collect_monitored_paths(config.include_downstream_busses);
        let mut bypassed_plugins: Vec<BypassedPluginRecord> = Vec::new();
        let mut saved_latency_samples = 0u64;

        for node_id in &original_table.topo_order {
            if !affected_paths.contains(node_id) {
                continue;
            }
            let Some(node) = self.nodes.get_mut(node_id) else {
                continue;
            };

            let mut cumulative_latency = node
                .base_io_latency_samples
                .saturating_add(node.manual_offset_samples);
            for plugin in &mut node.plugins {
                if plugin.manual_bypass || plugin.low_latency_bypassed {
                    continue;
                }
                if config.preserve_essential_plugins && plugin.essential_for_monitoring {
                    cumulative_latency = cumulative_latency.saturating_add(plugin.latency_samples);
                    continue;
                }

                let mut bypass_reason = PluginBypassReason::None;
                if plugin.latency_samples > config.plugin_threshold_samples {
                    bypass_reason = PluginBypassReason::LowLatencySingleExceeds;
                } else if config.path_budget_samples > 0
                    && cumulative_latency.saturating_add(plugin.latency_samples)
                        > config.path_budget_samples
                {
                    bypass_reason = PluginBypassReason::LowLatencyPathBudgetExceeded;
                }

                if bypass_reason != PluginBypassReason::None {
                    plugin.low_latency_bypassed = true;
                    plugin.bypass_reason = bypass_reason;
                    saved_latency_samples =
                        saved_latency_samples.saturating_add(plugin.latency_samples);
                    bypassed_plugins.push(BypassedPluginRecord {
                        node_id: node_id.clone(),
                        plugin_id: plugin.plugin_id.clone(),
                        display_name: plugin.display_name.clone(),
                        saved_latency_samples: plugin.latency_samples,
                        reason: bypass_reason,
                    });
                } else {
                    cumulative_latency = cumulative_latency.saturating_add(plugin.latency_samples);
                }
            }
        }

        let compensated_table = self.solve_pdc_delay_compensation()?;

        Ok(LowLatencyPlan {
            monitored_nodes,
            affected_paths,
            bypassed_plugins,
            saved_latency_samples,
            original_table,
            compensated_table,
        })
    }

    pub fn restore_low_latency_bypasses(
        &mut self,
        plan: &LowLatencyPlan,
    ) -> Result<usize, PdcError> {
        let mut restored = 0usize;
        for record in &plan.bypassed_plugins {
            let node =
                self.nodes
                    .get_mut(&record.node_id)
                    .ok_or_else(|| PdcError::UnknownNode {
                        node_id: record.node_id.clone(),
                    })?;
            let plugin = node
                .plugins
                .iter_mut()
                .find(|p| p.plugin_id == record.plugin_id)
                .ok_or_else(|| PdcError::UnknownPlugin {
                    node_id: record.node_id.clone(),
                    plugin_id: record.plugin_id.clone(),
                })?;
            if plugin.low_latency_bypassed {
                plugin.low_latency_bypassed = false;
                plugin.bypass_reason = if plugin.manual_bypass {
                    PluginBypassReason::ManualBypass
                } else {
                    PluginBypassReason::None
                };
                restored += 1;
            }
        }
        Ok(restored)
    }
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
}

fn compute_table_fingerprint(
    topo_order: &[String],
    node_summaries: &BTreeMap<String, NodeLatencySummary>,
    branch_table: &BTreeMap<String, BranchCompensationEntry>,
    total_system_latency_samples: u64,
    total_inserted_delay_samples: u64,
) -> String {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for node_id in topo_order {
        fnv1a_update(&mut hash, node_id.as_bytes());
        fnv1a_update(&mut hash, b";");
        if let Some(summary) = node_summaries.get(node_id) {
            fnv1a_update(
                &mut hash,
                &summary.max_upstream_arrival_samples.to_le_bytes(),
            );
            fnv1a_update(
                &mut hash,
                &summary.total_output_latency_samples.to_le_bytes(),
            );
        }
    }
    for (edge_id, entry) in branch_table {
        fnv1a_update(&mut hash, edge_id.as_bytes());
        fnv1a_update(&mut hash, b"=");
        fnv1a_update(&mut hash, &entry.inserted_delay_samples.to_le_bytes());
    }
    fnv1a_update(&mut hash, &total_system_latency_samples.to_le_bytes());
    fnv1a_update(&mut hash, &total_inserted_delay_samples.to_le_bytes());
    format!("pdc-dag-v1:{hash:016x}")
}

#[cfg(test)]
mod tests;

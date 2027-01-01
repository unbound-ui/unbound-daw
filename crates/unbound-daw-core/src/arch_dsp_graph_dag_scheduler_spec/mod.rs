use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[cfg(test)]
mod tests;

const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x100000001b3;
const HIGH_PDC_WARNING_THRESHOLD_PERCENT: u64 = 80;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PortId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EdgeId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BufferSlotId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PortDirection {
    Input,
    Output,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SignalKind {
    Audio,
    Control,
    Sidechain,
    Midi,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum DspNodeKind {
    InputBus,
    AudioTrack,
    Instrument,
    Effect,
    SendBus,
    ReturnBus,
    SidechainTap,
    MasterBus,
    DelayCompensation,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum BypassLatencyPolicy {
    ZeroWhenBypassed,
    PreserveReportedLatency,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DspPortSpec {
    pub port_id: PortId,
    pub name: String,
    pub direction: PortDirection,
    pub signal_kind: SignalKind,
    pub channel_count: u16,
}

impl DspPortSpec {
    pub fn new(
        port_id: PortId,
        name: impl Into<String>,
        direction: PortDirection,
        signal_kind: SignalKind,
        channel_count: u16,
    ) -> Self {
        Self {
            port_id,
            name: name.into(),
            direction,
            signal_kind,
            channel_count,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DspNodeSpec {
    pub node_id: NodeId,
    pub label: String,
    pub kind: DspNodeKind,
    pub ports: Vec<DspPortSpec>,
    pub plugin_latency_samples: u32,
    pub estimated_cost_micros: u32,
    pub bypassed: bool,
    pub allows_in_place: bool,
}

impl DspNodeSpec {
    pub fn new(
        node_id: NodeId,
        label: impl Into<String>,
        kind: DspNodeKind,
        ports: Vec<DspPortSpec>,
        plugin_latency_samples: u32,
        estimated_cost_micros: u32,
    ) -> Self {
        Self {
            node_id,
            label: label.into(),
            kind,
            ports,
            plugin_latency_samples,
            estimated_cost_micros,
            bypassed: false,
            allows_in_place: false,
        }
    }

    pub fn with_bypassed(mut self, bypassed: bool) -> Self {
        self.bypassed = bypassed;
        self
    }

    pub fn with_in_place(mut self, allows_in_place: bool) -> Self {
        self.allows_in_place = allows_in_place;
        self
    }

    pub fn effective_latency_samples(&self, policy: BypassLatencyPolicy) -> u32 {
        if self.bypassed {
            match policy {
                BypassLatencyPolicy::ZeroWhenBypassed => 0,
                BypassLatencyPolicy::PreserveReportedLatency => self.plugin_latency_samples,
            }
        } else {
            self.plugin_latency_samples
        }
    }

    pub fn find_port(&self, port_id: PortId) -> Option<&DspPortSpec> {
        self.ports.iter().find(|port| port.port_id == port_id)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DspEdgeSpec {
    pub edge_id: EdgeId,
    pub from_node: NodeId,
    pub from_port: PortId,
    pub to_node: NodeId,
    pub to_port: PortId,
    pub gain_db_milli: i32,
    pub is_sidechain: bool,
}

impl DspEdgeSpec {
    pub fn new(
        edge_id: EdgeId,
        from_node: NodeId,
        from_port: PortId,
        to_node: NodeId,
        to_port: PortId,
    ) -> Self {
        Self {
            edge_id,
            from_node,
            from_port,
            to_node,
            to_port,
            gain_db_milli: 0,
            is_sidechain: false,
        }
    }

    pub fn with_gain_db_milli(mut self, gain_db_milli: i32) -> Self {
        self.gain_db_milli = gain_db_milli;
        self
    }

    pub fn with_sidechain(mut self, is_sidechain: bool) -> Self {
        self.is_sidechain = is_sidechain;
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SchedulerConfig {
    pub sample_rate_hz: u32,
    pub block_size_frames: u32,
    pub max_parallel_workers: usize,
    pub max_allowed_pdc_samples: u32,
    pub bypass_latency_policy: BypassLatencyPolicy,
    pub enable_in_place_reuse: bool,
}

impl Default for SchedulerConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000,
            block_size_frames: 256,
            max_parallel_workers: 4,
            max_allowed_pdc_samples: 48_000,
            bypass_latency_policy: BypassLatencyPolicy::ZeroWhenBypassed,
            enable_in_place_reuse: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SchedulerError {
    InvalidConfig {
        message: String,
    },
    EmptyGraph {
        message: String,
    },
    DuplicateNode {
        node_id: NodeId,
        message: String,
    },
    DuplicatePort {
        node_id: NodeId,
        port_id: PortId,
        message: String,
    },
    InvalidNodeSpec {
        node_id: NodeId,
        message: String,
    },
    DuplicateEdge {
        edge_id: EdgeId,
        message: String,
    },
    MissingEndpoint {
        edge_id: EdgeId,
        node_id: NodeId,
        port_id: Option<PortId>,
        message: String,
    },
    IncompatibleConnection {
        edge_id: EdgeId,
        message: String,
    },
    FeedbackCycleDetected {
        cycle_nodes: Vec<NodeId>,
        cycle_edges: Vec<EdgeId>,
        message: String,
    },
    LatencyOverflow {
        node_id: NodeId,
        message: String,
    },
    PdcBudgetExceeded {
        actual_samples: u32,
        max_allowed_samples: u32,
        message: String,
    },
    InvariantViolation {
        message: String,
    },
}

impl SchedulerError {
    pub fn message(&self) -> &str {
        match self {
            Self::InvalidConfig { message }
            | Self::EmptyGraph { message }
            | Self::DuplicateNode { message, .. }
            | Self::DuplicatePort { message, .. }
            | Self::InvalidNodeSpec { message, .. }
            | Self::DuplicateEdge { message, .. }
            | Self::MissingEndpoint { message, .. }
            | Self::IncompatibleConnection { message, .. }
            | Self::FeedbackCycleDetected { message, .. }
            | Self::LatencyOverflow { message, .. }
            | Self::PdcBudgetExceeded { message, .. }
            | Self::InvariantViolation { message } => message.as_str(),
        }
    }
}

impl fmt::Display for SchedulerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl std::error::Error for SchedulerError {}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DspGraphTopology {
    nodes: BTreeMap<NodeId, DspNodeSpec>,
    edges: BTreeMap<EdgeId, DspEdgeSpec>,
}

impl DspGraphTopology {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_node(&mut self, node: DspNodeSpec) -> Result<(), SchedulerError> {
        if self.nodes.contains_key(&node.node_id) {
            return Err(SchedulerError::DuplicateNode {
                node_id: node.node_id,
                message: format!("节点标识 {} 重复定义，无法添加到处理图。", node.node_id.0),
            });
        }
        validate_node_spec(&node)?;
        self.nodes.insert(node.node_id, node);
        Ok(())
    }

    pub fn add_edge(&mut self, edge: DspEdgeSpec) -> Result<(), SchedulerError> {
        if self.edges.contains_key(&edge.edge_id) {
            return Err(SchedulerError::DuplicateEdge {
                edge_id: edge.edge_id,
                message: format!("连线标识 {} 重复定义，无法添加到处理图。", edge.edge_id.0),
            });
        }
        validate_edge_against_nodes(&self.nodes, &edge)?;
        self.edges.insert(edge.edge_id, edge);
        Ok(())
    }

    pub fn remove_node(&mut self, node_id: NodeId) -> Option<DspNodeSpec> {
        let removed = self.nodes.remove(&node_id);
        if removed.is_some() {
            let stale_edges: Vec<EdgeId> = self
                .edges
                .iter()
                .filter(|(_, edge)| edge.from_node == node_id || edge.to_node == node_id)
                .map(|(edge_id, _)| *edge_id)
                .collect();
            for edge_id in stale_edges {
                self.edges.remove(&edge_id);
            }
        }
        removed
    }

    pub fn remove_edge(&mut self, edge_id: EdgeId) -> Option<DspEdgeSpec> {
        self.edges.remove(&edge_id)
    }

    pub fn nodes(&self) -> &BTreeMap<NodeId, DspNodeSpec> {
        &self.nodes
    }

    pub fn edges(&self) -> &BTreeMap<EdgeId, DspEdgeSpec> {
        &self.edges
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    pub fn edge_count(&self) -> usize {
        self.edges.len()
    }

    pub fn validate_structure(&self) -> Result<(), SchedulerError> {
        if self.nodes.is_empty() {
            return Err(SchedulerError::EmptyGraph {
                message: String::from("音频处理图为空，至少需要包含一个有效节点。"),
            });
        }
        for node in self.nodes.values() {
            validate_node_spec(node)?;
        }
        for edge in self.edges.values() {
            validate_edge_against_nodes(&self.nodes, edge)?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExecutionWave {
    pub wave_index: usize,
    pub nodes: Vec<NodeId>,
    pub estimated_total_cost_micros: u64,
    pub estimated_max_node_cost_micros: u32,
    pub effective_worker_slots: usize,
    pub estimated_wave_wall_micros: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NodePdcState {
    pub node_id: NodeId,
    pub wave_index: usize,
    pub effective_latency_samples: u32,
    pub arrival_latency_samples: u32,
    pub completion_latency_samples: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DelayLineAllocation {
    pub edge_id: EdgeId,
    pub from_node: NodeId,
    pub to_node: NodeId,
    pub delay_samples: u32,
    pub delay_ms_thousandths: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CriticalPathReport {
    pub nodes: Vec<NodeId>,
    pub total_weight: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct VirtualBufferKey {
    pub node_id: NodeId,
    pub port_id: PortId,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct BufferPoolClass {
    pub signal_kind: SignalKind,
    pub channel_count: u16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BufferSlotAssignment {
    pub buffer_key: VirtualBufferKey,
    pub pool_class: BufferPoolClass,
    pub slot_id: BufferSlotId,
    pub def_wave: usize,
    pub last_use_wave: usize,
    pub reused_in_place_from: Option<VirtualBufferKey>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BufferPoolPlan {
    pub slot_assignments: BTreeMap<VirtualBufferKey, BufferSlotAssignment>,
    pub pool_peak_slots: BTreeMap<BufferPoolClass, usize>,
    pub total_virtual_buffers: usize,
    pub total_physical_slots: usize,
    pub in_place_reused_count: usize,
    pub reuse_ratio_milli: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScheduleDiagnostic {
    pub severity: DiagnosticSeverity,
    pub code: String,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SchedulePlanSnapshot {
    pub config: SchedulerConfig,
    pub topological_order: Vec<NodeId>,
    pub waves: Vec<ExecutionWave>,
    pub node_pdc_states: BTreeMap<NodeId, NodePdcState>,
    pub delay_lines: Vec<DelayLineAllocation>,
    pub sink_alignment_samples: BTreeMap<NodeId, u32>,
    pub max_graph_latency_samples: u32,
    pub max_graph_latency_ms_thousandths: u64,
    pub latency_critical_path: CriticalPathReport,
    pub compute_critical_path: CriticalPathReport,
    pub total_serial_compute_micros: u64,
    pub estimated_parallel_wall_micros: u64,
    pub parallelism_speedup_milli: u32,
    pub buffer_pool_plan: BufferPoolPlan,
    pub deterministic_fingerprint: u64,
    pub diagnostics: Vec<ScheduleDiagnostic>,
}

impl SchedulePlanSnapshot {
    pub fn render_chinese_summary(&self) -> String {
        let mut lines = Vec::new();
        lines.push(format!(
            "音频图调度快照：节点数={}，并行分层数={}，总延迟={} 样本（{}.{:03} 毫秒）",
            self.topological_order.len(),
            self.waves.len(),
            self.max_graph_latency_samples,
            self.max_graph_latency_ms_thousandths / 1000,
            self.max_graph_latency_ms_thousandths % 1000
        ));
        lines.push(format!(
            "延迟补偿线数={}，物理缓冲槽位={}/{}（原地复用={}，复用率={}.{}%）",
            self.delay_lines.len(),
            self.buffer_pool_plan.total_physical_slots,
            self.buffer_pool_plan.total_virtual_buffers,
            self.buffer_pool_plan.in_place_reused_count,
            self.buffer_pool_plan.reuse_ratio_milli / 10,
            self.buffer_pool_plan.reuse_ratio_milli % 10
        ));
        lines.push(format!(
            "计算开销：串行={} 微秒，并行估算={} 微秒，加速比={}.{:03}x，指纹={:016x}",
            self.total_serial_compute_micros,
            self.estimated_parallel_wall_micros,
            self.parallelism_speedup_milli / 1000,
            self.parallelism_speedup_milli % 1000,
            self.deterministic_fingerprint
        ));
        for diag in &self.diagnostics {
            let level = match diag.severity {
                DiagnosticSeverity::Info => "提示",
                DiagnosticSeverity::Warning => "告警",
            };
            lines.push(format!("[{}][{}] {}", level, diag.code, diag.message));
        }
        lines.join("\n")
    }

    pub fn verify_invariants(&self, graph: &DspGraphTopology) -> Result<(), SchedulerError> {
        if self.topological_order.len() != graph.node_count() {
            return Err(SchedulerError::InvariantViolation {
                message: String::from("拓扑排序节点数与处理图节点总数不一致。"),
            });
        }

        let mut node_pos = BTreeMap::new();
        for (idx, node_id) in self.topological_order.iter().enumerate() {
            if node_pos.insert(*node_id, idx).is_some() {
                return Err(SchedulerError::InvariantViolation {
                    message: format!("拓扑排序中出现重复节点 {}。", node_id.0),
                });
            }
        }

        let mut node_wave = BTreeMap::new();
        for wave in &self.waves {
            for node_id in &wave.nodes {
                if node_wave.insert(*node_id, wave.wave_index).is_some() {
                    return Err(SchedulerError::InvariantViolation {
                        message: format!("并行分层计划中出现重复节点 {}。", node_id.0),
                    });
                }
            }
        }
        if node_wave.len() != graph.node_count() {
            return Err(SchedulerError::InvariantViolation {
                message: String::from("并行分层计划未覆盖处理图全部节点。"),
            });
        }

        let delay_map: BTreeMap<EdgeId, u32> = self
            .delay_lines
            .iter()
            .map(|item| (item.edge_id, item.delay_samples))
            .collect();

        for edge in graph.edges().values() {
            let from_pos = match node_pos.get(&edge.from_node) {
                Some(pos) => *pos,
                None => {
                    return Err(SchedulerError::InvariantViolation {
                        message: format!("连线 {} 的上游节点缺失。", edge.edge_id.0),
                    });
                }
            };
            let to_pos = match node_pos.get(&edge.to_node) {
                Some(pos) => *pos,
                None => {
                    return Err(SchedulerError::InvariantViolation {
                        message: format!("连线 {} 的下游节点缺失。", edge.edge_id.0),
                    });
                }
            };
            if from_pos >= to_pos {
                return Err(SchedulerError::InvariantViolation {
                    message: format!(
                        "拓扑序违背依赖约束：连线 {} 要求节点 {} 先于节点 {}。",
                        edge.edge_id.0, edge.from_node.0, edge.to_node.0
                    ),
                });
            }

            let from_wave = match node_wave.get(&edge.from_node) {
                Some(w) => *w,
                None => {
                    return Err(SchedulerError::InvariantViolation {
                        message: format!("连线 {} 上游节点缺少层级信息。", edge.edge_id.0),
                    });
                }
            };
            let to_wave = match node_wave.get(&edge.to_node) {
                Some(w) => *w,
                None => {
                    return Err(SchedulerError::InvariantViolation {
                        message: format!("连线 {} 下游节点缺少层级信息。", edge.edge_id.0),
                    });
                }
            };
            if from_wave >= to_wave {
                return Err(SchedulerError::InvariantViolation {
                    message: format!(
                        "分层约束违背：连线 {} 上游层级 {} 不小于下游层级 {}。",
                        edge.edge_id.0, from_wave, to_wave
                    ),
                });
            }

            let from_pdc = match self.node_pdc_states.get(&edge.from_node) {
                Some(state) => state,
                None => {
                    return Err(SchedulerError::InvariantViolation {
                        message: format!("节点 {} 缺少延迟补偿状态。", edge.from_node.0),
                    });
                }
            };
            let to_pdc = match self.node_pdc_states.get(&edge.to_node) {
                Some(state) => state,
                None => {
                    return Err(SchedulerError::InvariantViolation {
                        message: format!("节点 {} 缺少延迟补偿状态。", edge.to_node.0),
                    });
                }
            };
            let comp = delay_map.get(&edge.edge_id).copied().map_or(0, |v| v);
            let aligned = from_pdc.completion_latency_samples.checked_add(comp);
            if aligned != Some(to_pdc.arrival_latency_samples) {
                return Err(SchedulerError::InvariantViolation {
                    message: format!(
                        "连线 {} 的延迟补偿未与下游节点 {} 的到达延迟对齐。",
                        edge.edge_id.0, edge.to_node.0
                    ),
                });
            }
        }

        verify_buffer_pool_non_interference(&self.buffer_pool_plan)?;
        Ok(())
    }
}

pub struct DspGraphDagScheduler;

impl DspGraphDagScheduler {
    pub fn compile_schedule(
        graph: &DspGraphTopology,
        config: &SchedulerConfig,
    ) -> Result<SchedulePlanSnapshot, SchedulerError> {
        validate_config(config)?;
        graph.validate_structure()?;

        let adjacency = build_adjacency(graph);
        let (topological_order, wave_buckets) = run_kahn_topological_waves(graph, &adjacency)?;
        let node_wave = build_node_wave_map(&wave_buckets);

        let waves = build_execution_waves(graph, &wave_buckets, config.max_parallel_workers);
        let (
            node_pdc_states,
            delay_lines,
            sink_alignment_samples,
            max_graph_latency_samples,
            max_graph_latency_ms_thousandths,
        ) = compute_pdc_plan(graph, &adjacency, &topological_order, &node_wave, config)?;

        let latency_critical_path =
            compute_latency_critical_path(graph, &adjacency, &topological_order, &node_pdc_states);
        let compute_critical_path =
            compute_cpu_critical_path(graph, &adjacency, &topological_order);

        let total_serial_compute_micros: u64 = graph
            .nodes()
            .values()
            .map(|node| u64::from(node.estimated_cost_micros))
            .sum();
        let estimated_parallel_wall_micros: u64 = waves
            .iter()
            .map(|wave| wave.estimated_wave_wall_micros)
            .sum();
        let parallelism_speedup_milli = if estimated_parallel_wall_micros == 0 {
            1000
        } else {
            let scaled =
                total_serial_compute_micros.saturating_mul(1000) / estimated_parallel_wall_micros;
            u32::try_from(scaled).map_or(u32::MAX, |val| val)
        };

        let buffer_pool_plan = compute_buffer_pool_coloring(
            graph,
            &adjacency,
            &topological_order,
            &node_wave,
            config.enable_in_place_reuse,
        );

        let diagnostics =
            build_diagnostics(graph, &adjacency, &waves, max_graph_latency_samples, config);

        let deterministic_fingerprint = compute_plan_fingerprint(
            config,
            &topological_order,
            &waves,
            &node_pdc_states,
            &delay_lines,
            &sink_alignment_samples,
            &buffer_pool_plan,
        );

        let snapshot = SchedulePlanSnapshot {
            config: config.clone(),
            topological_order,
            waves,
            node_pdc_states,
            delay_lines,
            sink_alignment_samples,
            max_graph_latency_samples,
            max_graph_latency_ms_thousandths,
            latency_critical_path,
            compute_critical_path,
            total_serial_compute_micros,
            estimated_parallel_wall_micros,
            parallelism_speedup_milli,
            buffer_pool_plan,
            deterministic_fingerprint,
            diagnostics,
        };

        snapshot.verify_invariants(graph)?;
        Ok(snapshot)
    }
}

struct GraphAdjacency {
    outgoing_edges: BTreeMap<NodeId, Vec<EdgeId>>,
    incoming_edges: BTreeMap<NodeId, Vec<EdgeId>>,
}

fn validate_config(config: &SchedulerConfig) -> Result<(), SchedulerError> {
    if config.sample_rate_hz == 0 {
        return Err(SchedulerError::InvalidConfig {
            message: String::from("采样率必须大于 0 赫兹。"),
        });
    }
    if config.block_size_frames == 0 {
        return Err(SchedulerError::InvalidConfig {
            message: String::from("音频块帧数必须大于 0。"),
        });
    }
    if config.max_parallel_workers == 0 {
        return Err(SchedulerError::InvalidConfig {
            message: String::from("并行工作线程上限必须至少为 1。"),
        });
    }
    Ok(())
}

fn validate_node_spec(node: &DspNodeSpec) -> Result<(), SchedulerError> {
    if node.label.trim().is_empty() {
        return Err(SchedulerError::InvalidNodeSpec {
            node_id: node.node_id,
            message: format!("节点 {} 的名称不能为空。", node.node_id.0),
        });
    }
    let mut seen_ports = BTreeSet::new();
    for port in &node.ports {
        if !seen_ports.insert(port.port_id) {
            return Err(SchedulerError::DuplicatePort {
                node_id: node.node_id,
                port_id: port.port_id,
                message: format!(
                    "节点 {} 存在重复端口标识 {}。",
                    node.node_id.0, port.port_id.0
                ),
            });
        }
        if port.name.trim().is_empty() {
            return Err(SchedulerError::InvalidNodeSpec {
                node_id: node.node_id,
                message: format!(
                    "节点 {} 的端口 {} 名称不能为空。",
                    node.node_id.0, port.port_id.0
                ),
            });
        }
        let requires_channels =
            matches!(port.signal_kind, SignalKind::Audio | SignalKind::Sidechain);
        if requires_channels && port.channel_count == 0 {
            return Err(SchedulerError::InvalidNodeSpec {
                node_id: node.node_id,
                message: format!(
                    "节点 {} 的音频或侧链端口 {} 声道数必须大于 0。",
                    node.node_id.0, port.port_id.0
                ),
            });
        }
    }
    Ok(())
}

fn validate_edge_against_nodes(
    nodes: &BTreeMap<NodeId, DspNodeSpec>,
    edge: &DspEdgeSpec,
) -> Result<(), SchedulerError> {
    let from_node = match nodes.get(&edge.from_node) {
        Some(node) => node,
        None => {
            return Err(SchedulerError::MissingEndpoint {
                edge_id: edge.edge_id,
                node_id: edge.from_node,
                port_id: None,
                message: format!(
                    "连线 {} 引用了不存在的上游节点 {}。",
                    edge.edge_id.0, edge.from_node.0
                ),
            });
        }
    };
    let to_node = match nodes.get(&edge.to_node) {
        Some(node) => node,
        None => {
            return Err(SchedulerError::MissingEndpoint {
                edge_id: edge.edge_id,
                node_id: edge.to_node,
                port_id: None,
                message: format!(
                    "连线 {} 引用了不存在的下游节点 {}。",
                    edge.edge_id.0, edge.to_node.0
                ),
            });
        }
    };

    let from_port = match from_node.find_port(edge.from_port) {
        Some(port) => port,
        None => {
            return Err(SchedulerError::MissingEndpoint {
                edge_id: edge.edge_id,
                node_id: edge.from_node,
                port_id: Some(edge.from_port),
                message: format!(
                    "连线 {} 引用了上游节点 {} 不存在的端口 {}。",
                    edge.edge_id.0, edge.from_node.0, edge.from_port.0
                ),
            });
        }
    };
    let to_port = match to_node.find_port(edge.to_port) {
        Some(port) => port,
        None => {
            return Err(SchedulerError::MissingEndpoint {
                edge_id: edge.edge_id,
                node_id: edge.to_node,
                port_id: Some(edge.to_port),
                message: format!(
                    "连线 {} 引用了下游节点 {} 不存在的端口 {}。",
                    edge.edge_id.0, edge.to_node.0, edge.to_port.0
                ),
            });
        }
    };

    if from_port.direction != PortDirection::Output {
        return Err(SchedulerError::IncompatibleConnection {
            edge_id: edge.edge_id,
            message: format!(
                "连线 {} 的上游端口 {} 不是输出端口。",
                edge.edge_id.0, edge.from_port.0
            ),
        });
    }
    if to_port.direction != PortDirection::Input {
        return Err(SchedulerError::IncompatibleConnection {
            edge_id: edge.edge_id,
            message: format!(
                "连线 {} 的下游端口 {} 不是输入端口。",
                edge.edge_id.0, edge.to_port.0
            ),
        });
    }

    let signal_compatible = if from_port.signal_kind == to_port.signal_kind {
        true
    } else {
        from_port.signal_kind == SignalKind::Audio && to_port.signal_kind == SignalKind::Sidechain
    };
    if !signal_compatible {
        return Err(SchedulerError::IncompatibleConnection {
            edge_id: edge.edge_id,
            message: format!("连线 {} 的信号类型不兼容，无法建立连接。", edge.edge_id.0),
        });
    }

    let check_channels = matches!(
        from_port.signal_kind,
        SignalKind::Audio | SignalKind::Sidechain
    );
    if check_channels && from_port.channel_count != to_port.channel_count {
        return Err(SchedulerError::IncompatibleConnection {
            edge_id: edge.edge_id,
            message: format!(
                "连线 {} 声道数不匹配：上游 {} 声道，下游 {} 声道。",
                edge.edge_id.0, from_port.channel_count, to_port.channel_count
            ),
        });
    }

    Ok(())
}

fn build_adjacency(graph: &DspGraphTopology) -> GraphAdjacency {
    let mut outgoing_edges: BTreeMap<NodeId, Vec<EdgeId>> = BTreeMap::new();
    let mut incoming_edges: BTreeMap<NodeId, Vec<EdgeId>> = BTreeMap::new();
    for node_id in graph.nodes().keys() {
        outgoing_edges.insert(*node_id, Vec::new());
        incoming_edges.insert(*node_id, Vec::new());
    }
    for (edge_id, edge) in graph.edges() {
        if let Some(list) = outgoing_edges.get_mut(&edge.from_node) {
            list.push(*edge_id);
        }
        if let Some(list) = incoming_edges.get_mut(&edge.to_node) {
            list.push(*edge_id);
        }
    }
    GraphAdjacency {
        outgoing_edges,
        incoming_edges,
    }
}

fn run_kahn_topological_waves(
    graph: &DspGraphTopology,
    adjacency: &GraphAdjacency,
) -> Result<(Vec<NodeId>, Vec<Vec<NodeId>>), SchedulerError> {
    for (edge_id, edge) in graph.edges() {
        if edge.from_node == edge.to_node {
            let cycle_nodes = vec![edge.from_node, edge.to_node];
            let cycle_edges = vec![*edge_id];
            return Err(SchedulerError::FeedbackCycleDetected {
                message: format!(
                    "检测到自环反馈回路：节点 {} 通过连线 {} 指向自身，调度器已合法拒绝。",
                    edge.from_node.0, edge_id.0
                ),
                cycle_nodes,
                cycle_edges,
            });
        }
    }

    let mut in_degree: BTreeMap<NodeId, usize> = BTreeMap::new();
    let mut current_ready: BTreeSet<NodeId> = BTreeSet::new();
    for node_id in graph.nodes().keys() {
        let deg = adjacency.incoming_edges.get(node_id).map_or(0, Vec::len);
        in_degree.insert(*node_id, deg);
        if deg == 0 {
            current_ready.insert(*node_id);
        }
    }

    let mut topological_order = Vec::with_capacity(graph.node_count());
    let mut waves: Vec<Vec<NodeId>> = Vec::new();
    let mut visited = BTreeSet::new();

    while !current_ready.is_empty() {
        let wave_nodes: Vec<NodeId> = current_ready.iter().copied().collect();
        current_ready.clear();
        let mut next_ready = BTreeSet::new();

        for node_id in &wave_nodes {
            visited.insert(*node_id);
            topological_order.push(*node_id);
            if let Some(out_edges) = adjacency.outgoing_edges.get(node_id) {
                for edge_id in out_edges {
                    if let Some(edge) = graph.edges().get(edge_id) {
                        if let Some(deg) = in_degree.get_mut(&edge.to_node) {
                            *deg = deg.saturating_sub(1);
                            if *deg == 0 {
                                next_ready.insert(edge.to_node);
                            }
                        }
                    }
                }
            }
        }

        waves.push(wave_nodes);
        current_ready = next_ready;
    }

    if topological_order.len() != graph.node_count() {
        let (cycle_nodes, cycle_edges) = extract_canonical_cycle(graph, adjacency, &visited);
        let chain = format_node_chain(&cycle_nodes);
        return Err(SchedulerError::FeedbackCycleDetected {
            message: format!(
                "检测到音频反馈环路（{}），违背无环图约束，调度器已合法拒绝。",
                chain
            ),
            cycle_nodes,
            cycle_edges,
        });
    }

    Ok((topological_order, waves))
}

fn extract_canonical_cycle(
    graph: &DspGraphTopology,
    adjacency: &GraphAdjacency,
    visited_by_kahn: &BTreeSet<NodeId>,
) -> (Vec<NodeId>, Vec<EdgeId>) {
    let remaining: BTreeSet<NodeId> = graph
        .nodes()
        .keys()
        .copied()
        .filter(|node_id| !visited_by_kahn.contains(node_id))
        .collect();

    let mut color: BTreeMap<NodeId, u8> = BTreeMap::new();
    let mut node_stack: Vec<NodeId> = Vec::new();
    let mut edge_stack: Vec<EdgeId> = Vec::new();

    for start_node in &remaining {
        if color.get(start_node).copied().map_or(0, |v| v) != 0 {
            continue;
        }
        if let Some(found) = dfs_find_cycle(
            *start_node,
            graph,
            adjacency,
            &remaining,
            &mut color,
            &mut node_stack,
            &mut edge_stack,
        ) {
            return found;
        }
    }

    let fallback_nodes: Vec<NodeId> = remaining.into_iter().collect();
    (fallback_nodes, Vec::new())
}

fn dfs_find_cycle(
    current: NodeId,
    graph: &DspGraphTopology,
    adjacency: &GraphAdjacency,
    remaining: &BTreeSet<NodeId>,
    color: &mut BTreeMap<NodeId, u8>,
    node_stack: &mut Vec<NodeId>,
    edge_stack: &mut Vec<EdgeId>,
) -> Option<(Vec<NodeId>, Vec<EdgeId>)> {
    color.insert(current, 1);
    node_stack.push(current);

    let mut candidates: Vec<(NodeId, EdgeId)> = Vec::new();
    if let Some(out_edges) = adjacency.outgoing_edges.get(&current) {
        for edge_id in out_edges {
            if let Some(edge) = graph.edges().get(edge_id) {
                if remaining.contains(&edge.to_node) {
                    candidates.push((edge.to_node, *edge_id));
                }
            }
        }
    }
    candidates.sort();

    for (next_node, edge_id) in candidates {
        let state = color.get(&next_node).copied().map_or(0, |v| v);
        if state == 1 {
            if let Some(start_idx) = node_stack.iter().position(|n| *n == next_node) {
                let mut cycle_nodes = node_stack[start_idx..].to_vec();
                cycle_nodes.push(next_node);
                let mut cycle_edges = edge_stack[start_idx..].to_vec();
                cycle_edges.push(edge_id);
                return Some((cycle_nodes, cycle_edges));
            }
        } else if state == 0 {
            edge_stack.push(edge_id);
            if let Some(found) = dfs_find_cycle(
                next_node, graph, adjacency, remaining, color, node_stack, edge_stack,
            ) {
                return Some(found);
            }
            edge_stack.pop();
        }
    }

    node_stack.pop();
    color.insert(current, 2);
    None
}

fn format_node_chain(nodes: &[NodeId]) -> String {
    let parts: Vec<String> = nodes.iter().map(|node| format!("节点{}", node.0)).collect();
    parts.join(" -> ")
}

fn build_node_wave_map(waves: &[Vec<NodeId>]) -> BTreeMap<NodeId, usize> {
    let mut map = BTreeMap::new();
    for (wave_idx, bucket) in waves.iter().enumerate() {
        for node_id in bucket {
            map.insert(*node_id, wave_idx);
        }
    }
    map
}

fn build_execution_waves(
    graph: &DspGraphTopology,
    wave_buckets: &[Vec<NodeId>],
    max_parallel_workers: usize,
) -> Vec<ExecutionWave> {
    let mut result = Vec::with_capacity(wave_buckets.len());
    for (wave_index, bucket) in wave_buckets.iter().enumerate() {
        let mut costs: Vec<u32> = Vec::with_capacity(bucket.len());
        let mut total_cost: u64 = 0;
        let mut max_cost: u32 = 0;
        for node_id in bucket {
            let cost = graph
                .nodes()
                .get(node_id)
                .map_or(0, |node| node.estimated_cost_micros);
            costs.push(cost);
            total_cost = total_cost.saturating_add(u64::from(cost));
            if cost > max_cost {
                max_cost = cost;
            }
        }
        let effective_worker_slots = bucket.len().min(max_parallel_workers);
        let wall_micros = estimate_wave_wall_micros(&costs, effective_worker_slots);
        result.push(ExecutionWave {
            wave_index,
            nodes: bucket.clone(),
            estimated_total_cost_micros: total_cost,
            estimated_max_node_cost_micros: max_cost,
            effective_worker_slots,
            estimated_wave_wall_micros: wall_micros,
        });
    }
    result
}

fn estimate_wave_wall_micros(costs: &[u32], workers: usize) -> u64 {
    if costs.is_empty() || workers == 0 {
        return 0;
    }
    let mut sorted: Vec<u64> = costs.iter().map(|c| u64::from(*c)).collect();
    sorted.sort_by(|a, b| b.cmp(a));
    let mut worker_loads = vec![0u64; workers];
    for cost in sorted {
        let mut best_idx = 0usize;
        for idx in 1..worker_loads.len() {
            if worker_loads[idx] < worker_loads[best_idx] {
                best_idx = idx;
            }
        }
        worker_loads[best_idx] = worker_loads[best_idx].saturating_add(cost);
    }
    let mut max_load = 0u64;
    for load in worker_loads {
        if load > max_load {
            max_load = load;
        }
    }
    max_load
}

fn samples_to_ms_thousandths(samples: u32, sample_rate_hz: u32) -> u64 {
    let numerator = u64::from(samples).saturating_mul(1_000_000);
    numerator / u64::from(sample_rate_hz)
}

fn compute_pdc_plan(
    graph: &DspGraphTopology,
    adjacency: &GraphAdjacency,
    topological_order: &[NodeId],
    node_wave: &BTreeMap<NodeId, usize>,
    config: &SchedulerConfig,
) -> Result<
    (
        BTreeMap<NodeId, NodePdcState>,
        Vec<DelayLineAllocation>,
        BTreeMap<NodeId, u32>,
        u32,
        u64,
    ),
    SchedulerError,
> {
    let mut states: BTreeMap<NodeId, NodePdcState> = BTreeMap::new();
    let mut max_graph_latency: u32 = 0;

    for node_id in topological_order {
        let node = match graph.nodes().get(node_id) {
            Some(spec) => spec,
            None => {
                return Err(SchedulerError::InvariantViolation {
                    message: format!("延迟传播阶段找不到节点 {}。", node_id.0),
                });
            }
        };
        let mut arrival: u32 = 0;
        if let Some(in_edges) = adjacency.incoming_edges.get(node_id) {
            for edge_id in in_edges {
                if let Some(edge) = graph.edges().get(edge_id) {
                    if let Some(parent_state) = states.get(&edge.from_node) {
                        if parent_state.completion_latency_samples > arrival {
                            arrival = parent_state.completion_latency_samples;
                        }
                    }
                }
            }
        }
        let effective = node.effective_latency_samples(config.bypass_latency_policy);
        let completion = match arrival.checked_add(effective) {
            Some(total) => total,
            None => {
                return Err(SchedulerError::LatencyOverflow {
                    node_id: *node_id,
                    message: format!("节点 {} 累计延迟样本数发生整数溢出。", node_id.0),
                });
            }
        };
        if completion > max_graph_latency {
            max_graph_latency = completion;
        }
        let wave_index = node_wave.get(node_id).copied().map_or(0, |w| w);
        states.insert(
            *node_id,
            NodePdcState {
                node_id: *node_id,
                wave_index,
                effective_latency_samples: effective,
                arrival_latency_samples: arrival,
                completion_latency_samples: completion,
            },
        );
    }

    if max_graph_latency > config.max_allowed_pdc_samples {
        return Err(SchedulerError::PdcBudgetExceeded {
            actual_samples: max_graph_latency,
            max_allowed_samples: config.max_allowed_pdc_samples,
            message: format!(
                "处理图总延迟 {} 样本超出允许上限 {} 样本，调度失败。",
                max_graph_latency, config.max_allowed_pdc_samples
            ),
        });
    }

    let mut delay_lines = Vec::new();
    for (edge_id, edge) in graph.edges() {
        let from_completion = states
            .get(&edge.from_node)
            .map_or(0, |s| s.completion_latency_samples);
        let to_arrival = states
            .get(&edge.to_node)
            .map_or(0, |s| s.arrival_latency_samples);
        let delay_samples = to_arrival.saturating_sub(from_completion);
        if delay_samples > 0 {
            delay_lines.push(DelayLineAllocation {
                edge_id: *edge_id,
                from_node: edge.from_node,
                to_node: edge.to_node,
                delay_samples,
                delay_ms_thousandths: samples_to_ms_thousandths(
                    delay_samples,
                    config.sample_rate_hz,
                ),
            });
        }
    }

    let mut sink_alignment_samples = BTreeMap::new();
    for node_id in graph.nodes().keys() {
        let out_count = adjacency.outgoing_edges.get(node_id).map_or(0, Vec::len);
        if out_count == 0 {
            let completion = states
                .get(node_id)
                .map_or(0, |s| s.completion_latency_samples);
            let align = max_graph_latency.saturating_sub(completion);
            if align > 0 {
                sink_alignment_samples.insert(*node_id, align);
            }
        }
    }

    let max_latency_ms_thousandths =
        samples_to_ms_thousandths(max_graph_latency, config.sample_rate_hz);

    Ok((
        states,
        delay_lines,
        sink_alignment_samples,
        max_graph_latency,
        max_latency_ms_thousandths,
    ))
}

fn compute_latency_critical_path(
    graph: &DspGraphTopology,
    adjacency: &GraphAdjacency,
    topological_order: &[NodeId],
    pdc_states: &BTreeMap<NodeId, NodePdcState>,
) -> CriticalPathReport {
    let mut best_pred: BTreeMap<NodeId, Option<NodeId>> = BTreeMap::new();
    for node_id in topological_order {
        let mut chosen_parent: Option<NodeId> = None;
        let mut best_parent_completion: u32 = 0;
        let mut has_parent = false;
        if let Some(in_edges) = adjacency.incoming_edges.get(node_id) {
            for edge_id in in_edges {
                if let Some(edge) = graph.edges().get(edge_id) {
                    let parent_comp = pdc_states
                        .get(&edge.from_node)
                        .map_or(0, |s| s.completion_latency_samples);
                    let replace = if !has_parent || parent_comp > best_parent_completion {
                        true
                    } else if parent_comp == best_parent_completion {
                        match chosen_parent {
                            Some(prev) => edge.from_node < prev,
                            None => true,
                        }
                    } else {
                        false
                    };
                    if replace {
                        has_parent = true;
                        best_parent_completion = parent_comp;
                        chosen_parent = Some(edge.from_node);
                    }
                }
            }
        }
        best_pred.insert(*node_id, chosen_parent);
    }

    let mut end_node: Option<NodeId> = None;
    let mut best_total: u32 = 0;
    for node_id in topological_order {
        let comp = pdc_states
            .get(node_id)
            .map_or(0, |s| s.completion_latency_samples);
        let replace = match end_node {
            None => true,
            Some(prev) => comp > best_total || (comp == best_total && *node_id < prev),
        };
        if replace {
            best_total = comp;
            end_node = Some(*node_id);
        }
    }

    let nodes = reconstruct_path(end_node, &best_pred);
    CriticalPathReport {
        nodes,
        total_weight: u64::from(best_total),
    }
}

fn compute_cpu_critical_path(
    graph: &DspGraphTopology,
    adjacency: &GraphAdjacency,
    topological_order: &[NodeId],
) -> CriticalPathReport {
    let mut best_cost: BTreeMap<NodeId, u64> = BTreeMap::new();
    let mut best_pred: BTreeMap<NodeId, Option<NodeId>> = BTreeMap::new();

    for node_id in topological_order {
        let self_cost = graph
            .nodes()
            .get(node_id)
            .map_or(0, |n| u64::from(n.estimated_cost_micros));
        let mut chosen_parent: Option<NodeId> = None;
        let mut best_parent_cost: u64 = 0;
        let mut has_parent = false;

        if let Some(in_edges) = adjacency.incoming_edges.get(node_id) {
            for edge_id in in_edges {
                if let Some(edge) = graph.edges().get(edge_id) {
                    let parent_cost = best_cost.get(&edge.from_node).copied().map_or(0, |c| c);
                    let replace = if !has_parent || parent_cost > best_parent_cost {
                        true
                    } else if parent_cost == best_parent_cost {
                        match chosen_parent {
                            Some(prev) => edge.from_node < prev,
                            None => true,
                        }
                    } else {
                        false
                    };
                    if replace {
                        has_parent = true;
                        best_parent_cost = parent_cost;
                        chosen_parent = Some(edge.from_node);
                    }
                }
            }
        }
        best_cost.insert(*node_id, best_parent_cost.saturating_add(self_cost));
        best_pred.insert(*node_id, chosen_parent);
    }

    let mut end_node: Option<NodeId> = None;
    let mut best_total: u64 = 0;
    for node_id in topological_order {
        let total = best_cost.get(node_id).copied().map_or(0, |c| c);
        let replace = match end_node {
            None => true,
            Some(prev) => total > best_total || (total == best_total && *node_id < prev),
        };
        if replace {
            best_total = total;
            end_node = Some(*node_id);
        }
    }

    let nodes = reconstruct_path(end_node, &best_pred);
    CriticalPathReport {
        nodes,
        total_weight: best_total,
    }
}

fn reconstruct_path(
    end_node: Option<NodeId>,
    best_pred: &BTreeMap<NodeId, Option<NodeId>>,
) -> Vec<NodeId> {
    let mut path = Vec::new();
    let mut cursor = end_node;
    while let Some(node_id) = cursor {
        path.push(node_id);
        cursor = best_pred.get(&node_id).copied().flatten();
    }
    path.reverse();
    path
}

struct VirtualBufferInfo {
    pool_class: BufferPoolClass,
    def_wave: usize,
    last_use_wave: usize,
    consumers: BTreeSet<NodeId>,
}

fn compute_buffer_pool_coloring(
    graph: &DspGraphTopology,
    adjacency: &GraphAdjacency,
    topological_order: &[NodeId],
    node_wave: &BTreeMap<NodeId, usize>,
    enable_in_place_reuse: bool,
) -> BufferPoolPlan {
    let mut vbuf_info: BTreeMap<VirtualBufferKey, VirtualBufferInfo> = BTreeMap::new();

    for edge in graph.edges().values() {
        let key = VirtualBufferKey {
            node_id: edge.from_node,
            port_id: edge.from_port,
        };
        let def_wave = node_wave.get(&edge.from_node).copied().map_or(0, |w| w);
        let use_wave = node_wave
            .get(&edge.to_node)
            .copied()
            .map_or(def_wave, |w| w);
        let pool_class = graph
            .nodes()
            .get(&edge.from_node)
            .and_then(|node| node.find_port(edge.from_port))
            .map_or(
                BufferPoolClass {
                    signal_kind: SignalKind::Audio,
                    channel_count: 2,
                },
                |port| BufferPoolClass {
                    signal_kind: port.signal_kind,
                    channel_count: port.channel_count,
                },
            );

        let entry = vbuf_info.entry(key).or_insert_with(|| VirtualBufferInfo {
            pool_class,
            def_wave,
            last_use_wave: use_wave,
            consumers: BTreeSet::new(),
        });
        if use_wave > entry.last_use_wave {
            entry.last_use_wave = use_wave;
        }
        entry.consumers.insert(edge.to_node);
    }

    let mut slot_assignments: BTreeMap<VirtualBufferKey, BufferSlotAssignment> = BTreeMap::new();
    let mut pool_slot_intervals: BTreeMap<
        BufferPoolClass,
        BTreeMap<BufferSlotId, Vec<(usize, usize)>>,
    > = BTreeMap::new();
    let mut consumed_for_in_place: BTreeSet<VirtualBufferKey> = BTreeSet::new();
    let mut in_place_reused_count: usize = 0;

    for node_id in topological_order {
        let node = match graph.nodes().get(node_id) {
            Some(spec) => spec,
            None => continue,
        };
        let mut output_keys: Vec<VirtualBufferKey> = vbuf_info
            .keys()
            .copied()
            .filter(|k| k.node_id == *node_id)
            .collect();
        output_keys.sort();

        let mut candidate_inputs: Vec<VirtualBufferKey> = Vec::new();
        if enable_in_place_reuse && node.allows_in_place {
            if let Some(in_edges) = adjacency.incoming_edges.get(node_id) {
                for edge_id in in_edges {
                    if let Some(edge) = graph.edges().get(edge_id) {
                        let in_key = VirtualBufferKey {
                            node_id: edge.from_node,
                            port_id: edge.from_port,
                        };
                        if !candidate_inputs.contains(&in_key) {
                            candidate_inputs.push(in_key);
                        }
                    }
                }
            }
            candidate_inputs.sort();
        }

        for out_key in output_keys {
            let info = match vbuf_info.get(&out_key) {
                Some(v) => v,
                None => continue,
            };

            let mut chosen_in_place: Option<(VirtualBufferKey, BufferSlotId)> = None;
            if enable_in_place_reuse && node.allows_in_place {
                for in_key in &candidate_inputs {
                    if consumed_for_in_place.contains(in_key) {
                        continue;
                    }
                    let in_info = match vbuf_info.get(in_key) {
                        Some(v) => v,
                        None => continue,
                    };
                    let in_assign = match slot_assignments.get(in_key) {
                        Some(a) => a,
                        None => continue,
                    };
                    let sole_consumer_at_wave = in_info.last_use_wave == info.def_wave
                        && in_info.consumers.len() == 1
                        && in_info.consumers.contains(node_id);
                    if sole_consumer_at_wave && in_info.pool_class == info.pool_class {
                        let pool_map = pool_slot_intervals.entry(info.pool_class).or_default();
                        let occupied =
                            pool_map.get(&in_assign.slot_id).map_or(false, |intervals| {
                                intervals.iter().any(|&(s, e)| {
                                    !(e <= info.def_wave || s > info.last_use_wave)
                                        && !(s == in_info.def_wave && e == in_info.last_use_wave)
                                })
                            });
                        if !occupied {
                            chosen_in_place = Some((*in_key, in_assign.slot_id));
                            break;
                        }
                    }
                }
            }

            let (slot_id, reused_in_place_from) = match chosen_in_place {
                Some((in_key, slot_id)) => {
                    consumed_for_in_place.insert(in_key);
                    in_place_reused_count = in_place_reused_count.saturating_add(1);
                    let pool_map = pool_slot_intervals.entry(info.pool_class).or_default();
                    pool_map
                        .entry(slot_id)
                        .or_default()
                        .push((info.def_wave, info.last_use_wave));
                    (slot_id, Some(in_key))
                }
                None => {
                    let pool_map = pool_slot_intervals.entry(info.pool_class).or_default();
                    let mut candidate_slot: u32 = 0;
                    loop {
                        let slot = BufferSlotId(candidate_slot);
                        let conflicts = pool_map.get(&slot).map_or(false, |intervals| {
                            intervals
                                .iter()
                                .any(|&(s, e)| !(e < info.def_wave || s > info.last_use_wave))
                        });
                        if !conflicts {
                            pool_map
                                .entry(slot)
                                .or_default()
                                .push((info.def_wave, info.last_use_wave));
                            break (slot, None);
                        }
                        candidate_slot = candidate_slot.saturating_add(1);
                    }
                }
            };

            slot_assignments.insert(
                out_key,
                BufferSlotAssignment {
                    buffer_key: out_key,
                    pool_class: info.pool_class,
                    slot_id,
                    def_wave: info.def_wave,
                    last_use_wave: info.last_use_wave,
                    reused_in_place_from,
                },
            );
        }
    }

    let mut pool_peak_slots = BTreeMap::new();
    let mut total_physical_slots: usize = 0;
    for (pool_class, slots) in &pool_slot_intervals {
        let count = slots.len();
        pool_peak_slots.insert(*pool_class, count);
        total_physical_slots = total_physical_slots.saturating_add(count);
    }

    let total_virtual_buffers = slot_assignments.len();
    let reuse_ratio_milli = if total_virtual_buffers == 0 {
        0
    } else {
        let saved = total_virtual_buffers.saturating_sub(total_physical_slots);
        let scaled = (saved as u64).saturating_mul(1000) / (total_virtual_buffers as u64);
        u32::try_from(scaled).map_or(1000, |v| v)
    };

    BufferPoolPlan {
        slot_assignments,
        pool_peak_slots,
        total_virtual_buffers,
        total_physical_slots,
        in_place_reused_count,
        reuse_ratio_milli,
    }
}

fn verify_buffer_pool_non_interference(plan: &BufferPoolPlan) -> Result<(), SchedulerError> {
    let entries: Vec<&BufferSlotAssignment> = plan.slot_assignments.values().collect();
    for i in 0..entries.len() {
        for j in (i + 1)..entries.len() {
            let a = entries[i];
            let b = entries[j];
            if a.pool_class != b.pool_class || a.slot_id != b.slot_id {
                continue;
            }
            let disjoint = a.last_use_wave < b.def_wave || b.last_use_wave < a.def_wave;
            if disjoint {
                continue;
            }
            let valid_handoff = (a.last_use_wave == b.def_wave
                && b.reused_in_place_from == Some(a.buffer_key))
                || (b.last_use_wave == a.def_wave && a.reused_in_place_from == Some(b.buffer_key));
            if !valid_handoff {
                return Err(SchedulerError::InvariantViolation {
                    message: format!(
                        "缓冲槽位 {} 发生生命周期冲突：节点 {} 端口 {} 与节点 {} 端口 {} 重叠。",
                        a.slot_id.0,
                        a.buffer_key.node_id.0,
                        a.buffer_key.port_id.0,
                        b.buffer_key.node_id.0,
                        b.buffer_key.port_id.0
                    ),
                });
            }
        }
    }
    Ok(())
}

fn build_diagnostics(
    graph: &DspGraphTopology,
    adjacency: &GraphAdjacency,
    waves: &[ExecutionWave],
    max_graph_latency_samples: u32,
    config: &SchedulerConfig,
) -> Vec<ScheduleDiagnostic> {
    let mut diagnostics = Vec::new();

    if graph.node_count() > 1 {
        for (node_id, node) in graph.nodes() {
            let in_len = adjacency.incoming_edges.get(node_id).map_or(0, Vec::len);
            let out_len = adjacency.outgoing_edges.get(node_id).map_or(0, Vec::len);
            if in_len == 0 && out_len == 0 {
                diagnostics.push(ScheduleDiagnostic {
                    severity: DiagnosticSeverity::Warning,
                    code: String::from("ORPHAN_NODE"),
                    message: format!(
                        "节点 {}（{}）未连接任何输入或输出边，属于孤立节点。",
                        node_id.0, node.label
                    ),
                });
            }
        }
    }

    for (node_id, node) in graph.nodes() {
        if node.bypassed
            && node.plugin_latency_samples > 0
            && config.bypass_latency_policy == BypassLatencyPolicy::PreserveReportedLatency
        {
            diagnostics.push(ScheduleDiagnostic {
                severity: DiagnosticSeverity::Info,
                code: String::from("BYPASSED_LATENCY_PRESERVED"),
                message: format!(
                    "旁通节点 {}（{}）按策略保留了 {} 样本的插件延迟补偿。",
                    node_id.0, node.label, node.plugin_latency_samples
                ),
            });
        }
    }

    if config.max_allowed_pdc_samples > 0 {
        let usage_percent = u64::from(max_graph_latency_samples).saturating_mul(100)
            / u64::from(config.max_allowed_pdc_samples);
        if usage_percent >= HIGH_PDC_WARNING_THRESHOLD_PERCENT {
            diagnostics.push(ScheduleDiagnostic {
                severity: DiagnosticSeverity::Warning,
                code: String::from("HIGH_PDC_UTILIZATION"),
                message: format!(
                    "当前总延迟 {} 样本已达预算上限（{} 样本）的 {}%。",
                    max_graph_latency_samples, config.max_allowed_pdc_samples, usage_percent
                ),
            });
        }
    }

    if graph.node_count() >= 3 && waves.len() == graph.node_count() {
        diagnostics.push(ScheduleDiagnostic {
            severity: DiagnosticSeverity::Info,
            code: String::from("PURE_SERIAL_GRAPH"),
            message: String::from("处理图呈完全串行链式结构，各层级无法并行加速。"),
        });
    }

    diagnostics
}

fn compute_plan_fingerprint(
    config: &SchedulerConfig,
    topological_order: &[NodeId],
    waves: &[ExecutionWave],
    node_pdc_states: &BTreeMap<NodeId, NodePdcState>,
    delay_lines: &[DelayLineAllocation],
    sink_alignment_samples: &BTreeMap<NodeId, u32>,
    buffer_pool_plan: &BufferPoolPlan,
) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    hash = fnv1a_u64(hash, u64::from(config.sample_rate_hz));
    hash = fnv1a_u64(hash, u64::from(config.block_size_frames));
    hash = fnv1a_u64(hash, config.max_parallel_workers as u64);
    hash = fnv1a_u64(hash, u64::from(config.max_allowed_pdc_samples));
    hash = fnv1a_u64(
        hash,
        match config.bypass_latency_policy {
            BypassLatencyPolicy::ZeroWhenBypassed => 1,
            BypassLatencyPolicy::PreserveReportedLatency => 2,
        },
    );
    hash = fnv1a_u64(hash, u64::from(config.enable_in_place_reuse));

    for node_id in topological_order {
        hash = fnv1a_u64(hash, node_id.0);
    }
    for wave in waves {
        hash = fnv1a_u64(hash, wave.wave_index as u64);
        hash = fnv1a_u64(hash, wave.nodes.len() as u64);
        for node_id in &wave.nodes {
            hash = fnv1a_u64(hash, node_id.0);
        }
    }
    for (node_id, state) in node_pdc_states {
        hash = fnv1a_u64(hash, node_id.0);
        hash = fnv1a_u64(hash, u64::from(state.arrival_latency_samples));
        hash = fnv1a_u64(hash, u64::from(state.completion_latency_samples));
    }
    for delay in delay_lines {
        hash = fnv1a_u64(hash, delay.edge_id.0);
        hash = fnv1a_u64(hash, u64::from(delay.delay_samples));
    }
    for (sink_id, align) in sink_alignment_samples {
        hash = fnv1a_u64(hash, sink_id.0);
        hash = fnv1a_u64(hash, u64::from(*align));
    }
    for (key, assign) in &buffer_pool_plan.slot_assignments {
        hash = fnv1a_u64(hash, key.node_id.0);
        hash = fnv1a_u64(hash, u64::from(key.port_id.0));
        hash = fnv1a_u64(hash, u64::from(assign.slot_id.0));
    }
    hash
}

fn fnv1a_u64(mut hash: u64, value: u64) -> u64 {
    for byte in value.to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

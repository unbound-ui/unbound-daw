use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AudioNodeKind {
    InputBus,
    TrackDsp,
    SendBus,
    SidechainTap,
    MasterBus,
    HardwareOut,
}

impl AudioNodeKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::InputBus => "输入总线",
            Self::TrackDsp => "音轨处理节点",
            Self::SendBus => "发送总线",
            Self::SidechainTap => "侧链分接节点",
            Self::MasterBus => "主控总线",
            Self::HardwareOut => "硬件输出",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SignalEdgeKind {
    MainAudio,
    Sidechain,
    AuxSend,
    ControlModulation,
}

impl SignalEdgeKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MainAudio => "主音频信号",
            Self::Sidechain => "侧链触发信号",
            Self::AuxSend => "辅助发送信号",
            Self::ControlModulation => "控制调制信号",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SchedulingPolicy {
    WavefrontBarriered,
    CriticalPathListScheduling,
}

impl SchedulingPolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::WavefrontBarriered => "波前屏障严格同步调度",
            Self::CriticalPathListScheduling => "关键路径优先列表调度",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Critical,
}

impl DiagnosticSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Info => "提示",
            Self::Warning => "警告",
            Self::Critical => "严重",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarrierAuditVerdict {
    Optimal,
    ReducibleBarriers,
    CriticalPathDominated,
    BudgetExceeded,
}

impl BarrierAuditVerdict {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Optimal => "同步屏障与负载均衡达到最优",
            Self::ReducibleBarriers => "存在可消除的冗余波前同步屏障",
            Self::CriticalPathDominated => "关键路径主导耗时且并行度受限",
            Self::BudgetExceeded => "调度总耗时超出实时音频缓冲预算",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioGraphNode {
    pub node_id: String,
    pub display_name: String,
    pub node_kind: AudioNodeKind,
    pub estimated_cost_us: u64,
    pub bypass_cost_us: Option<u64>,
    pub bypassed: bool,
    pub channel_width: u16,
    pub affinity_group: Option<String>,
}

impl AudioGraphNode {
    pub fn effective_cost_us(&self) -> u64 {
        if self.bypassed {
            match self.bypass_cost_us {
                Some(cost) => cost,
                None => 0,
            }
        } else {
            self.estimated_cost_us
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioGraphEdge {
    pub from_node_id: String,
    pub to_node_id: String,
    pub edge_kind: SignalEdgeKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioGraphSpec {
    pub graph_id: String,
    pub nodes: Vec<AudioGraphNode>,
    pub edges: Vec<AudioGraphEdge>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SchedulerConfig {
    pub worker_count: usize,
    pub audio_buffer_budget_us: u64,
    pub barrier_sync_cost_us: u64,
    pub cross_worker_handoff_cost_us: u64,
    pub policy: SchedulingPolicy,
    pub max_imbalance_warning_bps: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WavefrontScheduleError {
    EmptyGraphId,
    EmptyGraph,
    InvalidWorkerCount,
    InvalidRealtimeBudget,
    EmptyNodeId,
    DuplicateNodeId {
        node_id: String,
    },
    ZeroChannelWidth {
        node_id: String,
    },
    MissingEdgeEndpoint {
        from_node_id: String,
        to_node_id: String,
        missing_node_id: String,
    },
    SelfLoopDetected {
        node_id: String,
    },
    DuplicateEdge {
        from_node_id: String,
        to_node_id: String,
    },
    CycleDetected {
        cycle_nodes: Vec<String>,
    },
}

impl fmt::Display for WavefrontScheduleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyGraphId => write!(f, "音频信号图标识不能为空"),
            Self::EmptyGraph => write!(f, "音频信号图至少需要包含一个有效节点"),
            Self::InvalidWorkerCount => write!(f, "工作线程池数量必须大于零"),
            Self::InvalidRealtimeBudget => write!(f, "实时音频缓冲时间预算必须大于零微秒"),
            Self::EmptyNodeId => write!(f, "存在空节点标识，无法构建调度拓扑"),
            Self::DuplicateNodeId { node_id } => {
                write!(f, "检测到重复的音频节点标识：{}", node_id)
            }
            Self::ZeroChannelWidth { node_id } => {
                write!(f, "音频节点通道宽度不能为零：{}", node_id)
            }
            Self::MissingEdgeEndpoint {
                from_node_id,
                to_node_id,
                missing_node_id,
            } => write!(
                f,
                "信号边端点缺失：从 {} 到 {} 引用了不存在的节点 {}",
                from_node_id, to_node_id, missing_node_id
            ),
            Self::SelfLoopDetected { node_id } => {
                write!(f, "检测到音频节点自环连接：{}", node_id)
            }
            Self::DuplicateEdge {
                from_node_id,
                to_node_id,
            } => write!(
                f,
                "检测到重复的有向信号边：从 {} 到 {}",
                from_node_id, to_node_id
            ),
            Self::CycleDetected { cycle_nodes } => {
                write!(
                    f,
                    "音频信号图存在有向环路，无法完成无环拓扑分层，涉及节点：{}",
                    cycle_nodes.join(" -> ")
                )
            }
        }
    }
}

impl std::error::Error for WavefrontScheduleError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeTimingMetrics {
    pub node_id: String,
    pub wave_index: usize,
    pub effective_cost_us: u64,
    pub earliest_start_us: u64,
    pub earliest_finish_us: u64,
    pub latest_start_us: u64,
    pub latest_finish_us: u64,
    pub critical_tail_us: u64,
    pub slack_us: u64,
    pub is_critical: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WavefrontLayer {
    pub wave_index: usize,
    pub ordered_node_ids: Vec<String>,
    pub total_cost_us: u64,
    pub max_node_cost_us: u64,
    pub parallelism_width: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduledNodeSlot {
    pub node_id: String,
    pub wave_index: usize,
    pub worker_index: usize,
    pub start_us: u64,
    pub end_us: u64,
    pub effective_cost_us: u64,
    pub critical_tail_us: u64,
    pub slack_us: u64,
    pub is_critical: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkerLanePlan {
    pub worker_index: usize,
    pub slots: Vec<ScheduledNodeSlot>,
    pub busy_us: u64,
    pub finish_us: u64,
    pub utilization_bps: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduleDiagnostic {
    pub severity: DiagnosticSeverity,
    pub code: String,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BarrierMinimizationAudit {
    pub raw_barrier_count: usize,
    pub necessary_barrier_count: usize,
    pub elidable_barrier_count: usize,
    pub elidable_transition_indices: Vec<usize>,
    pub cross_worker_handoff_edges: usize,
    pub same_worker_local_edges: usize,
    pub raw_barrier_overhead_us: u64,
    pub minimized_barrier_overhead_us: u64,
    pub saved_barrier_overhead_us: u64,
    pub cross_worker_handoff_overhead_us: u64,
    pub effective_makespan_with_sync_us: u64,
    pub verdict: BarrierAuditVerdict,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WavefrontSchedulePlan {
    pub graph_id: String,
    pub policy: SchedulingPolicy,
    pub worker_count: usize,
    pub audio_buffer_budget_us: u64,
    pub topological_order: Vec<String>,
    pub wavefronts: Vec<WavefrontLayer>,
    pub node_metrics: BTreeMap<String, NodeTimingMetrics>,
    pub critical_path_nodes: Vec<String>,
    pub critical_path_us: u64,
    pub total_work_us: u64,
    pub makespan_us: u64,
    pub worker_lanes: Vec<WorkerLanePlan>,
    pub load_imbalance_ratio_bps: u32,
    pub parallel_efficiency_bps: u32,
    pub budget_utilization_bps: u32,
    pub exceeds_realtime_budget: bool,
    pub barrier_audit: BarrierMinimizationAudit,
    pub diagnostics: Vec<ScheduleDiagnostic>,
}

impl WavefrontSchedulePlan {
    pub fn format_audit_summary_zh(&self) -> String {
        let mut lines = Vec::new();
        lines.push(format!("音频图调度规范审计报告：{}", self.graph_id));
        lines.push(format!("调度策略：{}", self.policy.label_zh()));
        lines.push(format!(
            "拓扑波前层数：{}，工作线程数：{}，节点总数：{}",
            self.wavefronts.len(),
            self.worker_count,
            self.topological_order.len()
        ));
        lines.push(format!(
            "关键路径耗时：{} 微秒，总计算量：{} 微秒，调度完工耗时：{} 微秒",
            self.critical_path_us, self.total_work_us, self.makespan_us
        ));
        lines.push(format!(
            "含同步开销完工耗时：{} 微秒，实时预算：{} 微秒，预算占用：{} 万分比",
            self.barrier_audit.effective_makespan_with_sync_us,
            self.audio_buffer_budget_us,
            self.budget_utilization_bps
        ));
        lines.push(format!(
            "负载不均衡度：{} 万分比，并行效率：{} 万分比",
            self.load_imbalance_ratio_bps, self.parallel_efficiency_bps
        ));
        lines.push(format!(
            "同步屏障审计：原始 {} 次，必要 {} 次，可消除 {} 次，节省开销 {} 微秒",
            self.barrier_audit.raw_barrier_count,
            self.barrier_audit.necessary_barrier_count,
            self.barrier_audit.elidable_barrier_count,
            self.barrier_audit.saved_barrier_overhead_us
        ));
        lines.push(format!(
            "审计结论：{}",
            self.barrier_audit.verdict.label_zh()
        ));
        lines.join("\n")
    }
}

pub fn build_wavefront_schedule(
    spec: &AudioGraphSpec,
    config: &SchedulerConfig,
) -> Result<WavefrontSchedulePlan, WavefrontScheduleError> {
    validate_inputs(spec, config)?;

    let mut nodes_by_id: BTreeMap<String, &AudioGraphNode> = BTreeMap::new();
    for node in &spec.nodes {
        if node.node_id.trim().is_empty() {
            return Err(WavefrontScheduleError::EmptyNodeId);
        }
        if node.channel_width == 0 {
            return Err(WavefrontScheduleError::ZeroChannelWidth {
                node_id: node.node_id.clone(),
            });
        }
        if nodes_by_id.contains_key(&node.node_id) {
            return Err(WavefrontScheduleError::DuplicateNodeId {
                node_id: node.node_id.clone(),
            });
        }
        nodes_by_id.insert(node.node_id.clone(), node);
    }

    let mut outgoing: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut incoming: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut in_degree: BTreeMap<String, usize> = BTreeMap::new();
    for node_id in nodes_by_id.keys() {
        outgoing.insert(node_id.clone(), BTreeSet::new());
        incoming.insert(node_id.clone(), BTreeSet::new());
        in_degree.insert(node_id.clone(), 0);
    }

    for edge in &spec.edges {
        if !nodes_by_id.contains_key(&edge.from_node_id) {
            return Err(WavefrontScheduleError::MissingEdgeEndpoint {
                from_node_id: edge.from_node_id.clone(),
                to_node_id: edge.to_node_id.clone(),
                missing_node_id: edge.from_node_id.clone(),
            });
        }
        if !nodes_by_id.contains_key(&edge.to_node_id) {
            return Err(WavefrontScheduleError::MissingEdgeEndpoint {
                from_node_id: edge.from_node_id.clone(),
                to_node_id: edge.to_node_id.clone(),
                missing_node_id: edge.to_node_id.clone(),
            });
        }
        if edge.from_node_id == edge.to_node_id {
            return Err(WavefrontScheduleError::SelfLoopDetected {
                node_id: edge.from_node_id.clone(),
            });
        }
        let inserted = match outgoing.get_mut(&edge.from_node_id) {
            Some(targets) => targets.insert(edge.to_node_id.clone()),
            None => false,
        };
        if !inserted {
            return Err(WavefrontScheduleError::DuplicateEdge {
                from_node_id: edge.from_node_id.clone(),
                to_node_id: edge.to_node_id.clone(),
            });
        }
        if let Some(preds) = incoming.get_mut(&edge.to_node_id) {
            preds.insert(edge.from_node_id.clone());
        }
        if let Some(deg) = in_degree.get_mut(&edge.to_node_id) {
            *deg += 1;
        }
    }

    let (raw_waves, node_wave_index, topological_order) =
        compute_kahn_wavefronts(&nodes_by_id, &outgoing, &mut in_degree)?;

    let (node_metrics, critical_path_nodes, critical_path_us, total_work_us) =
        compute_critical_path_metrics(
            &nodes_by_id,
            &outgoing,
            &incoming,
            &node_wave_index,
            &topological_order,
        );

    let wavefronts = build_sorted_wavefront_layers(&raw_waves, &node_metrics);

    let (worker_lanes, node_slots, makespan_us) = match config.policy {
        SchedulingPolicy::WavefrontBarriered => {
            schedule_wavefront_barriered(&wavefronts, &node_metrics, config.worker_count)
        }
        SchedulingPolicy::CriticalPathListScheduling => schedule_critical_path_list(
            &topological_order,
            &incoming,
            &node_metrics,
            config.worker_count,
        ),
    };

    let load_imbalance_ratio_bps = compute_load_imbalance_bps(&worker_lanes);
    let parallel_efficiency_bps =
        compute_parallel_efficiency_bps(total_work_us, makespan_us, config.worker_count);

    let barrier_audit = audit_wavefront_barriers(
        &wavefronts,
        &spec.edges,
        &node_slots,
        makespan_us,
        critical_path_us,
        config,
    );

    let budget_utilization_bps = compute_ratio_bps(
        barrier_audit.effective_makespan_with_sync_us,
        config.audio_buffer_budget_us,
    );
    let exceeds_realtime_budget =
        barrier_audit.effective_makespan_with_sync_us > config.audio_buffer_budget_us;

    let diagnostics = build_diagnostics(
        &barrier_audit,
        load_imbalance_ratio_bps,
        budget_utilization_bps,
        exceeds_realtime_budget,
        config,
    );

    Ok(WavefrontSchedulePlan {
        graph_id: spec.graph_id.clone(),
        policy: config.policy,
        worker_count: config.worker_count,
        audio_buffer_budget_us: config.audio_buffer_budget_us,
        topological_order,
        wavefronts,
        node_metrics,
        critical_path_nodes,
        critical_path_us,
        total_work_us,
        makespan_us,
        worker_lanes,
        load_imbalance_ratio_bps,
        parallel_efficiency_bps,
        budget_utilization_bps,
        exceeds_realtime_budget,
        barrier_audit,
        diagnostics,
    })
}

fn validate_inputs(
    spec: &AudioGraphSpec,
    config: &SchedulerConfig,
) -> Result<(), WavefrontScheduleError> {
    if spec.graph_id.trim().is_empty() {
        return Err(WavefrontScheduleError::EmptyGraphId);
    }
    if spec.nodes.is_empty() {
        return Err(WavefrontScheduleError::EmptyGraph);
    }
    if config.worker_count == 0 {
        return Err(WavefrontScheduleError::InvalidWorkerCount);
    }
    if config.audio_buffer_budget_us == 0 {
        return Err(WavefrontScheduleError::InvalidRealtimeBudget);
    }
    Ok(())
}

fn compute_kahn_wavefronts(
    nodes_by_id: &BTreeMap<String, &AudioGraphNode>,
    outgoing: &BTreeMap<String, BTreeSet<String>>,
    in_degree: &mut BTreeMap<String, usize>,
) -> Result<(Vec<Vec<String>>, BTreeMap<String, usize>, Vec<String>), WavefrontScheduleError> {
    let mut current_wave: Vec<String> = in_degree
        .iter()
        .filter_map(|(id, deg)| if *deg == 0 { Some(id.clone()) } else { None })
        .collect();

    let mut raw_waves: Vec<Vec<String>> = Vec::new();
    let mut node_wave_index: BTreeMap<String, usize> = BTreeMap::new();
    let mut topological_order: Vec<String> = Vec::with_capacity(nodes_by_id.len());
    let mut visited_count: usize = 0;

    while !current_wave.is_empty() {
        let wave_idx = raw_waves.len();
        let mut next_wave_set: BTreeSet<String> = BTreeSet::new();

        for node_id in &current_wave {
            visited_count += 1;
            node_wave_index.insert(node_id.clone(), wave_idx);
            topological_order.push(node_id.clone());

            if let Some(targets) = outgoing.get(node_id) {
                for target_id in targets {
                    if let Some(deg) = in_degree.get_mut(target_id) {
                        *deg = deg.saturating_sub(1);
                        if *deg == 0 {
                            next_wave_set.insert(target_id.clone());
                        }
                    }
                }
            }
        }

        raw_waves.push(current_wave);
        current_wave = next_wave_set.into_iter().collect();
    }

    if visited_count != nodes_by_id.len() {
        let remaining: BTreeSet<String> = in_degree
            .iter()
            .filter_map(|(id, deg)| if *deg > 0 { Some(id.clone()) } else { None })
            .collect();
        let cycle_nodes = extract_deterministic_cycle(&remaining, outgoing);
        return Err(WavefrontScheduleError::CycleDetected { cycle_nodes });
    }

    Ok((raw_waves, node_wave_index, topological_order))
}

fn extract_deterministic_cycle(
    remaining: &BTreeSet<String>,
    outgoing: &BTreeMap<String, BTreeSet<String>>,
) -> Vec<String> {
    let mut visited_global: BTreeSet<String> = BTreeSet::new();

    for start in remaining {
        if visited_global.contains(start) {
            continue;
        }
        let mut path: Vec<String> = Vec::new();
        let mut path_pos: BTreeMap<String, usize> = BTreeMap::new();
        if let Some(cycle) = dfs_find_cycle(
            start,
            remaining,
            outgoing,
            &mut visited_global,
            &mut path,
            &mut path_pos,
        ) {
            return cycle;
        }
    }

    remaining.iter().cloned().collect()
}

fn dfs_find_cycle(
    node_id: &str,
    remaining: &BTreeSet<String>,
    outgoing: &BTreeMap<String, BTreeSet<String>>,
    visited_global: &mut BTreeSet<String>,
    path: &mut Vec<String>,
    path_pos: &mut BTreeMap<String, usize>,
) -> Option<Vec<String>> {
    path_pos.insert(node_id.to_string(), path.len());
    path.push(node_id.to_string());

    if let Some(targets) = outgoing.get(node_id) {
        for next_id in targets {
            if !remaining.contains(next_id) {
                continue;
            }
            if let Some(&cycle_start_idx) = path_pos.get(next_id) {
                let mut cycle: Vec<String> = path[cycle_start_idx..].to_vec();
                cycle.push(next_id.clone());
                return Some(cycle);
            }
            if !visited_global.contains(next_id) {
                if let Some(found) =
                    dfs_find_cycle(next_id, remaining, outgoing, visited_global, path, path_pos)
                {
                    return Some(found);
                }
            }
        }
    }

    path.pop();
    path_pos.remove(node_id);
    visited_global.insert(node_id.to_string());
    None
}

fn compute_critical_path_metrics(
    nodes_by_id: &BTreeMap<String, &AudioGraphNode>,
    outgoing: &BTreeMap<String, BTreeSet<String>>,
    incoming: &BTreeMap<String, BTreeSet<String>>,
    node_wave_index: &BTreeMap<String, usize>,
    topological_order: &[String],
) -> (BTreeMap<String, NodeTimingMetrics>, Vec<String>, u64, u64) {
    let mut earliest_start: BTreeMap<String, u64> = BTreeMap::new();
    let mut earliest_finish: BTreeMap<String, u64> = BTreeMap::new();
    let mut total_work_us: u64 = 0;

    for node_id in topological_order {
        let cost = match nodes_by_id.get(node_id) {
            Some(node) => node.effective_cost_us(),
            None => 0,
        };
        total_work_us = total_work_us.saturating_add(cost);

        let mut est: u64 = 0;
        if let Some(preds) = incoming.get(node_id) {
            for pred_id in preds {
                if let Some(&pred_ef) = earliest_finish.get(pred_id) {
                    if pred_ef > est {
                        est = pred_ef;
                    }
                }
            }
        }
        let eft = est.saturating_add(cost);
        earliest_start.insert(node_id.clone(), est);
        earliest_finish.insert(node_id.clone(), eft);
    }

    let critical_path_us = match earliest_finish.values().copied().max() {
        Some(v) => v,
        None => 0,
    };

    let mut latest_start: BTreeMap<String, u64> = BTreeMap::new();
    let mut latest_finish: BTreeMap<String, u64> = BTreeMap::new();
    let mut critical_tail: BTreeMap<String, u64> = BTreeMap::new();

    for node_id in topological_order.iter().rev() {
        let cost = match nodes_by_id.get(node_id) {
            Some(node) => node.effective_cost_us(),
            None => 0,
        };

        let mut max_succ_tail: u64 = 0;
        let mut min_succ_ls: Option<u64> = None;

        if let Some(targets) = outgoing.get(node_id) {
            for target_id in targets {
                if let Some(&tail) = critical_tail.get(target_id) {
                    if tail > max_succ_tail {
                        max_succ_tail = tail;
                    }
                }
                if let Some(&succ_ls) = latest_start.get(target_id) {
                    min_succ_ls = match min_succ_ls {
                        Some(current) => Some(current.min(succ_ls)),
                        None => Some(succ_ls),
                    };
                }
            }
        }

        let lft = match min_succ_ls {
            Some(val) => val,
            None => critical_path_us,
        };
        let lst = lft.saturating_sub(cost);

        latest_finish.insert(node_id.clone(), lft);
        latest_start.insert(node_id.clone(), lst);
        critical_tail.insert(node_id.clone(), cost.saturating_add(max_succ_tail));
    }

    let mut node_metrics: BTreeMap<String, NodeTimingMetrics> = BTreeMap::new();
    for node_id in topological_order {
        let cost = match nodes_by_id.get(node_id) {
            Some(node) => node.effective_cost_us(),
            None => 0,
        };
        let wave_index = match node_wave_index.get(node_id) {
            Some(&idx) => idx,
            None => 0,
        };
        let est = match earliest_start.get(node_id) {
            Some(&v) => v,
            None => 0,
        };
        let eft = match earliest_finish.get(node_id) {
            Some(&v) => v,
            None => 0,
        };
        let lst = match latest_start.get(node_id) {
            Some(&v) => v,
            None => 0,
        };
        let lft = match latest_finish.get(node_id) {
            Some(&v) => v,
            None => 0,
        };
        let tail = match critical_tail.get(node_id) {
            Some(&v) => v,
            None => 0,
        };
        let slack_us = lst.saturating_sub(est);

        node_metrics.insert(
            node_id.clone(),
            NodeTimingMetrics {
                node_id: node_id.clone(),
                wave_index,
                effective_cost_us: cost,
                earliest_start_us: est,
                earliest_finish_us: eft,
                latest_start_us: lst,
                latest_finish_us: lft,
                critical_tail_us: tail,
                slack_us,
                is_critical: slack_us == 0,
            },
        );
    }

    let critical_path_nodes = extract_critical_path(&node_metrics, outgoing, incoming);

    (
        node_metrics,
        critical_path_nodes,
        critical_path_us,
        total_work_us,
    )
}

fn extract_critical_path(
    node_metrics: &BTreeMap<String, NodeTimingMetrics>,
    outgoing: &BTreeMap<String, BTreeSet<String>>,
    incoming: &BTreeMap<String, BTreeSet<String>>,
) -> Vec<String> {
    let mut start_candidate: Option<&NodeTimingMetrics> = None;
    for (node_id, metrics) in node_metrics {
        let is_source = match incoming.get(node_id) {
            Some(preds) => preds.is_empty(),
            None => true,
        };
        if is_source && metrics.is_critical {
            start_candidate = match start_candidate {
                None => Some(metrics),
                Some(best) => {
                    if compare_priority_metrics(metrics, best) == Ordering::Less {
                        Some(metrics)
                    } else {
                        Some(best)
                    }
                }
            };
        }
    }

    let mut path = Vec::new();
    let mut current = match start_candidate {
        Some(m) => m.node_id.clone(),
        None => return path,
    };

    loop {
        path.push(current.clone());
        let current_ef = match node_metrics.get(&current) {
            Some(m) => m.earliest_finish_us,
            None => break,
        };

        let mut next_best: Option<&NodeTimingMetrics> = None;
        if let Some(targets) = outgoing.get(&current) {
            for target_id in targets {
                if let Some(metrics) = node_metrics.get(target_id) {
                    if metrics.is_critical && metrics.earliest_start_us == current_ef {
                        next_best = match next_best {
                            None => Some(metrics),
                            Some(best) => {
                                if compare_priority_metrics(metrics, best) == Ordering::Less {
                                    Some(metrics)
                                } else {
                                    Some(best)
                                }
                            }
                        };
                    }
                }
            }
        }

        match next_best {
            Some(next_metrics) => current = next_metrics.node_id.clone(),
            None => break,
        }
    }

    path
}

fn compare_priority_metrics(a: &NodeTimingMetrics, b: &NodeTimingMetrics) -> Ordering {
    b.critical_tail_us
        .cmp(&a.critical_tail_us)
        .then_with(|| b.effective_cost_us.cmp(&a.effective_cost_us))
        .then_with(|| a.node_id.cmp(&b.node_id))
}

fn build_sorted_wavefront_layers(
    raw_waves: &[Vec<String>],
    node_metrics: &BTreeMap<String, NodeTimingMetrics>,
) -> Vec<WavefrontLayer> {
    let mut layers = Vec::with_capacity(raw_waves.len());

    for (wave_index, raw_nodes) in raw_waves.iter().enumerate() {
        let mut ordered = raw_nodes.clone();
        ordered.sort_by(|left_id, right_id| {
            match (node_metrics.get(left_id), node_metrics.get(right_id)) {
                (Some(left), Some(right)) => compare_priority_metrics(left, right),
                _ => left_id.cmp(right_id),
            }
        });

        let mut total_cost_us: u64 = 0;
        let mut max_node_cost_us: u64 = 0;
        for node_id in &ordered {
            if let Some(m) = node_metrics.get(node_id) {
                total_cost_us = total_cost_us.saturating_add(m.effective_cost_us);
                if m.effective_cost_us > max_node_cost_us {
                    max_node_cost_us = m.effective_cost_us;
                }
            }
        }

        layers.push(WavefrontLayer {
            wave_index,
            parallelism_width: ordered.len(),
            ordered_node_ids: ordered,
            total_cost_us,
            max_node_cost_us,
        });
    }

    layers
}

fn schedule_wavefront_barriered(
    wavefronts: &[WavefrontLayer],
    node_metrics: &BTreeMap<String, NodeTimingMetrics>,
    worker_count: usize,
) -> (
    Vec<WorkerLanePlan>,
    BTreeMap<String, ScheduledNodeSlot>,
    u64,
) {
    let mut worker_slots: Vec<Vec<ScheduledNodeSlot>> =
        (0..worker_count).map(|_| Vec::new()).collect();
    let mut worker_busy: Vec<u64> = vec![0; worker_count];
    let mut node_slots: BTreeMap<String, ScheduledNodeSlot> = BTreeMap::new();
    let mut wave_start_us: u64 = 0;

    for layer in wavefronts {
        let mut wave_worker_cursor: Vec<u64> = vec![wave_start_us; worker_count];

        for node_id in &layer.ordered_node_ids {
            let metrics = match node_metrics.get(node_id) {
                Some(m) => m,
                None => continue,
            };

            let mut chosen_worker: usize = 0;
            let mut min_cursor: u64 = wave_worker_cursor[0];
            for (idx, &cursor) in wave_worker_cursor.iter().enumerate().skip(1) {
                if cursor < min_cursor {
                    min_cursor = cursor;
                    chosen_worker = idx;
                }
            }

            let start_us = wave_worker_cursor[chosen_worker];
            let end_us = start_us.saturating_add(metrics.effective_cost_us);
            wave_worker_cursor[chosen_worker] = end_us;
            worker_busy[chosen_worker] =
                worker_busy[chosen_worker].saturating_add(metrics.effective_cost_us);

            let slot = ScheduledNodeSlot {
                node_id: node_id.clone(),
                wave_index: layer.wave_index,
                worker_index: chosen_worker,
                start_us,
                end_us,
                effective_cost_us: metrics.effective_cost_us,
                critical_tail_us: metrics.critical_tail_us,
                slack_us: metrics.slack_us,
                is_critical: metrics.is_critical,
            };
            worker_slots[chosen_worker].push(slot.clone());
            node_slots.insert(node_id.clone(), slot);
        }

        let mut wave_end_us = wave_start_us;
        for &cursor in &wave_worker_cursor {
            if cursor > wave_end_us {
                wave_end_us = cursor;
            }
        }
        wave_start_us = wave_end_us;
    }

    let makespan_us = wave_start_us;
    let worker_lanes = finalize_worker_lanes(worker_slots, worker_busy, makespan_us);
    (worker_lanes, node_slots, makespan_us)
}

fn schedule_critical_path_list(
    topological_order: &[String],
    incoming: &BTreeMap<String, BTreeSet<String>>,
    node_metrics: &BTreeMap<String, NodeTimingMetrics>,
    worker_count: usize,
) -> (
    Vec<WorkerLanePlan>,
    BTreeMap<String, ScheduledNodeSlot>,
    u64,
) {
    let mut ordered_nodes = topological_order.to_vec();
    ordered_nodes.sort_by(|left_id, right_id| {
        match (node_metrics.get(left_id), node_metrics.get(right_id)) {
            (Some(left), Some(right)) => left
                .wave_index
                .cmp(&right.wave_index)
                .then_with(|| compare_priority_metrics(left, right)),
            _ => left_id.cmp(right_id),
        }
    });

    let mut worker_slots: Vec<Vec<ScheduledNodeSlot>> =
        (0..worker_count).map(|_| Vec::new()).collect();
    let mut worker_busy: Vec<u64> = vec![0; worker_count];
    let mut worker_ready_us: Vec<u64> = vec![0; worker_count];
    let mut node_slots: BTreeMap<String, ScheduledNodeSlot> = BTreeMap::new();

    for node_id in &ordered_nodes {
        let metrics = match node_metrics.get(node_id) {
            Some(m) => m,
            None => continue,
        };

        let mut dep_ready_us: u64 = 0;
        let mut preferred_worker: Option<usize> = None;
        if let Some(preds) = incoming.get(node_id) {
            for pred_id in preds {
                if let Some(pred_slot) = node_slots.get(pred_id) {
                    if pred_slot.end_us > dep_ready_us {
                        dep_ready_us = pred_slot.end_us;
                        preferred_worker = Some(pred_slot.worker_index);
                    } else if pred_slot.end_us == dep_ready_us && preferred_worker.is_none() {
                        preferred_worker = Some(pred_slot.worker_index);
                    }
                }
            }
        }

        let mut chosen_worker: usize = 0;
        let mut best_start: u64 = worker_ready_us[0].max(dep_ready_us);
        for (idx, &ready) in worker_ready_us.iter().enumerate().skip(1) {
            let candidate_start = ready.max(dep_ready_us);
            let is_better = if candidate_start < best_start {
                true
            } else if candidate_start == best_start {
                match preferred_worker {
                    Some(pref) => idx == pref && chosen_worker != pref,
                    None => false,
                }
            } else {
                false
            };
            if is_better {
                best_start = candidate_start;
                chosen_worker = idx;
            }
        }

        let end_us = best_start.saturating_add(metrics.effective_cost_us);
        worker_ready_us[chosen_worker] = end_us;
        worker_busy[chosen_worker] =
            worker_busy[chosen_worker].saturating_add(metrics.effective_cost_us);

        let slot = ScheduledNodeSlot {
            node_id: node_id.clone(),
            wave_index: metrics.wave_index,
            worker_index: chosen_worker,
            start_us: best_start,
            end_us,
            effective_cost_us: metrics.effective_cost_us,
            critical_tail_us: metrics.critical_tail_us,
            slack_us: metrics.slack_us,
            is_critical: metrics.is_critical,
        };
        worker_slots[chosen_worker].push(slot.clone());
        node_slots.insert(node_id.clone(), slot);
    }

    let mut makespan_us: u64 = 0;
    for &ready in &worker_ready_us {
        if ready > makespan_us {
            makespan_us = ready;
        }
    }

    let worker_lanes = finalize_worker_lanes(worker_slots, worker_busy, makespan_us);
    (worker_lanes, node_slots, makespan_us)
}

fn finalize_worker_lanes(
    worker_slots: Vec<Vec<ScheduledNodeSlot>>,
    worker_busy: Vec<u64>,
    makespan_us: u64,
) -> Vec<WorkerLanePlan> {
    let mut lanes = Vec::with_capacity(worker_slots.len());
    for (worker_index, slots) in worker_slots.into_iter().enumerate() {
        let finish_us = match slots.last() {
            Some(last_slot) => last_slot.end_us,
            None => 0,
        };
        let busy_us = worker_busy[worker_index];
        let utilization_bps = compute_ratio_bps(busy_us, makespan_us);
        lanes.push(WorkerLanePlan {
            worker_index,
            slots,
            busy_us,
            finish_us,
            utilization_bps,
        });
    }
    lanes
}

fn audit_wavefront_barriers(
    wavefronts: &[WavefrontLayer],
    edges: &[AudioGraphEdge],
    node_slots: &BTreeMap<String, ScheduledNodeSlot>,
    makespan_us: u64,
    critical_path_us: u64,
    config: &SchedulerConfig,
) -> BarrierMinimizationAudit {
    let raw_barrier_count = wavefronts.len().saturating_sub(1);
    let mut cross_worker_handoff_edges: usize = 0;
    let mut same_worker_local_edges: usize = 0;

    let mut transition_needs_barrier: BTreeMap<usize, bool> = BTreeMap::new();
    for transition_idx in 0..raw_barrier_count {
        transition_needs_barrier.insert(transition_idx, false);
    }

    for edge in edges {
        if let (Some(from_slot), Some(to_slot)) = (
            node_slots.get(&edge.from_node_id),
            node_slots.get(&edge.to_node_id),
        ) {
            if from_slot.worker_index != to_slot.worker_index {
                cross_worker_handoff_edges += 1;
                if to_slot.wave_index > 0 {
                    let boundary = to_slot.wave_index - 1;
                    if let Some(flag) = transition_needs_barrier.get_mut(&boundary) {
                        *flag = true;
                    }
                }
            } else {
                same_worker_local_edges += 1;
            }
        }
    }

    let mut elidable_transition_indices = Vec::new();
    let mut necessary_barrier_count: usize = 0;
    for (transition_idx, needed) in &transition_needs_barrier {
        if *needed {
            necessary_barrier_count += 1;
        } else {
            elidable_transition_indices.push(*transition_idx);
        }
    }

    let elidable_barrier_count = elidable_transition_indices.len();
    let raw_barrier_overhead_us =
        (raw_barrier_count as u64).saturating_mul(config.barrier_sync_cost_us);
    let minimized_barrier_overhead_us =
        (necessary_barrier_count as u64).saturating_mul(config.barrier_sync_cost_us);
    let saved_barrier_overhead_us =
        raw_barrier_overhead_us.saturating_sub(minimized_barrier_overhead_us);
    let cross_worker_handoff_overhead_us =
        (cross_worker_handoff_edges as u64).saturating_mul(config.cross_worker_handoff_cost_us);
    let effective_makespan_with_sync_us = makespan_us
        .saturating_add(minimized_barrier_overhead_us)
        .saturating_add(cross_worker_handoff_overhead_us);

    let verdict = if effective_makespan_with_sync_us > config.audio_buffer_budget_us {
        BarrierAuditVerdict::BudgetExceeded
    } else if elidable_barrier_count > 0 {
        BarrierAuditVerdict::ReducibleBarriers
    } else if config.worker_count > 1
        && makespan_us > 0
        && critical_path_us.saturating_mul(10_000) >= makespan_us.saturating_mul(9_000)
        && wavefronts.iter().all(|w| w.parallelism_width <= 1)
    {
        BarrierAuditVerdict::CriticalPathDominated
    } else {
        BarrierAuditVerdict::Optimal
    };

    BarrierMinimizationAudit {
        raw_barrier_count,
        necessary_barrier_count,
        elidable_barrier_count,
        elidable_transition_indices,
        cross_worker_handoff_edges,
        same_worker_local_edges,
        raw_barrier_overhead_us,
        minimized_barrier_overhead_us,
        saved_barrier_overhead_us,
        cross_worker_handoff_overhead_us,
        effective_makespan_with_sync_us,
        verdict,
    }
}

fn build_diagnostics(
    audit: &BarrierMinimizationAudit,
    load_imbalance_ratio_bps: u32,
    budget_utilization_bps: u32,
    exceeds_realtime_budget: bool,
    config: &SchedulerConfig,
) -> Vec<ScheduleDiagnostic> {
    let mut diagnostics = Vec::new();

    if exceeds_realtime_budget {
        diagnostics.push(ScheduleDiagnostic {
            severity: DiagnosticSeverity::Critical,
            code: "ARCH_W53_BUDGET_OVERFLOW".to_string(),
            message_zh: format!(
                "含同步开销的总完工耗时 {} 微秒已超出实时音频缓冲预算 {} 微秒（预算占用 {} 万分比）",
                audit.effective_makespan_with_sync_us,
                config.audio_buffer_budget_us,
                budget_utilization_bps
            ),
        });
    }

    if audit.elidable_barrier_count > 0 {
        diagnostics.push(ScheduleDiagnostic {
            severity: DiagnosticSeverity::Info,
            code: "ARCH_W53_BARRIER_ELISION".to_string(),
            message_zh: format!(
                "共识别 {} 处可消除的跨波前同步屏障，可降低同步开销 {} 微秒",
                audit.elidable_barrier_count, audit.saved_barrier_overhead_us
            ),
        });
    }

    if load_imbalance_ratio_bps > config.max_imbalance_warning_bps {
        diagnostics.push(ScheduleDiagnostic {
            severity: DiagnosticSeverity::Warning,
            code: "ARCH_W53_LOAD_IMBALANCE".to_string(),
            message_zh: format!(
                "工作线程池负载不均衡度为 {} 万分比，高于告警阈值 {} 万分比",
                load_imbalance_ratio_bps, config.max_imbalance_warning_bps
            ),
        });
    }

    if diagnostics.is_empty() {
        diagnostics.push(ScheduleDiagnostic {
            severity: DiagnosticSeverity::Info,
            code: "ARCH_W53_SCHEDULE_HEALTHY".to_string(),
            message_zh: "音频图波前分层调度与负载均衡状态健康，无异常阻塞风险".to_string(),
        });
    }

    diagnostics
}

fn compute_load_imbalance_bps(worker_lanes: &[WorkerLanePlan]) -> u32 {
    if worker_lanes.is_empty() {
        return 0;
    }
    let mut max_busy: u64 = 0;
    let mut min_busy: u64 = u64::MAX;
    for lane in worker_lanes {
        if lane.busy_us > max_busy {
            max_busy = lane.busy_us;
        }
        if lane.busy_us < min_busy {
            min_busy = lane.busy_us;
        }
    }
    if max_busy == 0 {
        return 0;
    }
    compute_ratio_bps(max_busy.saturating_sub(min_busy), max_busy)
}

fn compute_parallel_efficiency_bps(
    total_work_us: u64,
    makespan_us: u64,
    worker_count: usize,
) -> u32 {
    let denominator = makespan_us.saturating_mul(worker_count as u64);
    compute_ratio_bps(total_work_us, denominator)
}

fn compute_ratio_bps(numerator: u64, denominator: u64) -> u32 {
    if denominator == 0 {
        return 0;
    }
    let scaled = (numerator as u128)
        .saturating_mul(10_000)
        .saturating_div(denominator as u128);
    if scaled > u32::MAX as u128 {
        u32::MAX
    } else {
        scaled as u32
    }
}

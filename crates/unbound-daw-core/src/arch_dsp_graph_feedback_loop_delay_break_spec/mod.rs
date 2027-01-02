use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[cfg(test)]
mod tests;

const MAX_SIMPLE_CYCLES_PER_SCC: usize = 4096;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DspNodeRole {
    InputTrack,
    BusMixer,
    EffectInsert,
    AuxReturn,
    MasterOutput,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DspNodeSpec {
    pub node_id: u32,
    pub label: String,
    pub role: DspNodeRole,
    pub intrinsic_latency_samples: u32,
    pub is_bypassed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RouteEdgeKind {
    MainSignal,
    Sidechain,
    AuxSend,
    ExplicitFeedback,
}

impl RouteEdgeKind {
    pub fn break_priority_rank(self) -> u8 {
        match self {
            Self::ExplicitFeedback => 4,
            Self::AuxSend => 3,
            Self::Sidechain => 2,
            Self::MainSignal => 1,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::ExplicitFeedback => "显式反馈边",
            Self::AuxSend => "辅助发送边",
            Self::Sidechain => "侧链路由边",
            Self::MainSignal => "主信号直通边",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DspRouteEdge {
    pub edge_id: u32,
    pub source_node_id: u32,
    pub target_node_id: u32,
    pub kind: RouteEdgeKind,
    pub linear_gain: f64,
    pub extra_delay_samples: u32,
    pub break_priority_bias: u16,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FeedbackScheduleConfig {
    pub block_size_samples: u32,
    pub sample_rate_hz: u32,
    pub max_loop_gain_linear: f64,
    pub max_feedback_delay_nodes: usize,
    pub max_feedback_delay_budget_samples: u64,
}

impl Default for FeedbackScheduleConfig {
    fn default() -> Self {
        Self {
            block_size_samples: 128,
            sample_rate_hz: 48_000,
            max_loop_gain_linear: 0.98,
            max_feedback_delay_nodes: 32,
            max_feedback_delay_budget_samples: 4096,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StronglyConnectedComponent {
    pub component_index: usize,
    pub node_ids: Vec<u32>,
    pub internal_edge_ids: Vec<u32>,
    pub is_self_loop: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FeedbackBreakDecision {
    pub edge_id: u32,
    pub source_node_id: u32,
    pub target_node_id: u32,
    pub edge_kind: RouteEdgeKind,
    pub cycle_hit_count: usize,
    pub inserted_delay_node_id: u32,
    pub reason_summary: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FeedbackDelayNode {
    pub delay_node_id: u32,
    pub original_edge_id: u32,
    pub write_source_node_id: u32,
    pub read_target_node_id: u32,
    pub delay_samples: u32,
    pub linear_gain: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoopGainCycleReport {
    pub node_ids: Vec<u32>,
    pub edge_ids: Vec<u32>,
    pub round_trip_gain_linear: f64,
    pub round_trip_gain_db: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoopGainAudit {
    pub safety_ceiling_linear: f64,
    pub max_observed_gain_linear: f64,
    pub max_observed_gain_db: f64,
    pub evaluated_cycles: Vec<LoopGainCycleReport>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LatencyBudgetAudit {
    pub block_size_samples: u32,
    pub sample_rate_hz: u32,
    pub inserted_delay_node_count: usize,
    pub total_feedback_delay_samples: u64,
    pub total_feedback_delay_ms: f64,
    pub dag_critical_path_samples: u64,
    pub dag_critical_path_ms: f64,
    pub budget_limit_samples: u64,
    pub within_budget: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DspExecutionSchedule {
    pub detected_cyclic_sccs: Vec<StronglyConnectedComponent>,
    pub break_decisions: Vec<FeedbackBreakDecision>,
    pub inserted_delay_nodes: Vec<FeedbackDelayNode>,
    pub feedback_read_order: Vec<u32>,
    pub topological_node_order: Vec<u32>,
    pub feedback_write_order: Vec<u32>,
    pub loop_gain_audit: LoopGainAudit,
    pub latency_budget_audit: LatencyBudgetAudit,
}

#[derive(Debug, Clone, PartialEq)]
pub enum FeedbackScheduleError {
    InvalidConfig {
        detail: String,
    },
    DuplicateNodeId {
        node_id: u32,
    },
    DuplicateEdgeId {
        edge_id: u32,
    },
    UnknownNodeReference {
        edge_id: u32,
        missing_node_id: u32,
        endpoint_role: &'static str,
    },
    InvalidEdgeGain {
        edge_id: u32,
        linear_gain: f64,
    },
    LoopGainSafetyExceeded {
        cycle_nodes: Vec<u32>,
        cycle_edges: Vec<u32>,
        observed_gain_linear: f64,
        safety_ceiling_linear: f64,
    },
    FeedbackDelayNodeLimitExceeded {
        required_nodes: usize,
        max_allowed_nodes: usize,
    },
    FeedbackDelayBudgetExceeded {
        required_samples: u64,
        budget_limit_samples: u64,
    },
    TopologicalSortIncomplete {
        scheduled_count: usize,
        total_node_count: usize,
    },
}

impl fmt::Display for FeedbackScheduleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig { detail } => {
                write!(f, "调度配置参数非法：{}", detail)
            }
            Self::DuplicateNodeId { node_id } => {
                write!(f, "存在重复的音频路由节点编号：{}", node_id)
            }
            Self::DuplicateEdgeId { edge_id } => {
                write!(f, "存在重复的音频路由边编号：{}", edge_id)
            }
            Self::UnknownNodeReference {
                edge_id,
                missing_node_id,
                endpoint_role,
            } => {
                write!(
                    f,
                    "路由边 {} 引用了不存在的{}节点编号：{}",
                    edge_id, endpoint_role, missing_node_id
                )
            }
            Self::InvalidEdgeGain {
                edge_id,
                linear_gain,
            } => {
                write!(
                    f,
                    "路由边 {} 的线性增益非法（必须为非负有限值）：{}",
                    edge_id, linear_gain
                )
            }
            Self::LoopGainSafetyExceeded {
                cycle_nodes,
                cycle_edges,
                observed_gain_linear,
                safety_ceiling_linear,
            } => {
                write!(
                    f,
                    "检测到反馈环路增益超限，存在自激啸叫风险：环路节点 {:?}，环路边 {:?}，往返线性增益 {:.4} >= 安全上限 {:.4}",
                    cycle_nodes, cycle_edges, observed_gain_linear, safety_ceiling_linear
                )
            }
            Self::FeedbackDelayNodeLimitExceeded {
                required_nodes,
                max_allowed_nodes,
            } => {
                write!(
                    f,
                    "断环所需单块延迟节点数量超限：需要 {} 个，上限 {} 个",
                    required_nodes, max_allowed_nodes
                )
            }
            Self::FeedbackDelayBudgetExceeded {
                required_samples,
                budget_limit_samples,
            } => {
                write!(
                    f,
                    "反馈断环总延迟预算超限：需要 {} 采样点，预算上限 {} 采样点",
                    required_samples, budget_limit_samples
                )
            }
            Self::TopologicalSortIncomplete {
                scheduled_count,
                total_node_count,
            } => {
                write!(
                    f,
                    "断环后拓扑排序未覆盖全部节点：已调度 {} 个，总计 {} 个",
                    scheduled_count, total_node_count
                )
            }
        }
    }
}

impl std::error::Error for FeedbackScheduleError {}

#[derive(Debug, Clone, Default)]
pub struct DspRoutingGraph {
    nodes: BTreeMap<u32, DspNodeSpec>,
    edges: BTreeMap<u32, DspRouteEdge>,
}

impl DspRoutingGraph {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_node(&mut self, node: DspNodeSpec) -> Result<(), FeedbackScheduleError> {
        if self.nodes.contains_key(&node.node_id) {
            return Err(FeedbackScheduleError::DuplicateNodeId {
                node_id: node.node_id,
            });
        }
        self.nodes.insert(node.node_id, node);
        Ok(())
    }

    pub fn add_edge(&mut self, edge: DspRouteEdge) -> Result<(), FeedbackScheduleError> {
        if self.edges.contains_key(&edge.edge_id) {
            return Err(FeedbackScheduleError::DuplicateEdgeId {
                edge_id: edge.edge_id,
            });
        }
        if !self.nodes.contains_key(&edge.source_node_id) {
            return Err(FeedbackScheduleError::UnknownNodeReference {
                edge_id: edge.edge_id,
                missing_node_id: edge.source_node_id,
                endpoint_role: "源端",
            });
        }
        if !self.nodes.contains_key(&edge.target_node_id) {
            return Err(FeedbackScheduleError::UnknownNodeReference {
                edge_id: edge.edge_id,
                missing_node_id: edge.target_node_id,
                endpoint_role: "目标端",
            });
        }
        if !edge.linear_gain.is_finite() || edge.linear_gain < 0.0 {
            return Err(FeedbackScheduleError::InvalidEdgeGain {
                edge_id: edge.edge_id,
                linear_gain: edge.linear_gain,
            });
        }
        self.edges.insert(edge.edge_id, edge);
        Ok(())
    }

    pub fn nodes(&self) -> &BTreeMap<u32, DspNodeSpec> {
        &self.nodes
    }

    pub fn edges(&self) -> &BTreeMap<u32, DspRouteEdge> {
        &self.edges
    }

    pub fn detect_cyclic_sccs(&self) -> Vec<StronglyConnectedComponent> {
        detect_cyclic_sccs_for_edges(&self.nodes, &self.edges)
    }

    pub fn compile_schedule(
        &self,
        config: &FeedbackScheduleConfig,
    ) -> Result<DspExecutionSchedule, FeedbackScheduleError> {
        validate_config(config)?;

        let detected_cyclic_sccs = detect_cyclic_sccs_for_edges(&self.nodes, &self.edges);

        let mut evaluated_cycles = Vec::new();
        let mut max_observed_gain_linear = 0.0_f64;

        for scc in &detected_cyclic_sccs {
            let scc_cycles = enumerate_canonical_cycles_in_scc(scc, &self.edges);
            for cycle in scc_cycles {
                if cycle.round_trip_gain_linear >= config.max_loop_gain_linear {
                    return Err(FeedbackScheduleError::LoopGainSafetyExceeded {
                        cycle_nodes: cycle.node_ids,
                        cycle_edges: cycle.edge_ids,
                        observed_gain_linear: cycle.round_trip_gain_linear,
                        safety_ceiling_linear: config.max_loop_gain_linear,
                    });
                }
                if cycle.round_trip_gain_linear > max_observed_gain_linear {
                    max_observed_gain_linear = cycle.round_trip_gain_linear;
                }
                evaluated_cycles.push(cycle);
            }
        }

        let mut active_edges = self.edges.clone();
        let mut break_decisions = Vec::new();
        let mut inserted_delay_nodes = Vec::new();
        let mut next_delay_node_id = self
            .nodes
            .keys()
            .next_back()
            .copied()
            .unwrap_or(0)
            .saturating_add(10_000);

        loop {
            let current_sccs = detect_cyclic_sccs_for_edges(&self.nodes, &active_edges);
            let Some(target_scc) = current_sccs.first() else {
                break;
            };

            let cycles = enumerate_canonical_cycles_in_scc(target_scc, &active_edges);
            let mut hit_counts: BTreeMap<u32, usize> = BTreeMap::new();
            for cycle in &cycles {
                for &eid in &cycle.edge_ids {
                    let count = hit_counts.entry(eid).or_insert(0);
                    *count += 1;
                }
            }

            let selected_edge_id = select_break_edge(target_scc, &active_edges, &hit_counts);
            let Some(edge_id) = selected_edge_id else {
                break;
            };

            let Some(broken_edge) = active_edges.remove(&edge_id) else {
                break;
            };

            let delay_node_id = next_delay_node_id;
            next_delay_node_id = next_delay_node_id.saturating_add(1);

            let cycle_hit_count = hit_counts.get(&edge_id).copied().unwrap_or(1);
            let reason_summary = format!(
                "按确定性断环优先级选中{}（边 {}：节点 {} -> 节点 {}，覆盖 {} 条环路，增益 {:.3}），插入单块延迟节点 {}",
                broken_edge.kind.display_name(),
                broken_edge.edge_id,
                broken_edge.source_node_id,
                broken_edge.target_node_id,
                cycle_hit_count,
                broken_edge.linear_gain,
                delay_node_id
            );

            break_decisions.push(FeedbackBreakDecision {
                edge_id: broken_edge.edge_id,
                source_node_id: broken_edge.source_node_id,
                target_node_id: broken_edge.target_node_id,
                edge_kind: broken_edge.kind,
                cycle_hit_count,
                inserted_delay_node_id: delay_node_id,
                reason_summary,
            });

            inserted_delay_nodes.push(FeedbackDelayNode {
                delay_node_id,
                original_edge_id: broken_edge.edge_id,
                write_source_node_id: broken_edge.source_node_id,
                read_target_node_id: broken_edge.target_node_id,
                delay_samples: config.block_size_samples,
                linear_gain: broken_edge.linear_gain,
            });
        }

        if inserted_delay_nodes.len() > config.max_feedback_delay_nodes {
            return Err(FeedbackScheduleError::FeedbackDelayNodeLimitExceeded {
                required_nodes: inserted_delay_nodes.len(),
                max_allowed_nodes: config.max_feedback_delay_nodes,
            });
        }

        let total_feedback_delay_samples =
            (inserted_delay_nodes.len() as u64).saturating_mul(config.block_size_samples as u64);
        if total_feedback_delay_samples > config.max_feedback_delay_budget_samples {
            return Err(FeedbackScheduleError::FeedbackDelayBudgetExceeded {
                required_samples: total_feedback_delay_samples,
                budget_limit_samples: config.max_feedback_delay_budget_samples,
            });
        }

        let topological_node_order = kahn_topological_sort(&self.nodes, &active_edges)?;
        let dag_critical_path_samples =
            compute_dag_critical_path_samples(&self.nodes, &active_edges, &topological_node_order);

        let sample_rate_f64 = config.sample_rate_hz as f64;
        let total_feedback_delay_ms =
            (total_feedback_delay_samples as f64) * 1000.0 / sample_rate_f64;
        let dag_critical_path_ms = (dag_critical_path_samples as f64) * 1000.0 / sample_rate_f64;

        let feedback_read_order: Vec<u32> = inserted_delay_nodes
            .iter()
            .map(|node| node.delay_node_id)
            .collect();
        let feedback_write_order = feedback_read_order.clone();

        let loop_gain_audit = LoopGainAudit {
            safety_ceiling_linear: config.max_loop_gain_linear,
            max_observed_gain_linear,
            max_observed_gain_db: linear_to_db(max_observed_gain_linear),
            evaluated_cycles,
        };

        let latency_budget_audit = LatencyBudgetAudit {
            block_size_samples: config.block_size_samples,
            sample_rate_hz: config.sample_rate_hz,
            inserted_delay_node_count: inserted_delay_nodes.len(),
            total_feedback_delay_samples,
            total_feedback_delay_ms,
            dag_critical_path_samples,
            dag_critical_path_ms,
            budget_limit_samples: config.max_feedback_delay_budget_samples,
            within_budget: total_feedback_delay_samples <= config.max_feedback_delay_budget_samples,
        };

        Ok(DspExecutionSchedule {
            detected_cyclic_sccs,
            break_decisions,
            inserted_delay_nodes,
            feedback_read_order,
            topological_node_order,
            feedback_write_order,
            loop_gain_audit,
            latency_budget_audit,
        })
    }
}

fn validate_config(config: &FeedbackScheduleConfig) -> Result<(), FeedbackScheduleError> {
    if config.block_size_samples == 0 {
        return Err(FeedbackScheduleError::InvalidConfig {
            detail: String::from("音频块大小必须大于零"),
        });
    }
    if config.sample_rate_hz == 0 {
        return Err(FeedbackScheduleError::InvalidConfig {
            detail: String::from("采样率必须大于零"),
        });
    }
    if !config.max_loop_gain_linear.is_finite()
        || config.max_loop_gain_linear <= 0.0
        || config.max_loop_gain_linear >= 1.0
    {
        return Err(FeedbackScheduleError::InvalidConfig {
            detail: String::from("环路增益安全上限必须位于开区间 (0.0, 1.0) 内"),
        });
    }
    if config.max_feedback_delay_budget_samples == 0 {
        return Err(FeedbackScheduleError::InvalidConfig {
            detail: String::from("反馈延迟预算上限必须大于零"),
        });
    }
    Ok(())
}

fn linear_to_db(linear: f64) -> f64 {
    if linear <= 0.0 {
        -120.0
    } else {
        20.0 * linear.log10()
    }
}

struct TarjanState {
    next_index: u32,
    indices: BTreeMap<u32, u32>,
    lowlink: BTreeMap<u32, u32>,
    stack: Vec<u32>,
    on_stack: BTreeSet<u32>,
    components: Vec<Vec<u32>>,
}

fn tarjan_visit(node_id: u32, adjacency: &BTreeMap<u32, Vec<u32>>, state: &mut TarjanState) {
    let current_index = state.next_index;
    state.next_index += 1;
    state.indices.insert(node_id, current_index);
    state.lowlink.insert(node_id, current_index);
    state.stack.push(node_id);
    state.on_stack.insert(node_id);

    if let Some(neighbors) = adjacency.get(&node_id) {
        for &neighbor in neighbors {
            if !state.indices.contains_key(&neighbor) {
                tarjan_visit(neighbor, adjacency, state);
                let child_low = state.lowlink.get(&neighbor).copied().unwrap_or(u32::MAX);
                if let Some(node_low) = state.lowlink.get_mut(&node_id)
                    && child_low < *node_low
                {
                    *node_low = child_low;
                }
            } else if state.on_stack.contains(&neighbor) {
                let neighbor_idx = state.indices.get(&neighbor).copied().unwrap_or(u32::MAX);
                if let Some(node_low) = state.lowlink.get_mut(&node_id)
                    && neighbor_idx < *node_low
                {
                    *node_low = neighbor_idx;
                }
            }
        }
    }

    let is_root = state.lowlink.get(&node_id) == state.indices.get(&node_id);
    if is_root {
        let mut comp = Vec::new();
        while let Some(popped) = state.stack.pop() {
            state.on_stack.remove(&popped);
            comp.push(popped);
            if popped == node_id {
                break;
            }
        }
        comp.sort_unstable();
        state.components.push(comp);
    }
}

fn detect_cyclic_sccs_for_edges(
    nodes: &BTreeMap<u32, DspNodeSpec>,
    edges: &BTreeMap<u32, DspRouteEdge>,
) -> Vec<StronglyConnectedComponent> {
    let mut adjacency: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for &node_id in nodes.keys() {
        adjacency.insert(node_id, Vec::new());
    }
    for edge in edges.values() {
        if let Some(list) = adjacency.get_mut(&edge.source_node_id) {
            list.push(edge.target_node_id);
        }
    }
    for list in adjacency.values_mut() {
        list.sort_unstable();
        list.dedup();
    }

    let mut state = TarjanState {
        next_index: 0,
        indices: BTreeMap::new(),
        lowlink: BTreeMap::new(),
        stack: Vec::new(),
        on_stack: BTreeSet::new(),
        components: Vec::new(),
    };

    for &node_id in nodes.keys() {
        if !state.indices.contains_key(&node_id) {
            tarjan_visit(node_id, &adjacency, &mut state);
        }
    }

    let mut raw_cyclic: Vec<(Vec<u32>, Vec<u32>, bool)> = Vec::new();
    for comp_nodes in state.components {
        let comp_set: BTreeSet<u32> = comp_nodes.iter().copied().collect();
        let internal_edges: Vec<u32> = edges
            .values()
            .filter(|e| {
                comp_set.contains(&e.source_node_id) && comp_set.contains(&e.target_node_id)
            })
            .map(|e| e.edge_id)
            .collect();

        if comp_nodes.len() > 1 {
            raw_cyclic.push((comp_nodes, internal_edges, false));
        } else if comp_nodes.len() == 1 && !internal_edges.is_empty() {
            raw_cyclic.push((comp_nodes, internal_edges, true));
        }
    }

    raw_cyclic.sort_by_key(|(comp_nodes, _, _)| comp_nodes.first().copied().unwrap_or(u32::MAX));

    raw_cyclic
        .into_iter()
        .enumerate()
        .map(
            |(component_index, (node_ids, internal_edge_ids, is_self_loop))| {
                StronglyConnectedComponent {
                    component_index,
                    node_ids,
                    internal_edge_ids,
                    is_self_loop,
                }
            },
        )
        .collect()
}

fn enumerate_canonical_cycles_in_scc(
    scc: &StronglyConnectedComponent,
    edges: &BTreeMap<u32, DspRouteEdge>,
) -> Vec<LoopGainCycleReport> {
    let scc_set: BTreeSet<u32> = scc.node_ids.iter().copied().collect();
    let mut outgoing: BTreeMap<u32, Vec<&DspRouteEdge>> = BTreeMap::new();
    for &nid in &scc.node_ids {
        outgoing.insert(nid, Vec::new());
    }
    for &eid in &scc.internal_edge_ids {
        if let Some(edge) = edges.get(&eid)
            && scc_set.contains(&edge.source_node_id)
            && scc_set.contains(&edge.target_node_id)
            && let Some(list) = outgoing.get_mut(&edge.source_node_id)
        {
            list.push(edge);
        }
    }

    let mut results = Vec::new();
    for &start_node in &scc.node_ids {
        let mut path_nodes = vec![start_node];
        let mut path_edges = Vec::new();
        let mut visited = BTreeSet::new();
        visited.insert(start_node);
        dfs_canonical_cycles(
            start_node,
            start_node,
            1.0,
            &outgoing,
            &mut path_nodes,
            &mut path_edges,
            &mut visited,
            &mut results,
        );
        if results.len() >= MAX_SIMPLE_CYCLES_PER_SCC {
            break;
        }
    }

    results
}

#[allow(clippy::too_many_arguments)]
fn dfs_canonical_cycles(
    start_node: u32,
    current_node: u32,
    accumulated_gain: f64,
    outgoing: &BTreeMap<u32, Vec<&DspRouteEdge>>,
    path_nodes: &mut Vec<u32>,
    path_edges: &mut Vec<u32>,
    visited: &mut BTreeSet<u32>,
    results: &mut Vec<LoopGainCycleReport>,
) {
    if results.len() >= MAX_SIMPLE_CYCLES_PER_SCC {
        return;
    }
    let Some(edges_from_curr) = outgoing.get(&current_node) else {
        return;
    };
    for &edge in edges_from_curr {
        let next_node = edge.target_node_id;
        let next_gain = accumulated_gain * edge.linear_gain;
        if next_node == start_node {
            let mut cycle_edges = path_edges.clone();
            cycle_edges.push(edge.edge_id);
            results.push(LoopGainCycleReport {
                node_ids: path_nodes.clone(),
                edge_ids: cycle_edges,
                round_trip_gain_linear: next_gain,
                round_trip_gain_db: linear_to_db(next_gain),
            });
            if results.len() >= MAX_SIMPLE_CYCLES_PER_SCC {
                return;
            }
        } else if next_node > start_node && !visited.contains(&next_node) {
            visited.insert(next_node);
            path_nodes.push(next_node);
            path_edges.push(edge.edge_id);
            dfs_canonical_cycles(
                start_node, next_node, next_gain, outgoing, path_nodes, path_edges, visited,
                results,
            );
            path_edges.pop();
            path_nodes.pop();
            visited.remove(&next_node);
        }
    }
}

fn select_break_edge(
    scc: &StronglyConnectedComponent,
    edges: &BTreeMap<u32, DspRouteEdge>,
    hit_counts: &BTreeMap<u32, usize>,
) -> Option<u32> {
    let mut best: Option<(u8, u16, usize, u64, u32)> = None;
    let mut best_edge_id: Option<u32> = None;

    for &eid in &scc.internal_edge_ids {
        let Some(edge) = edges.get(&eid) else {
            continue;
        };
        let hits = hit_counts.get(&eid).copied().unwrap_or(0);
        if hits == 0 && !scc.is_self_loop {
            continue;
        }
        let kind_rank = edge.kind.break_priority_rank();
        let bias = edge.break_priority_bias;
        let quantized_gain = (edge.linear_gain * 1_000_000.0).round() as u64;
        let inverted_gain = u64::MAX.saturating_sub(quantized_gain);
        let inverted_edge_id = u32::MAX.saturating_sub(edge.edge_id);
        let candidate_key = (kind_rank, bias, hits, inverted_gain, inverted_edge_id);

        if best.is_none_or(|current_best| candidate_key > current_best) {
            best = Some(candidate_key);
            best_edge_id = Some(edge.edge_id);
        }
    }

    best_edge_id
}

fn kahn_topological_sort(
    nodes: &BTreeMap<u32, DspNodeSpec>,
    edges: &BTreeMap<u32, DspRouteEdge>,
) -> Result<Vec<u32>, FeedbackScheduleError> {
    let mut in_degree: BTreeMap<u32, usize> = BTreeMap::new();
    let mut outgoing: BTreeMap<u32, Vec<u32>> = BTreeMap::new();

    for &node_id in nodes.keys() {
        in_degree.insert(node_id, 0);
        outgoing.insert(node_id, Vec::new());
    }

    for edge in edges.values() {
        if let Some(deg) = in_degree.get_mut(&edge.target_node_id) {
            *deg += 1;
        }
        if let Some(list) = outgoing.get_mut(&edge.source_node_id) {
            list.push(edge.target_node_id);
        }
    }

    let mut ready: BTreeSet<u32> = in_degree
        .iter()
        .filter(|(_, deg)| **deg == 0)
        .map(|(&nid, _)| nid)
        .collect();

    let mut order = Vec::with_capacity(nodes.len());
    while let Some(node_id) = ready.pop_first() {
        order.push(node_id);
        if let Some(targets) = outgoing.get(&node_id) {
            for &target in targets {
                if let Some(deg) = in_degree.get_mut(&target) {
                    *deg = deg.saturating_sub(1);
                    if *deg == 0 {
                        ready.insert(target);
                    }
                }
            }
        }
    }

    if order.len() != nodes.len() {
        return Err(FeedbackScheduleError::TopologicalSortIncomplete {
            scheduled_count: order.len(),
            total_node_count: nodes.len(),
        });
    }

    Ok(order)
}

fn compute_dag_critical_path_samples(
    nodes: &BTreeMap<u32, DspNodeSpec>,
    edges: &BTreeMap<u32, DspRouteEdge>,
    topo_order: &[u32],
) -> u64 {
    let mut incoming: BTreeMap<u32, Vec<&DspRouteEdge>> = BTreeMap::new();
    for &nid in nodes.keys() {
        incoming.insert(nid, Vec::new());
    }
    for edge in edges.values() {
        if let Some(list) = incoming.get_mut(&edge.target_node_id) {
            list.push(edge);
        }
    }

    let mut dist: BTreeMap<u32, u64> = BTreeMap::new();
    let mut max_path = 0_u64;

    for &nid in topo_order {
        let node_latency = nodes
            .get(&nid)
            .map(|n| {
                if n.is_bypassed {
                    0
                } else {
                    n.intrinsic_latency_samples as u64
                }
            })
            .unwrap_or(0);

        let best_upstream = incoming
            .get(&nid)
            .map(|in_edges| {
                in_edges
                    .iter()
                    .map(|e| {
                        let src_dist = dist.get(&e.source_node_id).copied().unwrap_or(0);
                        src_dist.saturating_add(e.extra_delay_samples as u64)
                    })
                    .max()
                    .unwrap_or(0)
            })
            .unwrap_or(0);

        let total = best_upstream.saturating_add(node_latency);
        dist.insert(nid, total);
        if total > max_path {
            max_path = total;
        }
    }

    max_path
}

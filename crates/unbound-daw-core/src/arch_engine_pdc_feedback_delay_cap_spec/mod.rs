use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PdcOverflowMode {
    Reject,
    ClampWithWarning,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdcCapPolicy {
    pub sample_rate_hz: u32,
    pub block_size_samples: u32,
    pub max_node_latency_samples: u64,
    pub max_path_latency_samples: u64,
    pub max_compensation_buffer_samples: u64,
    pub max_total_graph_buffer_samples: u64,
    pub max_feedback_loop_delay_samples: u64,
    pub allow_feedback_cycles: bool,
    pub overflow_mode: PdcOverflowMode,
    pub channels_default: u16,
}

impl PdcCapPolicy {
    pub fn default_studio() -> Self {
        Self {
            sample_rate_hz: 48_000,
            block_size_samples: 512,
            max_node_latency_samples: 48_000,
            max_path_latency_samples: 96_000,
            max_compensation_buffer_samples: 96_000,
            max_total_graph_buffer_samples: 1_048_576,
            max_feedback_loop_delay_samples: 48_000,
            allow_feedback_cycles: true,
            overflow_mode: PdcOverflowMode::Reject,
            channels_default: 2,
        }
    }

    pub fn validate(&self) -> Vec<PdcSpecError> {
        let mut errors = Vec::new();
        if self.sample_rate_hz == 0 {
            errors.push(PdcSpecError::new(
                PdcViolationCode::InvalidPolicy,
                "采样率必须大于 0 Hz".to_string(),
                None,
                None,
            ));
        }
        if self.block_size_samples == 0 {
            errors.push(PdcSpecError::new(
                PdcViolationCode::InvalidPolicy,
                "音频块大小必须大于 0 采样点".to_string(),
                None,
                None,
            ));
        }
        if self.channels_default == 0 {
            errors.push(PdcSpecError::new(
                PdcViolationCode::InvalidPolicy,
                "默认声道数必须大于 0".to_string(),
                None,
                None,
            ));
        }
        if self.max_node_latency_samples > self.max_path_latency_samples {
            errors.push(PdcSpecError::new(
                PdcViolationCode::InvalidPolicy,
                format!(
                    "单节点最大延迟 ({}) 不能超过路径最大延迟 ({})",
                    self.max_node_latency_samples, self.max_path_latency_samples
                ),
                None,
                None,
            ));
        }
        if self.max_compensation_buffer_samples > self.max_total_graph_buffer_samples {
            errors.push(PdcSpecError::new(
                PdcViolationCode::InvalidPolicy,
                format!(
                    "单边最大补偿缓冲 ({}) 不能超过全图总缓冲上限 ({})",
                    self.max_compensation_buffer_samples, self.max_total_graph_buffer_samples
                ),
                None,
                None,
            ));
        }
        if self.allow_feedback_cycles && self.max_feedback_loop_delay_samples == 0 {
            errors.push(PdcSpecError::new(
                PdcViolationCode::InvalidPolicy,
                "允许反馈回环时，反馈回环最大延迟预算必须大于 0".to_string(),
                None,
                None,
            ));
        }
        errors
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioNodeSpec {
    pub id: String,
    pub latency_samples: u64,
    pub bypassed: bool,
    pub channels: Option<u16>,
    pub extra_buffer_samples: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioEdgeSpec {
    pub id: String,
    pub from: String,
    pub to: String,
    pub channels: Option<u16>,
    pub is_feedback: bool,
    pub explicit_delay_samples: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioGraphSpec {
    pub nodes: Vec<AudioNodeSpec>,
    pub edges: Vec<AudioEdgeSpec>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PdcViolationCode {
    InvalidPolicy,
    DuplicateNodeId,
    DuplicateEdgeId,
    UnknownEdgeEndpoint,
    InvalidChannelCount,
    NodeLatencyExceeded,
    PathLatencyExceeded,
    EdgeCompensationBufferExceeded,
    TotalGraphBufferExceeded,
    UnmarkedFeedbackCycle,
    FeedbackCycleDisallowed,
    FeedbackLoopZeroDelay,
    FeedbackLoopBudgetExceeded,
    NumericOverflow,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdcSpecError {
    pub code: PdcViolationCode,
    pub message: String,
    pub node_id: Option<String>,
    pub edge_id: Option<String>,
}

impl PdcSpecError {
    pub fn new(
        code: PdcViolationCode,
        message: String,
        node_id: Option<String>,
        edge_id: Option<String>,
    ) -> Self {
        Self {
            code,
            message,
            node_id,
            edge_id,
        }
    }
}

impl fmt::Display for PdcSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for PdcSpecError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdcWarning {
    pub code: PdcViolationCode,
    pub message: String,
    pub edge_id: Option<String>,
    pub requested_samples: u64,
    pub applied_samples: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeCompensationPlan {
    pub node_id: String,
    pub effective_latency_samples: u64,
    pub arrival_latency_samples: u64,
    pub exit_latency_samples: u64,
    pub channels: u16,
    pub node_buffer_samples: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EdgeCompensationPlan {
    pub edge_id: String,
    pub from: String,
    pub to: String,
    pub is_feedback: bool,
    pub channels: u16,
    pub requested_delay_samples: u64,
    pub applied_delay_samples: u64,
    pub clamped: bool,
    pub buffer_samples: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeedbackCycleReport {
    pub edge_id: String,
    pub from: String,
    pub to: String,
    pub forward_latency_samples: u64,
    pub feedback_delay_samples: u64,
    pub round_trip_samples: u64,
    pub within_budget: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdcAllocationReport {
    pub total_graph_latency_samples: u64,
    pub total_compensation_buffer_samples: u64,
    pub total_node_buffer_samples: u64,
    pub total_buffer_samples: u64,
    pub node_plans: BTreeMap<String, NodeCompensationPlan>,
    pub edge_plans: BTreeMap<String, EdgeCompensationPlan>,
    pub feedback_cycles: Vec<FeedbackCycleReport>,
    pub warnings: Vec<PdcWarning>,
}

pub fn samples_to_ms(samples: u64, sample_rate_hz: u32) -> Option<f64> {
    if sample_rate_hz == 0 {
        return None;
    }
    Some((samples as f64) * 1000.0 / (sample_rate_hz as f64))
}

pub fn validate_and_allocate(
    graph: &AudioGraphSpec,
    policy: &PdcCapPolicy,
) -> Result<PdcAllocationReport, Vec<PdcSpecError>> {
    let mut errors = policy.validate();
    let mut warnings = Vec::new();
    let mut node_map: BTreeMap<String, &AudioNodeSpec> = BTreeMap::new();
    let mut edge_ids: BTreeSet<String> = BTreeSet::new();

    for node in &graph.nodes {
        if node.id.trim().is_empty() {
            errors.push(PdcSpecError::new(
                PdcViolationCode::InvalidPolicy,
                "音频节点标识不能为空".to_string(),
                Some(node.id.clone()),
                None,
            ));
            continue;
        }
        if node_map.contains_key(&node.id) {
            errors.push(PdcSpecError::new(
                PdcViolationCode::DuplicateNodeId,
                format!("检测到重复的音频节点标识: {}", node.id),
                Some(node.id.clone()),
                None,
            ));
            continue;
        }
        if let Some(ch) = node.channels
            && ch == 0
        {
            errors.push(PdcSpecError::new(
                PdcViolationCode::InvalidChannelCount,
                format!("节点 {} 的声道数必须大于 0", node.id),
                Some(node.id.clone()),
                None,
            ));
        }
        let eff_latency = if node.bypassed {
            0
        } else {
            node.latency_samples
        };
        if eff_latency > policy.max_node_latency_samples {
            errors.push(PdcSpecError::new(
                PdcViolationCode::NodeLatencyExceeded,
                format!(
                    "节点 {} 的有效延迟 ({}) 超过单节点上限 ({})",
                    node.id, eff_latency, policy.max_node_latency_samples
                ),
                Some(node.id.clone()),
                None,
            ));
        }
        node_map.insert(node.id.clone(), node);
    }

    let mut forward_edges: Vec<&AudioEdgeSpec> = Vec::new();
    let mut feedback_edges: Vec<&AudioEdgeSpec> = Vec::new();

    for edge in &graph.edges {
        if edge.id.trim().is_empty() {
            errors.push(PdcSpecError::new(
                PdcViolationCode::InvalidPolicy,
                "音频连线标识不能为空".to_string(),
                None,
                Some(edge.id.clone()),
            ));
            continue;
        }
        if !edge_ids.insert(edge.id.clone()) {
            errors.push(PdcSpecError::new(
                PdcViolationCode::DuplicateEdgeId,
                format!("检测到重复的音频连线标识: {}", edge.id),
                None,
                Some(edge.id.clone()),
            ));
            continue;
        }
        if !node_map.contains_key(&edge.from) || !node_map.contains_key(&edge.to) {
            errors.push(PdcSpecError::new(
                PdcViolationCode::UnknownEdgeEndpoint,
                format!(
                    "连线 {} 引用了不存在的端点: {} -> {}",
                    edge.id, edge.from, edge.to
                ),
                None,
                Some(edge.id.clone()),
            ));
            continue;
        }
        if let Some(ch) = edge.channels
            && ch == 0
        {
            errors.push(PdcSpecError::new(
                PdcViolationCode::InvalidChannelCount,
                format!("连线 {} 的声道数必须大于 0", edge.id),
                None,
                Some(edge.id.clone()),
            ));
        }
        if edge.is_feedback {
            if !policy.allow_feedback_cycles {
                errors.push(PdcSpecError::new(
                    PdcViolationCode::FeedbackCycleDisallowed,
                    format!("策略禁止反馈回环，但连线 {} 被标记为反馈边", edge.id),
                    None,
                    Some(edge.id.clone()),
                ));
            }
            feedback_edges.push(edge);
        } else {
            forward_edges.push(edge);
        }
    }

    if !errors.is_empty() {
        return Err(errors);
    }

    let mut indegree: BTreeMap<String, usize> = BTreeMap::new();
    let mut adj: BTreeMap<String, Vec<&AudioEdgeSpec>> = BTreeMap::new();
    let mut rev_adj: BTreeMap<String, Vec<&AudioEdgeSpec>> = BTreeMap::new();

    for node_id in node_map.keys() {
        indegree.insert(node_id.clone(), 0);
        adj.insert(node_id.clone(), Vec::new());
        rev_adj.insert(node_id.clone(), Vec::new());
    }

    for edge in &forward_edges {
        if let Some(deg) = indegree.get_mut(&edge.to) {
            *deg += 1;
        }
        if let Some(list) = adj.get_mut(&edge.from) {
            list.push(edge);
        }
        if let Some(list) = rev_adj.get_mut(&edge.to) {
            list.push(edge);
        }
    }

    let mut queue: VecDeque<String> = VecDeque::new();
    for (node_id, deg) in &indegree {
        if *deg == 0 {
            queue.push_back(node_id.clone());
        }
    }

    let mut topo_order: Vec<String> = Vec::with_capacity(node_map.len());
    while let Some(u) = queue.pop_front() {
        if let Some(out_edges) = adj.get(&u) {
            for edge in out_edges {
                if let Some(deg) = indegree.get_mut(&edge.to) {
                    *deg -= 1;
                    if *deg == 0 {
                        queue.push_back(edge.to.clone());
                    }
                }
            }
        }
        topo_order.push(u);
    }

    if topo_order.len() != node_map.len() {
        errors.push(PdcSpecError::new(
            PdcViolationCode::UnmarkedFeedbackCycle,
            "前向音频图中检测到未标记为反馈边的环路".to_string(),
            None,
            None,
        ));
        return Err(errors);
    }

    let mut arrival_latency: BTreeMap<String, u64> = BTreeMap::new();
    let mut exit_latency: BTreeMap<String, u64> = BTreeMap::new();
    let mut node_plans: BTreeMap<String, NodeCompensationPlan> = BTreeMap::new();
    let mut total_graph_latency: u64 = 0;
    let mut total_node_buffer_samples: u64 = 0;

    for node_id in &topo_order {
        let Some(node) = node_map.get(node_id) else {
            continue;
        };
        let mut max_arrival = 0_u64;
        if let Some(in_edges) = rev_adj.get(node_id) {
            for edge in in_edges {
                let src_exit = exit_latency.get(&edge.from).copied().unwrap_or(0);
                let Some(edge_arrival) = src_exit.checked_add(edge.explicit_delay_samples) else {
                    errors.push(PdcSpecError::new(
                        PdcViolationCode::NumericOverflow,
                        format!("连线 {} 到达延迟计算发生整数溢出", edge.id),
                        Some(node_id.clone()),
                        Some(edge.id.clone()),
                    ));
                    continue;
                };
                if edge_arrival > max_arrival {
                    max_arrival = edge_arrival;
                }
            }
        }
        let eff_latency = if node.bypassed {
            0
        } else {
            node.latency_samples
        };
        let Some(node_exit) = max_arrival.checked_add(eff_latency) else {
            errors.push(PdcSpecError::new(
                PdcViolationCode::NumericOverflow,
                format!("节点 {} 出口延迟计算发生整数溢出", node_id),
                Some(node_id.clone()),
                None,
            ));
            continue;
        };
        if node_exit > policy.max_path_latency_samples {
            errors.push(PdcSpecError::new(
                PdcViolationCode::PathLatencyExceeded,
                format!(
                    "节点 {} 的累计路径延迟 ({}) 超过路径上限 ({})",
                    node_id, node_exit, policy.max_path_latency_samples
                ),
                Some(node_id.clone()),
                None,
            ));
        }
        if node_exit > total_graph_latency {
            total_graph_latency = node_exit;
        }
        let ch = node.channels.unwrap_or(policy.channels_default);
        let Some(node_buf) = node.extra_buffer_samples.checked_mul(ch as u64) else {
            errors.push(PdcSpecError::new(
                PdcViolationCode::NumericOverflow,
                format!("节点 {} 缓冲采样数计算发生整数溢出", node_id),
                Some(node_id.clone()),
                None,
            ));
            continue;
        };
        let Some(next_total_node_buf) = total_node_buffer_samples.checked_add(node_buf) else {
            errors.push(PdcSpecError::new(
                PdcViolationCode::NumericOverflow,
                "全图节点附加缓冲累计发生整数溢出".to_string(),
                Some(node_id.clone()),
                None,
            ));
            continue;
        };
        total_node_buffer_samples = next_total_node_buf;
        arrival_latency.insert(node_id.clone(), max_arrival);
        exit_latency.insert(node_id.clone(), node_exit);
        node_plans.insert(
            node_id.clone(),
            NodeCompensationPlan {
                node_id: node_id.clone(),
                effective_latency_samples: eff_latency,
                arrival_latency_samples: max_arrival,
                exit_latency_samples: node_exit,
                channels: ch,
                node_buffer_samples: node_buf,
            },
        );
    }

    let mut edge_plans: BTreeMap<String, EdgeCompensationPlan> = BTreeMap::new();
    let mut total_compensation_buffer_samples: u64 = 0;

    for edge in &forward_edges {
        let src_exit = exit_latency.get(&edge.from).copied().unwrap_or(0);
        let dst_arrival = arrival_latency.get(&edge.to).copied().unwrap_or(0);
        let Some(src_with_explicit) = src_exit.checked_add(edge.explicit_delay_samples) else {
            errors.push(PdcSpecError::new(
                PdcViolationCode::NumericOverflow,
                format!("连线 {} 补偿计算发生整数溢出", edge.id),
                None,
                Some(edge.id.clone()),
            ));
            continue;
        };
        let needed_comp = dst_arrival.saturating_sub(src_with_explicit);
        let Some(requested_delay) = edge.explicit_delay_samples.checked_add(needed_comp) else {
            errors.push(PdcSpecError::new(
                PdcViolationCode::NumericOverflow,
                format!("连线 {} 总延迟计算发生整数溢出", edge.id),
                None,
                Some(edge.id.clone()),
            ));
            continue;
        };
        let (applied_delay, clamped) = if requested_delay > policy.max_compensation_buffer_samples {
            match policy.overflow_mode {
                PdcOverflowMode::Reject => {
                    errors.push(PdcSpecError::new(
                        PdcViolationCode::EdgeCompensationBufferExceeded,
                        format!(
                            "连线 {} 所需补偿缓冲 ({}) 超过单边上限 ({})",
                            edge.id, requested_delay, policy.max_compensation_buffer_samples
                        ),
                        None,
                        Some(edge.id.clone()),
                    ));
                    (policy.max_compensation_buffer_samples, true)
                }
                PdcOverflowMode::ClampWithWarning => {
                    warnings.push(PdcWarning {
                        code: PdcViolationCode::EdgeCompensationBufferExceeded,
                        message: format!(
                            "连线 {} 的补偿缓冲已从 {} 裁剪至上限 {}",
                            edge.id, requested_delay, policy.max_compensation_buffer_samples
                        ),
                        edge_id: Some(edge.id.clone()),
                        requested_samples: requested_delay,
                        applied_samples: policy.max_compensation_buffer_samples,
                    });
                    (policy.max_compensation_buffer_samples, true)
                }
            }
        } else {
            (requested_delay, false)
        };
        let ch = edge.channels.unwrap_or(policy.channels_default);
        let Some(edge_buf) = applied_delay.checked_mul(ch as u64) else {
            errors.push(PdcSpecError::new(
                PdcViolationCode::NumericOverflow,
                format!("连线 {} 缓冲采样数计算发生整数溢出", edge.id),
                None,
                Some(edge.id.clone()),
            ));
            continue;
        };
        let Some(next_comp_total) = total_compensation_buffer_samples.checked_add(edge_buf) else {
            errors.push(PdcSpecError::new(
                PdcViolationCode::NumericOverflow,
                "全图补偿缓冲累计发生整数溢出".to_string(),
                None,
                Some(edge.id.clone()),
            ));
            continue;
        };
        total_compensation_buffer_samples = next_comp_total;
        edge_plans.insert(
            edge.id.clone(),
            EdgeCompensationPlan {
                edge_id: edge.id.clone(),
                from: edge.from.clone(),
                to: edge.to.clone(),
                is_feedback: false,
                channels: ch,
                requested_delay_samples: requested_delay,
                applied_delay_samples: applied_delay,
                clamped,
                buffer_samples: edge_buf,
            },
        );
    }

    let mut feedback_cycles: Vec<FeedbackCycleReport> = Vec::new();
    for edge in &feedback_edges {
        if edge.explicit_delay_samples == 0 {
            errors.push(PdcSpecError::new(
                PdcViolationCode::FeedbackLoopZeroDelay,
                format!(
                    "反馈边 {} 必须配置大于 0 的显式延迟以避免零延迟回环",
                    edge.id
                ),
                None,
                Some(edge.id.clone()),
            ));
        }
        let forward_latency = longest_forward_path_latency(&edge.to, &edge.from, &adj, &node_map);
        let Some(round_trip) = forward_latency.checked_add(edge.explicit_delay_samples) else {
            errors.push(PdcSpecError::new(
                PdcViolationCode::NumericOverflow,
                format!("反馈边 {} 回环总延迟计算发生整数溢出", edge.id),
                None,
                Some(edge.id.clone()),
            ));
            continue;
        };
        let within_budget = round_trip <= policy.max_feedback_loop_delay_samples;
        if !within_budget {
            errors.push(PdcSpecError::new(
                PdcViolationCode::FeedbackLoopBudgetExceeded,
                format!(
                    "反馈边 {} 的回环往返延迟 ({}) 超过反馈预算上限 ({})",
                    edge.id, round_trip, policy.max_feedback_loop_delay_samples
                ),
                None,
                Some(edge.id.clone()),
            ));
        }
        let (applied_delay, clamped) =
            if edge.explicit_delay_samples > policy.max_compensation_buffer_samples {
                match policy.overflow_mode {
                    PdcOverflowMode::Reject => {
                        errors.push(PdcSpecError::new(
                            PdcViolationCode::EdgeCompensationBufferExceeded,
                            format!(
                                "反馈边 {} 显式缓冲 ({}) 超过单边上限 ({})",
                                edge.id,
                                edge.explicit_delay_samples,
                                policy.max_compensation_buffer_samples
                            ),
                            None,
                            Some(edge.id.clone()),
                        ));
                        (policy.max_compensation_buffer_samples, true)
                    }
                    PdcOverflowMode::ClampWithWarning => {
                        warnings.push(PdcWarning {
                            code: PdcViolationCode::EdgeCompensationBufferExceeded,
                            message: format!(
                                "反馈边 {} 的显式缓冲已从 {} 裁剪至上限 {}",
                                edge.id,
                                edge.explicit_delay_samples,
                                policy.max_compensation_buffer_samples
                            ),
                            edge_id: Some(edge.id.clone()),
                            requested_samples: edge.explicit_delay_samples,
                            applied_samples: policy.max_compensation_buffer_samples,
                        });
                        (policy.max_compensation_buffer_samples, true)
                    }
                }
            } else {
                (edge.explicit_delay_samples, false)
            };
        let ch = edge.channels.unwrap_or(policy.channels_default);
        let Some(edge_buf) = applied_delay.checked_mul(ch as u64) else {
            errors.push(PdcSpecError::new(
                PdcViolationCode::NumericOverflow,
                format!("反馈边 {} 缓冲采样数计算发生整数溢出", edge.id),
                None,
                Some(edge.id.clone()),
            ));
            continue;
        };
        let Some(next_comp_total) = total_compensation_buffer_samples.checked_add(edge_buf) else {
            errors.push(PdcSpecError::new(
                PdcViolationCode::NumericOverflow,
                "全图反馈缓冲累计发生整数溢出".to_string(),
                None,
                Some(edge.id.clone()),
            ));
            continue;
        };
        total_compensation_buffer_samples = next_comp_total;
        edge_plans.insert(
            edge.id.clone(),
            EdgeCompensationPlan {
                edge_id: edge.id.clone(),
                from: edge.from.clone(),
                to: edge.to.clone(),
                is_feedback: true,
                channels: ch,
                requested_delay_samples: edge.explicit_delay_samples,
                applied_delay_samples: applied_delay,
                clamped,
                buffer_samples: edge_buf,
            },
        );
        feedback_cycles.push(FeedbackCycleReport {
            edge_id: edge.id.clone(),
            from: edge.from.clone(),
            to: edge.to.clone(),
            forward_latency_samples: forward_latency,
            feedback_delay_samples: edge.explicit_delay_samples,
            round_trip_samples: round_trip,
            within_budget,
        });
    }

    let Some(total_buffer_samples) =
        total_compensation_buffer_samples.checked_add(total_node_buffer_samples)
    else {
        errors.push(PdcSpecError::new(
            PdcViolationCode::NumericOverflow,
            "全图总缓冲采样数计算发生整数溢出".to_string(),
            None,
            None,
        ));
        return Err(errors);
    };

    if total_buffer_samples > policy.max_total_graph_buffer_samples {
        errors.push(PdcSpecError::new(
            PdcViolationCode::TotalGraphBufferExceeded,
            format!(
                "全图总缓冲需求 ({}) 超过预算上限 ({})",
                total_buffer_samples, policy.max_total_graph_buffer_samples
            ),
            None,
            None,
        ));
    }

    if !errors.is_empty() {
        return Err(errors);
    }

    Ok(PdcAllocationReport {
        total_graph_latency_samples: total_graph_latency,
        total_compensation_buffer_samples,
        total_node_buffer_samples,
        total_buffer_samples,
        node_plans,
        edge_plans,
        feedback_cycles,
        warnings,
    })
}

fn longest_forward_path_latency(
    start: &str,
    target: &str,
    adj: &BTreeMap<String, Vec<&AudioEdgeSpec>>,
    node_map: &BTreeMap<String, &AudioNodeSpec>,
) -> u64 {
    let mut best_to: BTreeMap<String, u64> = BTreeMap::new();
    let mut queue: VecDeque<String> = VecDeque::new();
    let start_latency = node_map
        .get(start)
        .map(|n| if n.bypassed { 0 } else { n.latency_samples })
        .unwrap_or(0);
    best_to.insert(start.to_string(), start_latency);
    queue.push_back(start.to_string());

    while let Some(u) = queue.pop_front() {
        let u_lat = best_to.get(&u).copied().unwrap_or(0);
        if let Some(edges) = adj.get(&u) {
            for edge in edges {
                let v_node_lat = node_map
                    .get(&edge.to)
                    .map(|n| if n.bypassed { 0 } else { n.latency_samples })
                    .unwrap_or(0);
                let cand = u_lat
                    .saturating_add(edge.explicit_delay_samples)
                    .saturating_add(v_node_lat);
                let current = best_to.get(&edge.to).copied().unwrap_or(0);
                if cand > current {
                    best_to.insert(edge.to.clone(), cand);
                    queue.push_back(edge.to.clone());
                }
            }
        }
    }

    best_to.get(target).copied().unwrap_or(0)
}

pub fn format_errors_zh(errors: &[PdcSpecError]) -> String {
    if errors.is_empty() {
        return "无错误".to_string();
    }
    let mut out = String::new();
    for (idx, err) in errors.iter().enumerate() {
        if idx > 0 {
            out.push('\n');
        }
        out.push_str(&format!("{}. {}", idx + 1, err.message));
    }
    out
}

pub fn render_report_summary_zh(report: &PdcAllocationReport, sample_rate_hz: u32) -> String {
    let latency_ms = samples_to_ms(report.total_graph_latency_samples, sample_rate_hz)
        .map(|ms| format!("{ms:.2} ms"))
        .unwrap_or_else(|| "未知".to_string());
    format!(
        "全图总延迟: {} 采样点 ({}); 补偿缓冲: {} 采样点; 节点缓冲: {} 采样点; 总缓冲: {} 采样点; 反馈回环数: {}; 告警数: {}",
        report.total_graph_latency_samples,
        latency_ms,
        report.total_compensation_buffer_samples,
        report.total_node_buffer_samples,
        report.total_buffer_samples,
        report.feedback_cycles.len(),
        report.warnings.len()
    )
}

#[cfg(test)]
mod tests;

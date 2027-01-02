use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId(u64);

impl NodeId {
    pub fn new(value: u64) -> Self {
        Self(value)
    }

    pub fn get(self) -> u64 {
        self.0
    }
}

impl fmt::Display for NodeId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EdgeId(u64);

impl EdgeId {
    pub fn new(value: u64) -> Self {
        Self(value)
    }

    pub fn get(self) -> u64 {
        self.0
    }
}

impl fmt::Display for EdgeId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct InsertSlotId(u64);

impl InsertSlotId {
    pub fn new(value: u64) -> Self {
        Self(value)
    }

    pub fn get(self) -> u64 {
        self.0
    }
}

impl fmt::Display for InsertSlotId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NodeRole {
    Input,
    Processor,
    Bus,
    DelayLine,
    Output,
    SidechainTap,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EdgeKind {
    Signal,
    FeedbackReturn,
    Sidechain,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum InsertSlotPolicy {
    AllowFeedbackDelay,
    ForbidFeedbackDelay,
    FixedLatencyOnly,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphNode {
    pub id: NodeId,
    pub label: String,
    pub role: NodeRole,
    pub sample_rate_hz: u32,
    pub channel_count: u16,
    pub internal_latency_samples: u64,
    pub allows_feedback_insert: bool,
    pub bypassed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GraphEdge {
    pub id: EdgeId,
    pub source: NodeId,
    pub target: NodeId,
    pub kind: EdgeKind,
    pub channel_count: u16,
    pub gain_db: f64,
    pub muted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DelayInsertPoint {
    pub id: InsertSlotId,
    pub edge_id: EdgeId,
    pub delay_samples: u64,
    pub min_delay_samples: u64,
    pub max_delay_samples: u64,
    pub policy: InsertSlotPolicy,
    pub realtime_safe: bool,
    pub active: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ValidatorConfig {
    pub block_size_samples: u64,
    pub max_feedback_gain_db: f64,
    pub max_total_loop_delay_samples: u64,
    pub require_explicit_feedback_edge: bool,
    pub allow_bypassed_delay_in_cycle: bool,
    pub require_realtime_safe_insert: bool,
    pub require_matching_sample_rate: bool,
    pub require_matching_channels: bool,
}

impl Default for ValidatorConfig {
    fn default() -> Self {
        Self {
            block_size_samples: 64,
            max_feedback_gain_db: -0.5,
            max_total_loop_delay_samples: 48_000,
            require_explicit_feedback_edge: false,
            allow_bypassed_delay_in_cycle: false,
            require_realtime_safe_insert: true,
            require_matching_sample_rate: true,
            require_matching_channels: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum InsertPointStatus {
    Valid,
    RedundantOutsideCycle,
    Invalid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ValidationIssueKind {
    InvalidConfig,
    EmptyLabel,
    InvalidSampleRate,
    InvalidChannelCount,
    DuplicateNode,
    DuplicateEdge,
    DuplicateInsertPoint,
    MissingNodeReference,
    MissingEdgeReference,
    SampleRateMismatch,
    ChannelCountMismatch,
    DelayBelowBlockSize,
    DelayOutOfSlotBounds,
    SlotPolicyForbidsFeedback,
    TargetNodeForbidsInsert,
    NonRealtimeInsert,
    InactiveOrBypassedDelay,
    MissingExplicitFeedbackTag,
    FeedbackGainExceeded,
    LoopDelayBudgetExceeded,
    ZeroDelayFeedbackCycle,
    NonFiniteGain,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationIssue {
    pub kind: ValidationIssueKind,
    pub node_id: Option<NodeId>,
    pub edge_id: Option<EdgeId>,
    pub slot_id: Option<InsertSlotId>,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FeedbackCycle {
    pub nodes: Vec<NodeId>,
    pub edges: Vec<EdgeId>,
    pub canonical_key: String,
    pub total_delay_samples: u64,
    pub total_internal_latency_samples: u64,
    pub has_explicit_feedback_edge: bool,
    pub has_valid_insert: bool,
    pub gain_sum_db: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InsertValidationResult {
    pub slot_id: InsertSlotId,
    pub edge_id: EdgeId,
    pub covers_cycle_count: usize,
    pub effective_delay_samples: u64,
    pub status: InsertPointStatus,
    pub issues: Vec<ValidationIssue>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationSummary {
    pub node_count: usize,
    pub edge_count: usize,
    pub insert_count: usize,
    pub cycle_count: usize,
    pub valid_cycle_count: usize,
    pub invalid_cycle_count: usize,
    pub redundant_insert_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GraphValidationReport {
    pub is_valid: bool,
    pub cycles: Vec<FeedbackCycle>,
    pub insert_results: Vec<InsertValidationResult>,
    pub issues: Vec<ValidationIssue>,
    pub summary: ValidationSummary,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ValidatorError {
    ZeroBlockSize,
    NonFiniteFeedbackGainLimit,
    ZeroLoopDelayBudget,
    MissingEdge(EdgeId),
    DuplicateInsertPoint(InsertSlotId),
    GraphInvalid(String),
}

impl fmt::Display for ValidatorError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroBlockSize => write!(formatter, "块大小采样数必须大于零"),
            Self::NonFiniteFeedbackGainLimit => write!(formatter, "反馈增益上限必须是有限数值"),
            Self::ZeroLoopDelayBudget => write!(formatter, "反馈环总延迟预算必须大于零"),
            Self::MissingEdge(edge_id) => write!(formatter, "未找到边编号 {}", edge_id),
            Self::DuplicateInsertPoint(slot_id) => {
                write!(formatter, "延迟插入点编号 {} 重复", slot_id)
            }
            Self::GraphInvalid(detail) => write!(formatter, "路由图校验失败：{}", detail),
        }
    }
}

impl Error for ValidatorError {}

#[derive(Debug, Clone)]
pub struct FeedbackDelayInsertValidator {
    config: ValidatorConfig,
}

impl FeedbackDelayInsertValidator {
    pub fn new(config: ValidatorConfig) -> Result<Self, ValidatorError> {
        if config.block_size_samples == 0 {
            return Err(ValidatorError::ZeroBlockSize);
        }
        if !config.max_feedback_gain_db.is_finite() {
            return Err(ValidatorError::NonFiniteFeedbackGainLimit);
        }
        if config.max_total_loop_delay_samples == 0 {
            return Err(ValidatorError::ZeroLoopDelayBudget);
        }
        Ok(Self { config })
    }

    pub fn config(&self) -> &ValidatorConfig {
        &self.config
    }

    pub fn validate(
        &self,
        nodes: &[GraphNode],
        edges: &[GraphEdge],
        inserts: &[DelayInsertPoint],
    ) -> GraphValidationReport {
        let mut issues = Vec::new();
        let mut node_map: BTreeMap<NodeId, &GraphNode> = BTreeMap::new();
        let mut edge_map: BTreeMap<EdgeId, &GraphEdge> = BTreeMap::new();
        let mut insert_map: BTreeMap<InsertSlotId, &DelayInsertPoint> = BTreeMap::new();
        let mut inserts_by_edge: BTreeMap<EdgeId, Vec<&DelayInsertPoint>> = BTreeMap::new();
        let mut adjacency: BTreeMap<NodeId, Vec<&GraphEdge>> = BTreeMap::new();

        for node in nodes {
            if node.label.trim().is_empty() {
                issues.push(ValidationIssue {
                    kind: ValidationIssueKind::EmptyLabel,
                    node_id: Some(node.id),
                    edge_id: None,
                    slot_id: None,
                    message: format!("节点 {} 名称为空", node.id),
                });
            }
            if node.sample_rate_hz == 0 {
                issues.push(ValidationIssue {
                    kind: ValidationIssueKind::InvalidSampleRate,
                    node_id: Some(node.id),
                    edge_id: None,
                    slot_id: None,
                    message: format!("节点 {} 采样率必须大于零", node.id),
                });
            }
            if node.channel_count == 0 {
                issues.push(ValidationIssue {
                    kind: ValidationIssueKind::InvalidChannelCount,
                    node_id: Some(node.id),
                    edge_id: None,
                    slot_id: None,
                    message: format!("节点 {} 通道数必须大于零", node.id),
                });
            }
            if node_map.insert(node.id, node).is_some() {
                issues.push(ValidationIssue {
                    kind: ValidationIssueKind::DuplicateNode,
                    node_id: Some(node.id),
                    edge_id: None,
                    slot_id: None,
                    message: format!("节点编号 {} 重复定义", node.id),
                });
            }
        }

        for edge in edges {
            if edge.channel_count == 0 {
                issues.push(ValidationIssue {
                    kind: ValidationIssueKind::InvalidChannelCount,
                    node_id: None,
                    edge_id: Some(edge.id),
                    slot_id: None,
                    message: format!("边 {} 通道数必须大于零", edge.id),
                });
            }
            if !edge.gain_db.is_finite() {
                issues.push(ValidationIssue {
                    kind: ValidationIssueKind::NonFiniteGain,
                    node_id: None,
                    edge_id: Some(edge.id),
                    slot_id: None,
                    message: format!("边 {} 增益不是有限数值", edge.id),
                });
            }
            if edge_map.insert(edge.id, edge).is_some() {
                issues.push(ValidationIssue {
                    kind: ValidationIssueKind::DuplicateEdge,
                    node_id: None,
                    edge_id: Some(edge.id),
                    slot_id: None,
                    message: format!("边编号 {} 重复定义", edge.id),
                });
                continue;
            }
            let source_node = node_map.get(&edge.source).copied();
            let target_node = node_map.get(&edge.target).copied();
            if source_node.is_none() {
                issues.push(ValidationIssue {
                    kind: ValidationIssueKind::MissingNodeReference,
                    node_id: Some(edge.source),
                    edge_id: Some(edge.id),
                    slot_id: None,
                    message: format!("边 {} 引用了不存在的源节点 {}", edge.id, edge.source),
                });
            }
            if target_node.is_none() {
                issues.push(ValidationIssue {
                    kind: ValidationIssueKind::MissingNodeReference,
                    node_id: Some(edge.target),
                    edge_id: Some(edge.id),
                    slot_id: None,
                    message: format!("边 {} 引用了不存在的目标节点 {}", edge.id, edge.target),
                });
            }
            if let (Some(src), Some(dst)) = (source_node, target_node) {
                if self.config.require_matching_sample_rate
                    && src.sample_rate_hz != 0
                    && dst.sample_rate_hz != 0
                    && src.sample_rate_hz != dst.sample_rate_hz
                {
                    issues.push(ValidationIssue {
                        kind: ValidationIssueKind::SampleRateMismatch,
                        node_id: None,
                        edge_id: Some(edge.id),
                        slot_id: None,
                        message: format!(
                            "边 {} 连接的节点采样率不一致：源 {} 赫兹与目标 {} 赫兹",
                            edge.id, src.sample_rate_hz, dst.sample_rate_hz
                        ),
                    });
                }
                if self.config.require_matching_channels
                    && (edge.channel_count != src.channel_count
                        || edge.channel_count != dst.channel_count)
                {
                    issues.push(ValidationIssue {
                        kind: ValidationIssueKind::ChannelCountMismatch,
                        node_id: None,
                        edge_id: Some(edge.id),
                        slot_id: None,
                        message: format!(
                            "边 {} 通道数 {} 与源节点 {} 或目标节点 {} 不匹配",
                            edge.id, edge.channel_count, src.channel_count, dst.channel_count
                        ),
                    });
                }
                if !edge.muted {
                    adjacency.entry(edge.source).or_default().push(edge);
                }
            }
        }

        for list in adjacency.values_mut() {
            list.sort_by_key(|edge| (edge.target, edge.id));
        }

        for slot in inserts {
            if insert_map.insert(slot.id, slot).is_some() {
                issues.push(ValidationIssue {
                    kind: ValidationIssueKind::DuplicateInsertPoint,
                    node_id: None,
                    edge_id: Some(slot.edge_id),
                    slot_id: Some(slot.id),
                    message: format!("延迟插入点编号 {} 重复定义", slot.id),
                });
                continue;
            }
            if !edge_map.contains_key(&slot.edge_id) {
                issues.push(ValidationIssue {
                    kind: ValidationIssueKind::MissingEdgeReference,
                    node_id: None,
                    edge_id: Some(slot.edge_id),
                    slot_id: Some(slot.id),
                    message: format!("延迟插入点 {} 引用了不存在的边 {}", slot.id, slot.edge_id),
                });
                continue;
            }
            inserts_by_edge.entry(slot.edge_id).or_default().push(slot);
        }

        let raw_cycles = detect_canonical_cycles(&node_map, &adjacency);
        let mut edge_cycle_count: BTreeMap<EdgeId, usize> = BTreeMap::new();
        for (_, cycle_edges) in &raw_cycles {
            for edge_id in cycle_edges {
                *edge_cycle_count.entry(*edge_id).or_insert(0) += 1;
            }
        }

        let mut insert_results = Vec::new();
        let mut valid_slot_delay_by_edge: BTreeMap<EdgeId, u64> = BTreeMap::new();
        let mut redundant_insert_count = 0usize;

        for slot in insert_map.values().copied() {
            let Some(edge) = edge_map.get(&slot.edge_id).copied() else {
                continue;
            };
            let src_node = node_map.get(&edge.source).copied();
            let dst_node = node_map.get(&edge.target).copied();
            let covers_cycle_count = match edge_cycle_count.get(&slot.edge_id).copied() {
                Some(count) => count,
                None => 0,
            };
            let slot_issues = self.evaluate_insert_slot(slot, edge, src_node, dst_node);

            let effective_delay_samples = if slot.active && slot_issues.is_empty() {
                slot.delay_samples
            } else {
                0
            };

            let status = if !slot_issues.is_empty() {
                InsertPointStatus::Invalid
            } else if covers_cycle_count == 0 {
                redundant_insert_count += 1;
                InsertPointStatus::RedundantOutsideCycle
            } else {
                InsertPointStatus::Valid
            };

            if status == InsertPointStatus::Valid {
                let entry = valid_slot_delay_by_edge.entry(slot.edge_id).or_insert(0);
                *entry = entry.saturating_add(effective_delay_samples);
            }

            issues.extend(slot_issues.iter().cloned());
            insert_results.push(InsertValidationResult {
                slot_id: slot.id,
                edge_id: slot.edge_id,
                covers_cycle_count,
                effective_delay_samples,
                status,
                issues: slot_issues,
            });
        }

        let mut cycles = Vec::new();
        let mut valid_cycle_count = 0usize;
        let mut invalid_cycle_count = 0usize;

        for (cycle_nodes, cycle_edges) in raw_cycles {
            let mut total_delay_samples = 0u64;
            let mut total_internal_latency_samples = 0u64;
            let mut has_explicit_feedback_edge = false;
            let mut has_valid_insert = false;
            let mut gain_sum_db = 0.0f64;
            let mut cycle_has_error = false;

            for node_id in &cycle_nodes {
                if let Some(node) = node_map.get(node_id).copied() {
                    total_internal_latency_samples = total_internal_latency_samples
                        .saturating_add(node.internal_latency_samples);
                }
            }

            for edge_id in &cycle_edges {
                if let Some(edge) = edge_map.get(edge_id).copied() {
                    if edge.kind == EdgeKind::FeedbackReturn {
                        has_explicit_feedback_edge = true;
                    }
                    if edge.gain_db.is_finite() {
                        gain_sum_db += edge.gain_db;
                    }
                }
                if let Some(delay) = valid_slot_delay_by_edge.get(edge_id).copied()
                    && delay > 0
                {
                    has_valid_insert = true;
                    total_delay_samples = total_delay_samples.saturating_add(delay);
                }
            }

            let canonical_key = format_cycle_key(&cycle_nodes, &cycle_edges);

            if !has_valid_insert || total_delay_samples == 0 {
                cycle_has_error = true;
                issues.push(ValidationIssue {
                    kind: ValidationIssueKind::ZeroDelayFeedbackCycle,
                    node_id: cycle_nodes.first().copied(),
                    edge_id: cycle_edges.first().copied(),
                    slot_id: None,
                    message: format!("反馈环 {} 缺少合法且生效的延迟插入点", canonical_key),
                });
            }

            if self.config.require_explicit_feedback_edge && !has_explicit_feedback_edge {
                cycle_has_error = true;
                issues.push(ValidationIssue {
                    kind: ValidationIssueKind::MissingExplicitFeedbackTag,
                    node_id: cycle_nodes.first().copied(),
                    edge_id: cycle_edges.first().copied(),
                    slot_id: None,
                    message: format!("反馈环 {} 缺少显式反馈回传边标记", canonical_key),
                });
            }

            if gain_sum_db > self.config.max_feedback_gain_db {
                cycle_has_error = true;
                issues.push(ValidationIssue {
                    kind: ValidationIssueKind::FeedbackGainExceeded,
                    node_id: cycle_nodes.first().copied(),
                    edge_id: cycle_edges.first().copied(),
                    slot_id: None,
                    message: format!(
                        "反馈环 {} 环路总增益 {:.2} 分贝超过上限 {:.2} 分贝",
                        canonical_key, gain_sum_db, self.config.max_feedback_gain_db
                    ),
                });
            }

            let total_with_latency =
                total_delay_samples.saturating_add(total_internal_latency_samples);
            if total_with_latency > self.config.max_total_loop_delay_samples {
                cycle_has_error = true;
                issues.push(ValidationIssue {
                    kind: ValidationIssueKind::LoopDelayBudgetExceeded,
                    node_id: cycle_nodes.first().copied(),
                    edge_id: cycle_edges.first().copied(),
                    slot_id: None,
                    message: format!(
                        "反馈环 {} 总延迟 {} 采样超过预算上限 {} 采样",
                        canonical_key, total_with_latency, self.config.max_total_loop_delay_samples
                    ),
                });
            }

            if cycle_has_error {
                invalid_cycle_count += 1;
            } else {
                valid_cycle_count += 1;
            }

            cycles.push(FeedbackCycle {
                nodes: cycle_nodes,
                edges: cycle_edges,
                canonical_key,
                total_delay_samples,
                total_internal_latency_samples,
                has_explicit_feedback_edge,
                has_valid_insert,
                gain_sum_db,
            });
        }

        let summary = ValidationSummary {
            node_count: node_map.len(),
            edge_count: edge_map.len(),
            insert_count: insert_map.len(),
            cycle_count: cycles.len(),
            valid_cycle_count,
            invalid_cycle_count,
            redundant_insert_count,
        };

        GraphValidationReport {
            is_valid: issues.is_empty(),
            cycles,
            insert_results,
            issues,
            summary,
        }
    }

    pub fn validate_single_insert(
        &self,
        nodes: &[GraphNode],
        edges: &[GraphEdge],
        slot: &DelayInsertPoint,
    ) -> Result<InsertValidationResult, ValidatorError> {
        let mut node_map: BTreeMap<NodeId, &GraphNode> = BTreeMap::new();
        for node in nodes {
            node_map.insert(node.id, node);
        }
        let mut edge_map: BTreeMap<EdgeId, &GraphEdge> = BTreeMap::new();
        let mut adjacency: BTreeMap<NodeId, Vec<&GraphEdge>> = BTreeMap::new();
        for edge in edges {
            edge_map.insert(edge.id, edge);
            if !edge.muted
                && node_map.contains_key(&edge.source)
                && node_map.contains_key(&edge.target)
            {
                adjacency.entry(edge.source).or_default().push(edge);
            }
        }
        for list in adjacency.values_mut() {
            list.sort_by_key(|edge| (edge.target, edge.id));
        }

        let Some(target_edge) = edge_map.get(&slot.edge_id).copied() else {
            return Err(ValidatorError::MissingEdge(slot.edge_id));
        };

        let src_node = node_map.get(&target_edge.source).copied();
        let dst_node = node_map.get(&target_edge.target).copied();
        let raw_cycles = detect_canonical_cycles(&node_map, &adjacency);
        let covers_cycle_count = raw_cycles
            .iter()
            .filter(|(_, cycle_edges)| cycle_edges.contains(&slot.edge_id))
            .count();

        let slot_issues = self.evaluate_insert_slot(slot, target_edge, src_node, dst_node);
        let effective_delay_samples = if slot.active && slot_issues.is_empty() {
            slot.delay_samples
        } else {
            0
        };
        let status = if !slot_issues.is_empty() {
            InsertPointStatus::Invalid
        } else if covers_cycle_count == 0 {
            InsertPointStatus::RedundantOutsideCycle
        } else {
            InsertPointStatus::Valid
        };

        Ok(InsertValidationResult {
            slot_id: slot.id,
            edge_id: slot.edge_id,
            covers_cycle_count,
            effective_delay_samples,
            status,
            issues: slot_issues,
        })
    }

    pub fn recommend_insert_edges(
        &self,
        nodes: &[GraphNode],
        edges: &[GraphEdge],
        inserts: &[DelayInsertPoint],
    ) -> Vec<EdgeId> {
        let report = self.validate(nodes, edges, inserts);
        let mut node_map: BTreeMap<NodeId, &GraphNode> = BTreeMap::new();
        for node in nodes {
            node_map.insert(node.id, node);
        }
        let mut edge_map: BTreeMap<EdgeId, &GraphEdge> = BTreeMap::new();
        for edge in edges {
            edge_map.insert(edge.id, edge);
        }

        let mut recommended: BTreeSet<EdgeId> = BTreeSet::new();
        for cycle in &report.cycles {
            if cycle.has_valid_insert {
                continue;
            }
            let mut candidates: Vec<&GraphEdge> = cycle
                .edges
                .iter()
                .filter_map(|edge_id| edge_map.get(edge_id).copied())
                .filter(|edge| {
                    let src_ok = node_map
                        .get(&edge.source)
                        .is_some_and(|node| node.allows_feedback_insert);
                    let dst_ok = node_map
                        .get(&edge.target)
                        .is_some_and(|node| node.allows_feedback_insert);
                    src_ok && dst_ok && !edge.muted
                })
                .collect();

            candidates.sort_by_key(|edge| {
                let rank = match edge.kind {
                    EdgeKind::FeedbackReturn => 0u8,
                    EdgeKind::Signal => 1u8,
                    EdgeKind::Sidechain => 2u8,
                };
                (rank, edge.id)
            });

            if let Some(best) = candidates.first() {
                recommended.insert(best.id);
            }
        }

        recommended.into_iter().collect()
    }

    fn evaluate_insert_slot(
        &self,
        slot: &DelayInsertPoint,
        edge: &GraphEdge,
        src_node: Option<&GraphNode>,
        dst_node: Option<&GraphNode>,
    ) -> Vec<ValidationIssue> {
        let mut slot_issues = Vec::new();

        if slot.policy == InsertSlotPolicy::ForbidFeedbackDelay {
            slot_issues.push(ValidationIssue {
                kind: ValidationIssueKind::SlotPolicyForbidsFeedback,
                node_id: None,
                edge_id: Some(edge.id),
                slot_id: Some(slot.id),
                message: format!("延迟插入点 {} 所在槽位策略禁止反馈延迟插入", slot.id),
            });
        }

        if let Some(src) = src_node
            && !src.allows_feedback_insert
        {
            slot_issues.push(ValidationIssue {
                kind: ValidationIssueKind::TargetNodeForbidsInsert,
                node_id: Some(src.id),
                edge_id: Some(edge.id),
                slot_id: Some(slot.id),
                message: format!("源节点 {} 不允许挂载反馈延迟插入点 {}", src.id, slot.id),
            });
        }

        if let Some(dst) = dst_node
            && !dst.allows_feedback_insert
        {
            slot_issues.push(ValidationIssue {
                kind: ValidationIssueKind::TargetNodeForbidsInsert,
                node_id: Some(dst.id),
                edge_id: Some(edge.id),
                slot_id: Some(slot.id),
                message: format!("目标节点 {} 不允许挂载反馈延迟插入点 {}", dst.id, slot.id),
            });
        }

        if slot.min_delay_samples > slot.max_delay_samples
            || slot.delay_samples < slot.min_delay_samples
            || slot.delay_samples > slot.max_delay_samples
        {
            slot_issues.push(ValidationIssue {
                kind: ValidationIssueKind::DelayOutOfSlotBounds,
                node_id: None,
                edge_id: Some(edge.id),
                slot_id: Some(slot.id),
                message: format!(
                    "延迟插入点 {} 延迟 {} 采样超出允许区间 [{}, {}]",
                    slot.id, slot.delay_samples, slot.min_delay_samples, slot.max_delay_samples
                ),
            });
        }

        if slot.delay_samples < self.config.block_size_samples {
            slot_issues.push(ValidationIssue {
                kind: ValidationIssueKind::DelayBelowBlockSize,
                node_id: None,
                edge_id: Some(edge.id),
                slot_id: Some(slot.id),
                message: format!(
                    "延迟插入点 {} 延迟 {} 采样小于最小块大小 {} 采样",
                    slot.id, slot.delay_samples, self.config.block_size_samples
                ),
            });
        }

        if self.config.require_realtime_safe_insert && !slot.realtime_safe {
            slot_issues.push(ValidationIssue {
                kind: ValidationIssueKind::NonRealtimeInsert,
                node_id: None,
                edge_id: Some(edge.id),
                slot_id: Some(slot.id),
                message: format!("延迟插入点 {} 不满足实时线程安全约束", slot.id),
            });
        }

        let bypassed_endpoint = src_node.is_some_and(|node| node.bypassed)
            || dst_node.is_some_and(|node| node.bypassed);
        if !slot.active || (bypassed_endpoint && !self.config.allow_bypassed_delay_in_cycle) {
            slot_issues.push(ValidationIssue {
                kind: ValidationIssueKind::InactiveOrBypassedDelay,
                node_id: None,
                edge_id: Some(edge.id),
                slot_id: Some(slot.id),
                message: format!("延迟插入点 {} 未激活或关联节点处于旁通状态", slot.id),
            });
        }

        slot_issues
    }
}

fn detect_canonical_cycles(
    node_map: &BTreeMap<NodeId, &GraphNode>,
    adjacency: &BTreeMap<NodeId, Vec<&GraphEdge>>,
) -> Vec<(Vec<NodeId>, Vec<EdgeId>)> {
    let mut seen: BTreeSet<Vec<EdgeId>> = BTreeSet::new();
    let mut result = Vec::new();
    let ordered_nodes: Vec<NodeId> = node_map.keys().copied().collect();

    for start in ordered_nodes {
        let mut node_stack = vec![start];
        let mut edge_stack: Vec<EdgeId> = Vec::new();
        let mut visited: BTreeSet<NodeId> = BTreeSet::new();
        visited.insert(start);
        dfs_cycles(
            start,
            start,
            adjacency,
            &mut node_stack,
            &mut edge_stack,
            &mut visited,
            &mut seen,
            &mut result,
        );
    }

    result
}

#[allow(clippy::too_many_arguments)]
fn dfs_cycles(
    start: NodeId,
    current: NodeId,
    adjacency: &BTreeMap<NodeId, Vec<&GraphEdge>>,
    node_stack: &mut Vec<NodeId>,
    edge_stack: &mut Vec<EdgeId>,
    visited: &mut BTreeSet<NodeId>,
    seen: &mut BTreeSet<Vec<EdgeId>>,
    result: &mut Vec<(Vec<NodeId>, Vec<EdgeId>)>,
) {
    let Some(outgoing) = adjacency.get(&current) else {
        return;
    };

    for edge in outgoing {
        let next = edge.target;
        if next < start {
            continue;
        }
        if next == start {
            let mut cycle_edges = edge_stack.clone();
            cycle_edges.push(edge.id);
            let cycle_nodes = node_stack.clone();
            let (canon_nodes, canon_edges) = canonicalize_cycle(&cycle_nodes, &cycle_edges);
            if seen.insert(canon_edges.clone()) {
                result.push((canon_nodes, canon_edges));
            }
            continue;
        }
        if visited.insert(next) {
            node_stack.push(next);
            edge_stack.push(edge.id);
            dfs_cycles(
                start, next, adjacency, node_stack, edge_stack, visited, seen, result,
            );
            edge_stack.pop();
            node_stack.pop();
            visited.remove(&next);
        }
    }
}

fn canonicalize_cycle(nodes: &[NodeId], edges: &[EdgeId]) -> (Vec<NodeId>, Vec<EdgeId>) {
    if nodes.is_empty() || edges.is_empty() || nodes.len() != edges.len() {
        return (nodes.to_vec(), edges.to_vec());
    }
    let mut min_idx = 0usize;
    for (idx, node_id) in nodes.iter().enumerate().skip(1) {
        if *node_id < nodes[min_idx] {
            min_idx = idx;
        }
    }
    let mut rotated_nodes = Vec::with_capacity(nodes.len());
    let mut rotated_edges = Vec::with_capacity(edges.len());
    for offset in 0..nodes.len() {
        let idx = (min_idx + offset) % nodes.len();
        rotated_nodes.push(nodes[idx]);
        rotated_edges.push(edges[idx]);
    }
    (rotated_nodes, rotated_edges)
}

fn format_cycle_key(nodes: &[NodeId], edges: &[EdgeId]) -> String {
    let mut text = String::new();
    for (idx, node_id) in nodes.iter().enumerate() {
        if idx > 0 {
            text.push_str("->");
        }
        text.push_str(&node_id.get().to_string());
        if let Some(edge_id) = edges.get(idx) {
            text.push('[');
            text.push_str(&edge_id.get().to_string());
            text.push(']');
        }
    }
    text
}

#[cfg(test)]
mod tests;

use core::error::Error;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0100_0000_01b3;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MAX_CHANNELS: u16 = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NodeKind {
    Input,
    Track,
    Bus,
    Send,
    Effect,
    Instrument,
    Mixer,
    Output,
}

impl NodeKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Input => "输入",
            Self::Track => "轨道",
            Self::Bus => "总线",
            Self::Send => "发送",
            Self::Effect => "效果器",
            Self::Instrument => "乐器",
            Self::Mixer => "混音器",
            Self::Output => "输出",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ThreadAffinity {
    AnyWorker,
    MainAudioThread,
    PinnedSerial,
}

impl ThreadAffinity {
    pub fn requires_serial(self) -> bool {
        matches!(self, Self::MainAudioThread | Self::PinnedSerial)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AnyWorker => "任意工作线程",
            Self::MainAudioThread => "主音频线程",
            Self::PinnedSerial => "固定串行线程",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EdgeKind {
    Audio,
    Sidechain,
    Midi,
    Control,
    FeedbackDelay,
}

impl EdgeKind {
    pub fn requires_sample_rate_match(self) -> bool {
        matches!(self, Self::Audio | Self::Sidechain | Self::FeedbackDelay)
    }

    pub fn is_feedback(self) -> bool {
        matches!(self, Self::FeedbackDelay)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Audio => "音频",
            Self::Sidechain => "侧链",
            Self::Midi => "MIDI",
            Self::Control => "控制",
            Self::FeedbackDelay => "反馈延迟",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioNodeSpec {
    pub node_id: u32,
    pub label: String,
    pub kind: NodeKind,
    pub sample_rate_hz: u32,
    pub channel_count: u16,
    pub latency_samples: u32,
    pub estimated_cost_us: u32,
    pub thread_affinity: ThreadAffinity,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioEdgeSpec {
    pub edge_id: u32,
    pub from_node: u32,
    pub to_node: u32,
    pub kind: EdgeKind,
    pub from_port: u16,
    pub to_port: u16,
    pub delay_samples: u32,
    pub channel_width: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphPolicy {
    pub max_nodes: usize,
    pub max_edges: usize,
    pub max_parallel_levels: usize,
    pub max_nodes_per_level: usize,
    pub max_cost_per_level_us: u64,
    pub allow_disconnected_nodes: bool,
    pub allow_feedback_delay_edges: bool,
    pub min_feedback_delay_samples: u32,
    pub require_output_sink: bool,
}

impl Default for GraphPolicy {
    fn default() -> Self {
        Self {
            max_nodes: 2048,
            max_edges: 8192,
            max_parallel_levels: 128,
            max_nodes_per_level: 256,
            max_cost_per_level_us: 20_000,
            allow_disconnected_nodes: true,
            allow_feedback_delay_edges: false,
            min_feedback_delay_samples: 64,
            require_output_sink: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionLevel {
    pub level_index: usize,
    pub node_ids: Vec<u32>,
    pub parallel_node_ids: Vec<u32>,
    pub serial_node_ids: Vec<u32>,
    pub total_cost_us: u64,
    pub max_node_cost_us: u32,
    pub max_latency_samples: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionPlan {
    pub topo_order: Vec<u32>,
    pub node_levels: BTreeMap<u32, usize>,
    pub levels: Vec<ExecutionLevel>,
    pub critical_path_nodes: Vec<u32>,
    pub critical_path_cost_us: u64,
    pub critical_path_latency_samples: u32,
    pub total_cost_us: u64,
    pub parallelism_ratio_bps: u32,
    pub active_edge_count: usize,
    pub ignored_feedback_edge_count: usize,
    pub disabled_node_count: usize,
    pub fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GraphTopoError {
    InvalidPolicy {
        reason: String,
    },
    EmptyGraph,
    TooManyNodes {
        actual: usize,
        max: usize,
    },
    TooManyEdges {
        actual: usize,
        max: usize,
    },
    DuplicateNodeId {
        node_id: u32,
    },
    EmptyNodeLabel {
        node_id: u32,
    },
    InvalidNodeSampleRate {
        node_id: u32,
        sample_rate_hz: u32,
    },
    InvalidNodeChannelCount {
        node_id: u32,
        channel_count: u16,
    },
    DuplicateEdgeId {
        edge_id: u32,
    },
    MissingEndpointNode {
        edge_id: u32,
        node_id: u32,
        is_source: bool,
    },
    SelfLoopDetected {
        edge_id: u32,
        node_id: u32,
    },
    InvalidEdgeChannelWidth {
        edge_id: u32,
        channel_width: u16,
    },
    InvalidFeedbackDelay {
        edge_id: u32,
        delay_samples: u32,
        min_required: u32,
    },
    SampleRateMismatch {
        edge_id: u32,
        from_node: u32,
        from_rate: u32,
        to_node: u32,
        to_rate: u32,
    },
    CycleDetected {
        cycle_nodes: Vec<u32>,
    },
    MissingOutputSink,
    DisconnectedNodes {
        node_ids: Vec<u32>,
    },
    TooManyLevels {
        actual: usize,
        max: usize,
    },
    LevelWidthExceeded {
        level_index: usize,
        actual: usize,
        max: usize,
    },
    LevelCostExceeded {
        level_index: usize,
        actual_us: u64,
        max_us: u64,
    },
    PlanMismatch {
        reason: String,
    },
    ArithmeticOverflow {
        context: String,
    },
}

impl GraphTopoError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidPolicy { reason } => format!("图调度策略无效：{reason}"),
            Self::EmptyGraph => "音频处理图不能为空，至少需要一个节点".to_string(),
            Self::TooManyNodes { actual, max } => {
                format!("图节点数量超出上限：实际 {actual}，上限 {max}")
            }
            Self::TooManyEdges { actual, max } => {
                format!("图连线数量超出上限：实际 {actual}，上限 {max}")
            }
            Self::DuplicateNodeId { node_id } => format!("存在重复的节点编号：{node_id}"),
            Self::EmptyNodeLabel { node_id } => format!("节点 {node_id} 的名称标签不能为空"),
            Self::InvalidNodeSampleRate {
                node_id,
                sample_rate_hz,
            } => format!(
                "节点 {node_id} 的采样率 {sample_rate_hz} Hz 超出有效范围 {MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ}"
            ),
            Self::InvalidNodeChannelCount {
                node_id,
                channel_count,
            } => format!("节点 {node_id} 的声道数 {channel_count} 超出有效范围 1..={MAX_CHANNELS}"),
            Self::DuplicateEdgeId { edge_id } => format!("存在重复的连线编号：{edge_id}"),
            Self::MissingEndpointNode {
                edge_id,
                node_id,
                is_source,
            } => {
                let role = if *is_source { "源" } else { "目标" };
                format!("连线 {edge_id} 引用的{role}节点 {node_id} 不存在")
            }
            Self::SelfLoopDetected { edge_id, node_id } => {
                format!("连线 {edge_id} 在节点 {node_id} 上形成非法自环")
            }
            Self::InvalidEdgeChannelWidth {
                edge_id,
                channel_width,
            } => {
                format!("连线 {edge_id} 的通道宽度 {channel_width} 超出有效范围 1..={MAX_CHANNELS}")
            }
            Self::InvalidFeedbackDelay {
                edge_id,
                delay_samples,
                min_required,
            } => format!(
                "反馈延迟连线 {edge_id} 的延迟采样数 {delay_samples} 小于最小要求 {min_required}"
            ),
            Self::SampleRateMismatch {
                edge_id,
                from_node,
                from_rate,
                to_node,
                to_rate,
            } => format!(
                "连线 {edge_id} 连接的节点采样率不一致：源节点 {from_node} 为 {from_rate} Hz，目标节点 {to_node} 为 {to_rate} Hz"
            ),
            Self::CycleDetected { cycle_nodes } => {
                let path = cycle_nodes
                    .iter()
                    .map(u32::to_string)
                    .collect::<Vec<String>>()
                    .join(" -> ");
                format!("检测到音频处理图存在环路：{path}")
            }
            Self::MissingOutputSink => "音频处理图缺少输出终端节点".to_string(),
            Self::DisconnectedNodes { node_ids } => {
                let ids = node_ids
                    .iter()
                    .map(u32::to_string)
                    .collect::<Vec<String>>()
                    .join(", ");
                format!("存在未连接到任何连线的孤立节点：{ids}")
            }
            Self::TooManyLevels { actual, max } => {
                format!("并行执行层级数超出上限：实际 {actual}，上限 {max}")
            }
            Self::LevelWidthExceeded {
                level_index,
                actual,
                max,
            } => format!("第 {level_index} 执行层级的节点数超出上限：实际 {actual}，上限 {max}"),
            Self::LevelCostExceeded {
                level_index,
                actual_us,
                max_us,
            } => format!(
                "第 {level_index} 执行层级的估算耗时超出预算：实际 {actual_us} 微秒，上限 {max_us} 微秒"
            ),
            Self::PlanMismatch { reason } => format!("执行计划校验不一致：{reason}"),
            Self::ArithmeticOverflow { context } => format!("执行计划数值计算溢出：{context}"),
        }
    }
}

impl fmt::Display for GraphTopoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for GraphTopoError {}

pub fn validate_policy(policy: &GraphPolicy) -> Result<(), GraphTopoError> {
    if policy.max_nodes == 0 {
        return Err(GraphTopoError::InvalidPolicy {
            reason: "最大节点数必须大于 0".to_string(),
        });
    }
    if policy.max_parallel_levels == 0 {
        return Err(GraphTopoError::InvalidPolicy {
            reason: "最大并行层级数必须大于 0".to_string(),
        });
    }
    if policy.max_nodes_per_level == 0 {
        return Err(GraphTopoError::InvalidPolicy {
            reason: "单层最大节点数必须大于 0".to_string(),
        });
    }
    if policy.max_cost_per_level_us == 0 {
        return Err(GraphTopoError::InvalidPolicy {
            reason: "单层最大耗时预算必须大于 0".to_string(),
        });
    }
    if policy.allow_feedback_delay_edges && policy.min_feedback_delay_samples == 0 {
        return Err(GraphTopoError::InvalidPolicy {
            reason: "启用反馈延迟边时最小延迟采样数必须大于 0".to_string(),
        });
    }
    Ok(())
}

fn validate_and_index_graph<'a>(
    nodes: &'a [AudioNodeSpec],
    edges: &'a [AudioEdgeSpec],
    policy: &GraphPolicy,
) -> Result<
    (
        BTreeMap<u32, &'a AudioNodeSpec>,
        BTreeMap<u32, Vec<u32>>,
        BTreeMap<u32, Vec<u32>>,
        usize,
        usize,
    ),
    GraphTopoError,
> {
    validate_policy(policy)?;
    if nodes.is_empty() {
        return Err(GraphTopoError::EmptyGraph);
    }
    if nodes.len() > policy.max_nodes {
        return Err(GraphTopoError::TooManyNodes {
            actual: nodes.len(),
            max: policy.max_nodes,
        });
    }
    if edges.len() > policy.max_edges {
        return Err(GraphTopoError::TooManyEdges {
            actual: edges.len(),
            max: policy.max_edges,
        });
    }

    let mut node_map: BTreeMap<u32, &'a AudioNodeSpec> = BTreeMap::new();
    let mut has_output_sink = false;
    for node in nodes {
        if node_map.contains_key(&node.node_id) {
            return Err(GraphTopoError::DuplicateNodeId {
                node_id: node.node_id,
            });
        }
        if node.label.trim().is_empty() {
            return Err(GraphTopoError::EmptyNodeLabel {
                node_id: node.node_id,
            });
        }
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&node.sample_rate_hz) {
            return Err(GraphTopoError::InvalidNodeSampleRate {
                node_id: node.node_id,
                sample_rate_hz: node.sample_rate_hz,
            });
        }
        if node.channel_count == 0 || node.channel_count > MAX_CHANNELS {
            return Err(GraphTopoError::InvalidNodeChannelCount {
                node_id: node.node_id,
                channel_count: node.channel_count,
            });
        }
        if node.kind == NodeKind::Output {
            has_output_sink = true;
        }
        node_map.insert(node.node_id, node);
    }

    if policy.require_output_sink && !has_output_sink {
        return Err(GraphTopoError::MissingOutputSink);
    }

    let mut seen_edges: BTreeSet<u32> = BTreeSet::new();
    let mut adjacency: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    let mut predecessors: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    let mut degree_touch: BTreeSet<u32> = BTreeSet::new();
    for &node_id in node_map.keys() {
        adjacency.insert(node_id, Vec::new());
        predecessors.insert(node_id, Vec::new());
    }

    let mut active_edge_count: usize = 0;
    let mut ignored_feedback_edge_count: usize = 0;

    for edge in edges {
        if !seen_edges.insert(edge.edge_id) {
            return Err(GraphTopoError::DuplicateEdgeId {
                edge_id: edge.edge_id,
            });
        }
        let Some(from_spec) = node_map.get(&edge.from_node).copied() else {
            return Err(GraphTopoError::MissingEndpointNode {
                edge_id: edge.edge_id,
                node_id: edge.from_node,
                is_source: true,
            });
        };
        let Some(to_spec) = node_map.get(&edge.to_node).copied() else {
            return Err(GraphTopoError::MissingEndpointNode {
                edge_id: edge.edge_id,
                node_id: edge.to_node,
                is_source: false,
            });
        };
        if edge.channel_width == 0 || edge.channel_width > MAX_CHANNELS {
            return Err(GraphTopoError::InvalidEdgeChannelWidth {
                edge_id: edge.edge_id,
                channel_width: edge.channel_width,
            });
        }
        if edge.kind.requires_sample_rate_match()
            && from_spec.sample_rate_hz != to_spec.sample_rate_hz
        {
            return Err(GraphTopoError::SampleRateMismatch {
                edge_id: edge.edge_id,
                from_node: edge.from_node,
                from_rate: from_spec.sample_rate_hz,
                to_node: edge.to_node,
                to_rate: to_spec.sample_rate_hz,
            });
        }

        if edge.kind.is_feedback() && policy.allow_feedback_delay_edges {
            if edge.delay_samples < policy.min_feedback_delay_samples {
                return Err(GraphTopoError::InvalidFeedbackDelay {
                    edge_id: edge.edge_id,
                    delay_samples: edge.delay_samples,
                    min_required: policy.min_feedback_delay_samples,
                });
            }
            degree_touch.insert(edge.from_node);
            degree_touch.insert(edge.to_node);
            ignored_feedback_edge_count = ignored_feedback_edge_count.saturating_add(1);
            continue;
        }

        if edge.from_node == edge.to_node {
            return Err(GraphTopoError::SelfLoopDetected {
                edge_id: edge.edge_id,
                node_id: edge.from_node,
            });
        }

        degree_touch.insert(edge.from_node);
        degree_touch.insert(edge.to_node);
        if let Some(list) = adjacency.get_mut(&edge.from_node) {
            list.push(edge.to_node);
        }
        if let Some(list) = predecessors.get_mut(&edge.to_node) {
            list.push(edge.from_node);
        }
        active_edge_count = active_edge_count.saturating_add(1);
    }

    for list in adjacency.values_mut() {
        list.sort_unstable();
        list.dedup();
    }
    for list in predecessors.values_mut() {
        list.sort_unstable();
        list.dedup();
    }

    if !policy.allow_disconnected_nodes && node_map.len() > 1 {
        let disconnected: Vec<u32> = node_map
            .keys()
            .copied()
            .filter(|id| !degree_touch.contains(id))
            .collect();
        if !disconnected.is_empty() {
            return Err(GraphTopoError::DisconnectedNodes {
                node_ids: disconnected,
            });
        }
    }

    Ok((
        node_map,
        adjacency,
        predecessors,
        active_edge_count,
        ignored_feedback_edge_count,
    ))
}

pub fn validate_graph_structure(
    nodes: &[AudioNodeSpec],
    edges: &[AudioEdgeSpec],
    policy: &GraphPolicy,
) -> Result<(), GraphTopoError> {
    let (_node_map, _adjacency, _predecessors, _active, _ignored) =
        validate_and_index_graph(nodes, edges, policy)?;
    Ok(())
}

pub fn detect_cycle(
    node_ids: &BTreeSet<u32>,
    adjacency: &BTreeMap<u32, Vec<u32>>,
) -> Option<Vec<u32>> {
    let mut color: BTreeMap<u32, u8> = BTreeMap::new();
    let mut stack: Vec<u32> = Vec::new();
    let mut in_stack_pos: BTreeMap<u32, usize> = BTreeMap::new();

    for &start in node_ids {
        if color.get(&start).copied().unwrap_or(0) != 0 {
            continue;
        }
        let mut frames: Vec<(u32, usize)> = Vec::new();
        color.insert(start, 1);
        in_stack_pos.insert(start, stack.len());
        stack.push(start);
        frames.push((start, 0));

        while let Some((current, next_idx)) = frames.pop() {
            let neighbors = adjacency.get(&current).map(Vec::as_slice).unwrap_or(&[]);
            if next_idx < neighbors.len() {
                frames.push((current, next_idx.saturating_add(1)));
                let target = neighbors[next_idx];
                let target_color = color.get(&target).copied().unwrap_or(0);
                if target_color == 1 {
                    if let Some(&pos) = in_stack_pos.get(&target) {
                        let mut cycle = stack[pos..].to_vec();
                        cycle.push(target);
                        return Some(cycle);
                    }
                    return Some(vec![target, target]);
                }
                if target_color == 0 {
                    color.insert(target, 1);
                    in_stack_pos.insert(target, stack.len());
                    stack.push(target);
                    frames.push((target, 0));
                }
            } else {
                color.insert(current, 2);
                in_stack_pos.remove(&current);
                stack.pop();
            }
        }
    }

    None
}

fn fnv1a_update_u64(state: &mut u64, value: u64) {
    for byte in value.to_le_bytes() {
        *state ^= u64::from(byte);
        *state = state.wrapping_mul(FNV1A_PRIME);
    }
}

fn compute_plan_fingerprint(
    topo_order: &[u32],
    levels: &[ExecutionLevel],
    critical_path_nodes: &[u32],
    active_edge_count: usize,
    ignored_feedback_edge_count: usize,
) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    fnv1a_update_u64(&mut hash, topo_order.len() as u64);
    for &id in topo_order {
        fnv1a_update_u64(&mut hash, u64::from(id));
    }
    fnv1a_update_u64(&mut hash, levels.len() as u64);
    for level in levels {
        fnv1a_update_u64(&mut hash, level.level_index as u64);
        fnv1a_update_u64(&mut hash, level.node_ids.len() as u64);
        for &id in &level.node_ids {
            fnv1a_update_u64(&mut hash, u64::from(id));
        }
        fnv1a_update_u64(&mut hash, level.total_cost_us);
    }
    fnv1a_update_u64(&mut hash, critical_path_nodes.len() as u64);
    for &id in critical_path_nodes {
        fnv1a_update_u64(&mut hash, u64::from(id));
    }
    fnv1a_update_u64(&mut hash, active_edge_count as u64);
    fnv1a_update_u64(&mut hash, ignored_feedback_edge_count as u64);
    hash
}

pub fn build_execution_plan(
    nodes: &[AudioNodeSpec],
    edges: &[AudioEdgeSpec],
    policy: &GraphPolicy,
) -> Result<ExecutionPlan, GraphTopoError> {
    let (node_map, adjacency, predecessors, active_edge_count, ignored_feedback_edge_count) =
        validate_and_index_graph(nodes, edges, policy)?;

    let node_id_set: BTreeSet<u32> = node_map.keys().copied().collect();
    if let Some(cycle_nodes) = detect_cycle(&node_id_set, &adjacency) {
        return Err(GraphTopoError::CycleDetected { cycle_nodes });
    }

    let mut indegree: BTreeMap<u32, usize> = BTreeMap::new();
    let mut ready: BTreeSet<u32> = BTreeSet::new();
    for (&node_id, preds) in &predecessors {
        let deg = preds.len();
        indegree.insert(node_id, deg);
        if deg == 0 {
            ready.insert(node_id);
        }
    }

    let mut topo_order: Vec<u32> = Vec::with_capacity(node_map.len());
    while let Some(current) = ready.pop_first() {
        topo_order.push(current);
        if let Some(neighbors) = adjacency.get(&current) {
            for &next in neighbors {
                if let Some(deg) = indegree.get_mut(&next) {
                    *deg = deg.saturating_sub(1);
                    if *deg == 0 {
                        ready.insert(next);
                    }
                }
            }
        }
    }

    if topo_order.len() != node_map.len() {
        let fallback_cycle = detect_cycle(&node_id_set, &adjacency).unwrap_or_else(|| vec![0, 0]);
        return Err(GraphTopoError::CycleDetected {
            cycle_nodes: fallback_cycle,
        });
    }

    let mut node_levels: BTreeMap<u32, usize> = BTreeMap::new();
    let mut max_level_index: usize = 0;
    for &node_id in &topo_order {
        let mut level: usize = 0;
        if let Some(preds) = predecessors.get(&node_id) {
            for &pred in preds {
                if let Some(&pred_level) = node_levels.get(&pred) {
                    let candidate = pred_level.checked_add(1).ok_or_else(|| {
                        GraphTopoError::ArithmeticOverflow {
                            context: "计算节点并行层级溢出".to_string(),
                        }
                    })?;
                    if candidate > level {
                        level = candidate;
                    }
                }
            }
        }
        node_levels.insert(node_id, level);
        if level > max_level_index {
            max_level_index = level;
        }
    }

    let level_count =
        max_level_index
            .checked_add(1)
            .ok_or_else(|| GraphTopoError::ArithmeticOverflow {
                context: "计算总层级数溢出".to_string(),
            })?;
    if level_count > policy.max_parallel_levels {
        return Err(GraphTopoError::TooManyLevels {
            actual: level_count,
            max: policy.max_parallel_levels,
        });
    }

    let mut buckets: Vec<Vec<u32>> = vec![Vec::new(); level_count];
    for (&node_id, &lvl) in &node_levels {
        if let Some(bucket) = buckets.get_mut(lvl) {
            bucket.push(node_id);
        }
    }

    let mut levels: Vec<ExecutionLevel> = Vec::with_capacity(level_count);
    let mut total_cost_us: u64 = 0;
    let mut disabled_node_count: usize = 0;

    for (level_index, mut ids) in buckets.into_iter().enumerate() {
        ids.sort_unstable();
        if ids.len() > policy.max_nodes_per_level {
            return Err(GraphTopoError::LevelWidthExceeded {
                level_index,
                actual: ids.len(),
                max: policy.max_nodes_per_level,
            });
        }
        let mut parallel_node_ids: Vec<u32> = Vec::new();
        let mut serial_node_ids: Vec<u32> = Vec::new();
        let mut level_cost_us: u64 = 0;
        let mut max_node_cost_us: u32 = 0;
        let mut max_latency_samples: u32 = 0;

        for &id in &ids {
            if let Some(spec) = node_map.get(&id).copied() {
                if spec.enabled {
                    let cost = u64::from(spec.estimated_cost_us);
                    level_cost_us = level_cost_us.checked_add(cost).ok_or_else(|| {
                        GraphTopoError::ArithmeticOverflow {
                            context: format!("累加第 {level_index} 层级耗时溢出"),
                        }
                    })?;
                    if spec.estimated_cost_us > max_node_cost_us {
                        max_node_cost_us = spec.estimated_cost_us;
                    }
                    if spec.latency_samples > max_latency_samples {
                        max_latency_samples = spec.latency_samples;
                    }
                } else {
                    disabled_node_count = disabled_node_count.saturating_add(1);
                }

                if spec.thread_affinity.requires_serial() {
                    serial_node_ids.push(id);
                } else {
                    parallel_node_ids.push(id);
                }
            }
        }

        if level_cost_us > policy.max_cost_per_level_us {
            return Err(GraphTopoError::LevelCostExceeded {
                level_index,
                actual_us: level_cost_us,
                max_us: policy.max_cost_per_level_us,
            });
        }

        total_cost_us = total_cost_us.checked_add(level_cost_us).ok_or_else(|| {
            GraphTopoError::ArithmeticOverflow {
                context: "累加整图估算总耗时溢出".to_string(),
            }
        })?;

        levels.push(ExecutionLevel {
            level_index,
            node_ids: ids,
            parallel_node_ids,
            serial_node_ids,
            total_cost_us: level_cost_us,
            max_node_cost_us,
            max_latency_samples,
        });
    }

    let mut dp_cost: BTreeMap<u32, u64> = BTreeMap::new();
    let mut dp_latency: BTreeMap<u32, u32> = BTreeMap::new();
    let mut dp_prev: BTreeMap<u32, Option<u32>> = BTreeMap::new();

    for &node_id in &topo_order {
        let spec = node_map.get(&node_id).copied();
        let self_cost = spec
            .filter(|s| s.enabled)
            .map_or(0_u64, |s| u64::from(s.estimated_cost_us));
        let self_latency = spec
            .filter(|s| s.enabled)
            .map_or(0_u32, |s| s.latency_samples);

        let mut best_cost: u64 = 0;
        let mut best_latency: u32 = 0;
        let mut best_pred: Option<u32> = None;

        if let Some(preds) = predecessors.get(&node_id) {
            for &pred in preds {
                let pred_cost = dp_cost.get(&pred).copied().unwrap_or(0);
                let pred_lat = dp_latency.get(&pred).copied().unwrap_or(0);
                let better = match best_pred {
                    None => true,
                    Some(cur) => {
                        pred_cost > best_cost
                            || (pred_cost == best_cost && pred_lat > best_latency)
                            || (pred_cost == best_cost && pred_lat == best_latency && pred < cur)
                    }
                };
                if better {
                    best_cost = pred_cost;
                    best_latency = pred_lat;
                    best_pred = Some(pred);
                }
            }
        }

        let total_node_cost =
            best_cost
                .checked_add(self_cost)
                .ok_or_else(|| GraphTopoError::ArithmeticOverflow {
                    context: format!("计算节点 {node_id} 关键路径耗时溢出"),
                })?;
        let total_node_latency = best_latency.checked_add(self_latency).ok_or_else(|| {
            GraphTopoError::ArithmeticOverflow {
                context: format!("计算节点 {node_id} 关键路径延迟溢出"),
            }
        })?;
        dp_cost.insert(node_id, total_node_cost);
        dp_latency.insert(node_id, total_node_latency);
        dp_prev.insert(node_id, best_pred);
    }

    let mut critical_end: Option<u32> = None;
    let mut critical_path_cost_us: u64 = 0;
    let mut critical_path_latency_samples: u32 = 0;

    for &node_id in &topo_order {
        let node_cost = dp_cost.get(&node_id).copied().unwrap_or(0);
        let node_lat = dp_latency.get(&node_id).copied().unwrap_or(0);
        let better = match critical_end {
            None => true,
            Some(cur) => {
                node_cost > critical_path_cost_us
                    || (node_cost == critical_path_cost_us
                        && node_lat > critical_path_latency_samples)
                    || (node_cost == critical_path_cost_us
                        && node_lat == critical_path_latency_samples
                        && node_id < cur)
            }
        };
        if better {
            critical_end = Some(node_id);
            critical_path_cost_us = node_cost;
            critical_path_latency_samples = node_lat;
        }
    }

    let mut critical_path_nodes: Vec<u32> = Vec::new();
    let mut cursor = critical_end;
    while let Some(id) = cursor {
        critical_path_nodes.push(id);
        cursor = dp_prev.get(&id).copied().flatten();
    }
    critical_path_nodes.reverse();

    let parallelism_ratio_bps: u32 = if critical_path_cost_us == 0 {
        10_000
    } else {
        let scaled = u128::from(total_cost_us).saturating_mul(10_000);
        let ratio = scaled / u128::from(critical_path_cost_us);
        u32::try_from(ratio.min(u128::from(u32::MAX))).unwrap_or(u32::MAX)
    };

    let fingerprint = compute_plan_fingerprint(
        &topo_order,
        &levels,
        &critical_path_nodes,
        active_edge_count,
        ignored_feedback_edge_count,
    );

    Ok(ExecutionPlan {
        topo_order,
        node_levels,
        levels,
        critical_path_nodes,
        critical_path_cost_us,
        critical_path_latency_samples,
        total_cost_us,
        parallelism_ratio_bps,
        active_edge_count,
        ignored_feedback_edge_count,
        disabled_node_count,
        fingerprint,
    })
}

pub fn verify_execution_plan(
    nodes: &[AudioNodeSpec],
    edges: &[AudioEdgeSpec],
    policy: &GraphPolicy,
    plan: &ExecutionPlan,
) -> Result<(), GraphTopoError> {
    let (node_map, adjacency, _predecessors, active_edges, ignored_feedback) =
        validate_and_index_graph(nodes, edges, policy)?;

    if plan.topo_order.len() != node_map.len() {
        return Err(GraphTopoError::PlanMismatch {
            reason: format!(
                "拓扑序长度不匹配：计划 {}，实际节点 {}",
                plan.topo_order.len(),
                node_map.len()
            ),
        });
    }

    let mut position: BTreeMap<u32, usize> = BTreeMap::new();
    for (idx, &node_id) in plan.topo_order.iter().enumerate() {
        if !node_map.contains_key(&node_id) {
            return Err(GraphTopoError::PlanMismatch {
                reason: format!("拓扑序包含未知节点 {node_id}"),
            });
        }
        if position.insert(node_id, idx).is_some() {
            return Err(GraphTopoError::PlanMismatch {
                reason: format!("拓扑序中节点 {node_id} 重复出现"),
            });
        }
    }

    let mut seen_in_levels: BTreeSet<u32> = BTreeSet::new();
    for (expected_idx, level) in plan.levels.iter().enumerate() {
        if level.level_index != expected_idx {
            return Err(GraphTopoError::PlanMismatch {
                reason: format!(
                    "执行层级索引不连续：期望 {expected_idx}，实际 {}",
                    level.level_index
                ),
            });
        }
        if level.node_ids.len() > policy.max_nodes_per_level {
            return Err(GraphTopoError::LevelWidthExceeded {
                level_index: expected_idx,
                actual: level.node_ids.len(),
                max: policy.max_nodes_per_level,
            });
        }
        if level.total_cost_us > policy.max_cost_per_level_us {
            return Err(GraphTopoError::LevelCostExceeded {
                level_index: expected_idx,
                actual_us: level.total_cost_us,
                max_us: policy.max_cost_per_level_us,
            });
        }
        for &node_id in &level.node_ids {
            if !seen_in_levels.insert(node_id) {
                return Err(GraphTopoError::PlanMismatch {
                    reason: format!("节点 {node_id} 在多个执行层级中重复出现"),
                });
            }
            let mapped = plan.node_levels.get(&node_id).copied();
            if mapped != Some(expected_idx) {
                return Err(GraphTopoError::PlanMismatch {
                    reason: format!("节点 {node_id} 的层级映射与层级列表不一致"),
                });
            }
        }
    }

    if seen_in_levels.len() != node_map.len() {
        return Err(GraphTopoError::PlanMismatch {
            reason: "执行层级未覆盖图中的全部节点".to_string(),
        });
    }

    for (&from_node, neighbors) in &adjacency {
        let from_pos = position.get(&from_node).copied();
        let from_lvl = plan.node_levels.get(&from_node).copied();
        for &to_node in neighbors {
            let to_pos = position.get(&to_node).copied();
            let to_lvl = plan.node_levels.get(&to_node).copied();
            if let (Some(fp), Some(tp)) = (from_pos, to_pos) {
                if fp >= tp {
                    return Err(GraphTopoError::PlanMismatch {
                        reason: format!(
                            "依赖顺序被破坏：节点 {from_node} 必须在节点 {to_node} 之前执行"
                        ),
                    });
                }
            }
            if let (Some(fl), Some(tl)) = (from_lvl, to_lvl) {
                if fl >= tl {
                    return Err(GraphTopoError::PlanMismatch {
                        reason: format!(
                            "并行层级约束被破坏：节点 {from_node}（层 {fl}）必须在节点 {to_node}（层 {tl}）之前"
                        ),
                    });
                }
            }
        }
    }

    if plan.active_edge_count != active_edges {
        return Err(GraphTopoError::PlanMismatch {
            reason: format!(
                "有效连线计数不一致：计划 {}，实际 {active_edges}",
                plan.active_edge_count
            ),
        });
    }
    if plan.ignored_feedback_edge_count != ignored_feedback {
        return Err(GraphTopoError::PlanMismatch {
            reason: format!(
                "反馈延迟连线计数不一致：计划 {}，实际 {ignored_feedback}",
                plan.ignored_feedback_edge_count
            ),
        });
    }

    let expected_fingerprint = compute_plan_fingerprint(
        &plan.topo_order,
        &plan.levels,
        &plan.critical_path_nodes,
        plan.active_edge_count,
        plan.ignored_feedback_edge_count,
    );
    if plan.fingerprint != expected_fingerprint {
        return Err(GraphTopoError::PlanMismatch {
            reason: "执行计划确定性指纹校验失败".to_string(),
        });
    }

    Ok(())
}

pub fn summarize_plan_zh(plan: &ExecutionPlan) -> String {
    format!(
        "拓扑排序完成：共 {} 个节点、{} 个并行执行层级、{} 条有效连线（{} 条反馈延迟边），关键路径耗时 {} 微秒，整图总耗时 {} 微秒，并行加速比 {} bps，指纹 0x{:016x}",
        plan.topo_order.len(),
        plan.levels.len(),
        plan.active_edge_count,
        plan.ignored_feedback_edge_count,
        plan.critical_path_cost_us,
        plan.total_cost_us,
        plan.parallelism_ratio_bps,
        plan.fingerprint
    )
}

#[cfg(test)]
mod tests;

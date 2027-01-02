use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_QUANTUM_FRAMES: u32 = 16;
const MAX_QUANTUM_FRAMES: u32 = 8_192;
const MAX_RT_PRIORITY: u8 = 99;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PipewireNodeRole {
    Driver,
    Follower,
    Filter,
    Bridge,
    Monitor,
}

impl PipewireNodeRole {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Driver => "驱动节点",
            Self::Follower => "从属节点",
            Self::Filter => "滤波节点",
            Self::Bridge => "桥接节点",
            Self::Monitor => "监听节点",
        }
    }

    pub fn requires_exact_clock_match(self) -> bool {
        !matches!(self, Self::Bridge)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PipewireNodeProfile {
    pub node_id: String,
    pub role: PipewireNodeRole,
    pub sample_rate_hz: u32,
    pub quantum_frames: u32,
    pub min_quantum_frames: u32,
    pub max_quantum_frames: u32,
    pub force_quantum_frames: Option<u32>,
    pub process_latency_frames: u32,
    pub device_latency_frames: u32,
    pub rt_priority: u8,
}

impl PipewireNodeProfile {
    pub fn own_latency_frames(&self) -> Result<u32, PipewireValidationError> {
        self.process_latency_frames
            .checked_add(self.device_latency_frames)
            .ok_or_else(|| PipewireValidationError::ArithmeticOverflow {
                context: format!("节点 {} 自有延迟累加溢出", self.node_id),
            })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PipewireLinkEdge {
    pub source_node_id: String,
    pub sink_node_id: String,
    pub channel_count: u16,
    pub transport_latency_frames: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PipewireGraphSpec {
    pub graph_name: String,
    pub clock_rate_hz: u32,
    pub default_quantum_frames: u32,
    pub min_quantum_frames: u32,
    pub max_quantum_frames: u32,
    pub max_total_latency_us: u32,
    pub nodes: Vec<PipewireNodeProfile>,
    pub links: Vec<PipewireLinkEdge>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NodeLatencySummary {
    pub node_id: String,
    pub role: PipewireNodeRole,
    pub own_latency_frames: u32,
    pub own_latency_us: f64,
    pub cumulative_latency_frames: u32,
    pub cumulative_latency_us: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NegotiationPlan {
    pub effective_clock_rate_hz: u32,
    pub effective_quantum_frames: u32,
    pub quantum_period_us: f64,
    pub critical_path_frames: u32,
    pub critical_path_us: f64,
    pub used_forced_quantum: bool,
    pub driver_node_id: String,
    pub topological_order: Vec<String>,
    pub node_summaries: BTreeMap<String, NodeLatencySummary>,
}

impl NegotiationPlan {
    pub fn meets_latency_budget(&self, max_total_latency_us: u32) -> bool {
        self.critical_path_us <= f64::from(max_total_latency_us)
    }

    pub fn node_summary(&self, node_id: &str) -> Option<&NodeLatencySummary> {
        self.node_summaries.get(node_id)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum PipewireValidationError {
    EmptyGraphName,
    EmptyNodes,
    InvalidClockRate {
        rate_hz: u32,
    },
    InvalidGraphQuantumBounds {
        min_frames: u32,
        max_frames: u32,
        default_frames: u32,
    },
    InvalidDriverCount {
        count: usize,
    },
    EmptyNodeId,
    DuplicateNodeId {
        node_id: String,
    },
    NodeClockRateMismatch {
        node_id: String,
        node_rate_hz: u32,
        graph_rate_hz: u32,
    },
    InvalidNodeQuantum {
        node_id: String,
        quantum_frames: u32,
        min_frames: u32,
        max_frames: u32,
    },
    IncompatibleQuantumIntersection {
        node_id: String,
        node_min: u32,
        node_max: u32,
        graph_min: u32,
        graph_max: u32,
    },
    ForcedQuantumConflict {
        first_node_id: String,
        first_quantum: u32,
        second_node_id: String,
        second_quantum: u32,
    },
    ForcedQuantumOutOfRange {
        node_id: String,
        forced_quantum: u32,
        min_frames: u32,
        max_frames: u32,
    },
    InvalidRtPriority {
        node_id: String,
        priority: u8,
    },
    LinkMissingNode {
        source_node_id: String,
        sink_node_id: String,
        missing_node_id: String,
    },
    LinkSelfLoop {
        node_id: String,
    },
    LinkZeroChannels {
        source_node_id: String,
        sink_node_id: String,
    },
    DuplicateLink {
        source_node_id: String,
        sink_node_id: String,
    },
    GraphCycleDetected {
        remaining_nodes: usize,
    },
    LatencyBudgetExceeded {
        critical_path_us: f64,
        max_total_latency_us: u32,
    },
    ArithmeticOverflow {
        context: String,
    },
}

impl fmt::Display for PipewireValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyGraphName => write!(f, "图名称不能为空"),
            Self::EmptyNodes => write!(f, "图节点列表不能为空"),
            Self::InvalidClockRate { rate_hz } => {
                write!(
                    f,
                    "图时钟采样率 {} Hz 超出允许范围 [{}, {}] Hz",
                    rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ
                )
            }
            Self::InvalidGraphQuantumBounds {
                min_frames,
                max_frames,
                default_frames,
            } => write!(
                f,
                "图量子边界无效: min={}, max={}, default={}（须为 2 的幂且在 [{}, {}] 内）",
                min_frames, max_frames, default_frames, MIN_QUANTUM_FRAMES, MAX_QUANTUM_FRAMES
            ),
            Self::InvalidDriverCount { count } => {
                write!(f, "图必须包含且仅包含 1 个驱动节点，当前数量为 {}", count)
            }
            Self::EmptyNodeId => write!(f, "节点标识不能为空"),
            Self::DuplicateNodeId { node_id } => write!(f, "存在重复的节点标识: {}", node_id),
            Self::NodeClockRateMismatch {
                node_id,
                node_rate_hz,
                graph_rate_hz,
            } => write!(
                f,
                "节点 {} 采样率 {} Hz 与图时钟采样率 {} Hz 不一致",
                node_id, node_rate_hz, graph_rate_hz
            ),
            Self::InvalidNodeQuantum {
                node_id,
                quantum_frames,
                min_frames,
                max_frames,
            } => write!(
                f,
                "节点 {} 量子参数无效: quantum={}, min={}, max={}",
                node_id, quantum_frames, min_frames, max_frames
            ),
            Self::IncompatibleQuantumIntersection {
                node_id,
                node_min,
                node_max,
                graph_min,
                graph_max,
            } => write!(
                f,
                "节点 {} 量子区间 [{}, {}] 与当前协商区间 [{}, {}] 无交集",
                node_id, node_min, node_max, graph_min, graph_max
            ),
            Self::ForcedQuantumConflict {
                first_node_id,
                first_quantum,
                second_node_id,
                second_quantum,
            } => write!(
                f,
                "强制量子冲突: 节点 {} 要求 {}，节点 {} 要求 {}",
                first_node_id, first_quantum, second_node_id, second_quantum
            ),
            Self::ForcedQuantumOutOfRange {
                node_id,
                forced_quantum,
                min_frames,
                max_frames,
            } => write!(
                f,
                "节点 {} 强制量子 {} 超出有效协商区间 [{}, {}]",
                node_id, forced_quantum, min_frames, max_frames
            ),
            Self::InvalidRtPriority { node_id, priority } => write!(
                f,
                "节点 {} 实时优先级 {} 无效，必须在 [1, {}] 范围内",
                node_id, priority, MAX_RT_PRIORITY
            ),
            Self::LinkMissingNode {
                source_node_id,
                sink_node_id,
                missing_node_id,
            } => write!(
                f,
                "连线 {} -> {} 引用了不存在的节点 {}",
                source_node_id, sink_node_id, missing_node_id
            ),
            Self::LinkSelfLoop { node_id } => write!(f, "节点 {} 不允许自环连线", node_id),
            Self::LinkZeroChannels {
                source_node_id,
                sink_node_id,
            } => write!(
                f,
                "连线 {} -> {} 通道数必须大于 0",
                source_node_id, sink_node_id
            ),
            Self::DuplicateLink {
                source_node_id,
                sink_node_id,
            } => write!(f, "存在重复连线 {} -> {}", source_node_id, sink_node_id),
            Self::GraphCycleDetected { remaining_nodes } => {
                write!(
                    f,
                    "图拓扑存在环路，剩余 {} 个节点无法完成排序",
                    remaining_nodes
                )
            }
            Self::LatencyBudgetExceeded {
                critical_path_us,
                max_total_latency_us,
            } => write!(
                f,
                "关键路径总延迟 {:.2} 微秒超出预算上限 {} 微秒",
                critical_path_us, max_total_latency_us
            ),
            Self::ArithmeticOverflow { context } => write!(f, "数值计算溢出: {}", context),
        }
    }
}

impl std::error::Error for PipewireValidationError {}

pub fn is_valid_quantum_power_of_two(frames: u32) -> bool {
    (MIN_QUANTUM_FRAMES..=MAX_QUANTUM_FRAMES).contains(&frames) && frames.is_power_of_two()
}

pub fn compute_period_us(frames: u32, sample_rate_hz: u32) -> Result<f64, PipewireValidationError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(PipewireValidationError::InvalidClockRate {
            rate_hz: sample_rate_hz,
        });
    }
    Ok((f64::from(frames) * 1_000_000.0) / f64::from(sample_rate_hz))
}

pub fn negotiate_effective_quantum(
    spec: &PipewireGraphSpec,
) -> Result<(u32, bool), PipewireValidationError> {
    validate_graph_header(spec)?;

    let mut range_min = spec.min_quantum_frames;
    let mut range_max = spec.max_quantum_frames;
    let mut forced: Option<(String, u32)> = None;

    for node in &spec.nodes {
        validate_node_basic(spec, node)?;

        let next_min = range_min.max(node.min_quantum_frames);
        let next_max = range_max.min(node.max_quantum_frames);
        if next_min > next_max {
            return Err(PipewireValidationError::IncompatibleQuantumIntersection {
                node_id: node.node_id.clone(),
                node_min: node.min_quantum_frames,
                node_max: node.max_quantum_frames,
                graph_min: range_min,
                graph_max: range_max,
            });
        }
        range_min = next_min;
        range_max = next_max;

        if let Some(fq) = node.force_quantum_frames {
            if !is_valid_quantum_power_of_two(fq) {
                return Err(PipewireValidationError::ForcedQuantumOutOfRange {
                    node_id: node.node_id.clone(),
                    forced_quantum: fq,
                    min_frames: node.min_quantum_frames,
                    max_frames: node.max_quantum_frames,
                });
            }
            if let Some((ref prev_id, prev_q)) = forced {
                if prev_q != fq {
                    return Err(PipewireValidationError::ForcedQuantumConflict {
                        first_node_id: prev_id.clone(),
                        first_quantum: prev_q,
                        second_node_id: node.node_id.clone(),
                        second_quantum: fq,
                    });
                }
            } else {
                forced = Some((node.node_id.clone(), fq));
            }
        }
    }

    if let Some((owner_id, fq)) = forced {
        if fq < range_min || fq > range_max {
            return Err(PipewireValidationError::ForcedQuantumOutOfRange {
                node_id: owner_id,
                forced_quantum: fq,
                min_frames: range_min,
                max_frames: range_max,
            });
        }
        return Ok((fq, true));
    }

    let clamped = spec.default_quantum_frames.clamp(range_min, range_max);
    let effective = if is_valid_quantum_power_of_two(clamped) {
        clamped
    } else {
        range_min
    };
    Ok((effective, false))
}

pub fn validate_pipewire_graph(
    spec: &PipewireGraphSpec,
) -> Result<NegotiationPlan, PipewireValidationError> {
    validate_graph_header(spec)?;

    let mut node_map: BTreeMap<String, &PipewireNodeProfile> = BTreeMap::new();
    let mut driver_node_id: Option<String> = None;
    let mut driver_count = 0usize;

    for node in &spec.nodes {
        validate_node_basic(spec, node)?;
        if node_map.contains_key(&node.node_id) {
            return Err(PipewireValidationError::DuplicateNodeId {
                node_id: node.node_id.clone(),
            });
        }
        if node.role == PipewireNodeRole::Driver {
            driver_count += 1;
            if driver_node_id.is_none() {
                driver_node_id = Some(node.node_id.clone());
            }
        }
        node_map.insert(node.node_id.clone(), node);
    }

    if driver_count != 1 {
        return Err(PipewireValidationError::InvalidDriverCount {
            count: driver_count,
        });
    }

    let driver_id = match driver_node_id {
        Some(id) => id,
        None => return Err(PipewireValidationError::InvalidDriverCount { count: 0 }),
    };

    let (effective_quantum_frames, used_forced_quantum) = negotiate_effective_quantum(spec)?;
    let quantum_period_us = compute_period_us(effective_quantum_frames, spec.clock_rate_hz)?;

    let mut adjacency: BTreeMap<String, Vec<(String, u32)>> = BTreeMap::new();
    let mut in_degree: BTreeMap<String, usize> = BTreeMap::new();
    let mut seen_edges: BTreeSet<(String, String)> = BTreeSet::new();

    for id in node_map.keys() {
        adjacency.insert(id.clone(), Vec::new());
        in_degree.insert(id.clone(), 0);
    }

    for link in &spec.links {
        if link.source_node_id == link.sink_node_id {
            return Err(PipewireValidationError::LinkSelfLoop {
                node_id: link.source_node_id.clone(),
            });
        }
        if !node_map.contains_key(&link.source_node_id) {
            return Err(PipewireValidationError::LinkMissingNode {
                source_node_id: link.source_node_id.clone(),
                sink_node_id: link.sink_node_id.clone(),
                missing_node_id: link.source_node_id.clone(),
            });
        }
        if !node_map.contains_key(&link.sink_node_id) {
            return Err(PipewireValidationError::LinkMissingNode {
                source_node_id: link.source_node_id.clone(),
                sink_node_id: link.sink_node_id.clone(),
                missing_node_id: link.sink_node_id.clone(),
            });
        }
        if link.channel_count == 0 {
            return Err(PipewireValidationError::LinkZeroChannels {
                source_node_id: link.source_node_id.clone(),
                sink_node_id: link.sink_node_id.clone(),
            });
        }
        let edge_key = (link.source_node_id.clone(), link.sink_node_id.clone());
        if !seen_edges.insert(edge_key) {
            return Err(PipewireValidationError::DuplicateLink {
                source_node_id: link.source_node_id.clone(),
                sink_node_id: link.sink_node_id.clone(),
            });
        }
        if let Some(targets) = adjacency.get_mut(&link.source_node_id) {
            targets.push((link.sink_node_id.clone(), link.transport_latency_frames));
        }
        if let Some(deg) = in_degree.get_mut(&link.sink_node_id) {
            *deg += 1;
        }
    }

    let mut queue: VecDeque<String> = VecDeque::new();
    for (id, deg) in &in_degree {
        if *deg == 0 {
            queue.push_back(id.clone());
        }
    }

    let mut topological_order: Vec<String> = Vec::with_capacity(node_map.len());
    let mut cumulative_frames: BTreeMap<String, u32> = BTreeMap::new();

    for (id, node) in &node_map {
        cumulative_frames.insert(id.clone(), node.own_latency_frames()?);
    }

    while let Some(current_id) = queue.pop_front() {
        let current_cum = cumulative_frames.get(&current_id).copied().unwrap_or(0);
        topological_order.push(current_id.clone());

        if let Some(targets) = adjacency.get(&current_id) {
            for (next_id, transport_frames) in targets {
                let next_own = match node_map.get(next_id) {
                    Some(node) => node.own_latency_frames()?,
                    None => 0,
                };
                let candidate = current_cum
                    .checked_add(*transport_frames)
                    .and_then(|v| v.checked_add(next_own))
                    .ok_or_else(|| PipewireValidationError::ArithmeticOverflow {
                        context: format!("连线 {} -> {} 累计延迟溢出", current_id, next_id),
                    })?;

                if let Some(existing) = cumulative_frames.get_mut(next_id) {
                    if candidate > *existing {
                        *existing = candidate;
                    }
                }
                if let Some(deg) = in_degree.get_mut(next_id) {
                    *deg = deg.saturating_sub(1);
                    if *deg == 0 {
                        queue.push_back(next_id.clone());
                    }
                }
            }
        }
    }

    if topological_order.len() != node_map.len() {
        return Err(PipewireValidationError::GraphCycleDetected {
            remaining_nodes: node_map.len().saturating_sub(topological_order.len()),
        });
    }

    let mut node_summaries: BTreeMap<String, NodeLatencySummary> = BTreeMap::new();
    let mut critical_path_frames = 0u32;

    for (id, node) in &node_map {
        let own_frames = node.own_latency_frames()?;
        let own_us = compute_period_us(own_frames, spec.clock_rate_hz)?;
        let cum_frames = cumulative_frames.get(id).copied().unwrap_or(own_frames);
        let cum_us = compute_period_us(cum_frames, spec.clock_rate_hz)?;
        if cum_frames > critical_path_frames {
            critical_path_frames = cum_frames;
        }
        node_summaries.insert(
            id.clone(),
            NodeLatencySummary {
                node_id: id.clone(),
                role: node.role,
                own_latency_frames: own_frames,
                own_latency_us: own_us,
                cumulative_latency_frames: cum_frames,
                cumulative_latency_us: cum_us,
            },
        );
    }

    let total_frames = critical_path_frames
        .checked_add(effective_quantum_frames)
        .ok_or_else(|| PipewireValidationError::ArithmeticOverflow {
            context: String::from("关键路径与周期量子累加溢出"),
        })?;
    let critical_path_us = compute_period_us(total_frames, spec.clock_rate_hz)?;

    if critical_path_us > f64::from(spec.max_total_latency_us) {
        return Err(PipewireValidationError::LatencyBudgetExceeded {
            critical_path_us,
            max_total_latency_us: spec.max_total_latency_us,
        });
    }

    Ok(NegotiationPlan {
        effective_clock_rate_hz: spec.clock_rate_hz,
        effective_quantum_frames,
        quantum_period_us,
        critical_path_frames: total_frames,
        critical_path_us,
        used_forced_quantum,
        driver_node_id: driver_id,
        topological_order,
        node_summaries,
    })
}

fn validate_graph_header(spec: &PipewireGraphSpec) -> Result<(), PipewireValidationError> {
    if spec.graph_name.trim().is_empty() {
        return Err(PipewireValidationError::EmptyGraphName);
    }
    if spec.nodes.is_empty() {
        return Err(PipewireValidationError::EmptyNodes);
    }
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&spec.clock_rate_hz) {
        return Err(PipewireValidationError::InvalidClockRate {
            rate_hz: spec.clock_rate_hz,
        });
    }
    if !is_valid_quantum_power_of_two(spec.min_quantum_frames)
        || !is_valid_quantum_power_of_two(spec.max_quantum_frames)
        || !is_valid_quantum_power_of_two(spec.default_quantum_frames)
        || spec.min_quantum_frames > spec.max_quantum_frames
        || spec.default_quantum_frames < spec.min_quantum_frames
        || spec.default_quantum_frames > spec.max_quantum_frames
    {
        return Err(PipewireValidationError::InvalidGraphQuantumBounds {
            min_frames: spec.min_quantum_frames,
            max_frames: spec.max_quantum_frames,
            default_frames: spec.default_quantum_frames,
        });
    }
    Ok(())
}

fn validate_node_basic(
    spec: &PipewireGraphSpec,
    node: &PipewireNodeProfile,
) -> Result<(), PipewireValidationError> {
    if node.node_id.trim().is_empty() {
        return Err(PipewireValidationError::EmptyNodeId);
    }
    if node.role.requires_exact_clock_match() && node.sample_rate_hz != spec.clock_rate_hz {
        return Err(PipewireValidationError::NodeClockRateMismatch {
            node_id: node.node_id.clone(),
            node_rate_hz: node.sample_rate_hz,
            graph_rate_hz: spec.clock_rate_hz,
        });
    }
    if !is_valid_quantum_power_of_two(node.min_quantum_frames)
        || !is_valid_quantum_power_of_two(node.max_quantum_frames)
        || !is_valid_quantum_power_of_two(node.quantum_frames)
        || node.min_quantum_frames > node.max_quantum_frames
        || node.quantum_frames < node.min_quantum_frames
        || node.quantum_frames > node.max_quantum_frames
    {
        return Err(PipewireValidationError::InvalidNodeQuantum {
            node_id: node.node_id.clone(),
            quantum_frames: node.quantum_frames,
            min_frames: node.min_quantum_frames,
            max_frames: node.max_quantum_frames,
        });
    }
    if node.rt_priority == 0 || node.rt_priority > MAX_RT_PRIORITY {
        return Err(PipewireValidationError::InvalidRtPriority {
            node_id: node.node_id.clone(),
            priority: node.rt_priority,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests;

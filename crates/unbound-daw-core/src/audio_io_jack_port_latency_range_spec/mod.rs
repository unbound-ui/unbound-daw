use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 768_000;
const MIN_PERIOD_FRAMES: u32 = 16;
const MAX_PERIOD_FRAMES: u32 = 65_536;
const MIN_PERIODS_PER_CYCLE: u32 = 1;
const MAX_PERIODS_PER_CYCLE: u32 = 16;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x00000100000001b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum JackLatencyMode {
    Capture,
    Playback,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum JackPortDirection {
    Input,
    Output,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum JackPortRole {
    PhysicalTerminal,
    ClientPort,
    MonitorBus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JackLatencySpecError {
    InvalidRange { min_frames: u32, max_frames: u32 },
    EmptyIdentifier { field: String },
    DuplicateNodeId { node_id: String },
    DuplicatePortId { port_id: String },
    InvalidSampleRate { sample_rate_hz: u32 },
    InvalidPeriodFrames { period_frames: u32 },
    InvalidPeriodsPerCycle { periods_per_cycle: u32 },
    UnknownPort { port_id: String },
    InvalidConnectionDirection { from_port: String, to_port: String },
    SelfLoopConnection { node_id: String, port_id: String },
    DuplicateConnection { from_port: String, to_port: String },
    UnknownInternalRoutePort { node_id: String, port_id: String },
    CycleDetected { involved_nodes: Vec<String> },
    LatencyOverflow { context: String },
    SnapshotNotFound { graph_id: String },
}

impl fmt::Display for JackLatencySpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRange {
                min_frames,
                max_frames,
            } => write!(
                f,
                "延迟范围无效：最小帧数 {} 大于最大帧数 {}",
                min_frames, max_frames
            ),
            Self::EmptyIdentifier { field } => {
                write!(f, "标识符字段不能为空：{}", field)
            }
            Self::DuplicateNodeId { node_id } => {
                write!(f, "检测到重复的节点标识：{}", node_id)
            }
            Self::DuplicatePortId { port_id } => {
                write!(f, "检测到重复的端口标识：{}", port_id)
            }
            Self::InvalidSampleRate { sample_rate_hz } => write!(
                f,
                "采样率超出允许范围（{} 到 {} 赫兹）：{}",
                MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ, sample_rate_hz
            ),
            Self::InvalidPeriodFrames { period_frames } => write!(
                f,
                "周期帧数超出允许范围（{} 到 {} 帧）：{}",
                MIN_PERIOD_FRAMES, MAX_PERIOD_FRAMES, period_frames
            ),
            Self::InvalidPeriodsPerCycle { periods_per_cycle } => write!(
                f,
                "每周期缓冲段数超出允许范围（{} 到 {}）：{}",
                MIN_PERIODS_PER_CYCLE, MAX_PERIODS_PER_CYCLE, periods_per_cycle
            ),
            Self::UnknownPort { port_id } => {
                write!(f, "引用了未注册的音频端口：{}", port_id)
            }
            Self::InvalidConnectionDirection { from_port, to_port } => write!(
                f,
                "端口连接方向非法：必须由输出端口指向输入端口（{} 指向 {}）",
                from_port, to_port
            ),
            Self::SelfLoopConnection { node_id, port_id } => {
                write!(f, "节点 {} 存在自环连接，涉及端口 {}", node_id, port_id)
            }
            Self::DuplicateConnection { from_port, to_port } => {
                write!(f, "检测到重复的端口连接：{} 指向 {}", from_port, to_port)
            }
            Self::UnknownInternalRoutePort { node_id, port_id } => write!(
                f,
                "节点 {} 的内部路由引用了无效端口或方向不匹配：{}",
                node_id, port_id
            ),
            Self::CycleDetected { involved_nodes } => write!(
                f,
                "音频图存在有向环路，无法完成延迟传播，涉及节点：{}",
                involved_nodes.join("、")
            ),
            Self::LatencyOverflow { context } => {
                write!(f, "延迟累加发生无符号整型溢出：{}", context)
            }
            Self::SnapshotNotFound { graph_id } => {
                write!(f, "未在注册表中找到指定音频图快照：{}", graph_id)
            }
        }
    }
}

impl std::error::Error for JackLatencySpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct JackLatencyRange {
    pub min_frames: u32,
    pub max_frames: u32,
}

impl JackLatencyRange {
    pub fn new(min_frames: u32, max_frames: u32) -> Result<Self, JackLatencySpecError> {
        if min_frames > max_frames {
            return Err(JackLatencySpecError::InvalidRange {
                min_frames,
                max_frames,
            });
        }
        Ok(Self {
            min_frames,
            max_frames,
        })
    }

    pub fn zero() -> Self {
        Self {
            min_frames: 0,
            max_frames: 0,
        }
    }

    pub fn fixed(frames: u32) -> Self {
        Self {
            min_frames: frames,
            max_frames: frames,
        }
    }

    pub fn validate(&self) -> Result<(), JackLatencySpecError> {
        if self.min_frames > self.max_frames {
            return Err(JackLatencySpecError::InvalidRange {
                min_frames: self.min_frames,
                max_frames: self.max_frames,
            });
        }
        Ok(())
    }

    pub fn spread_frames(&self) -> u32 {
        self.max_frames.saturating_sub(self.min_frames)
    }

    pub fn is_variable(&self) -> bool {
        self.min_frames < self.max_frames
    }

    pub fn union(&self, other: &Self) -> Self {
        Self {
            min_frames: self.min_frames.min(other.min_frames),
            max_frames: self.max_frames.max(other.max_frames),
        }
    }

    pub fn checked_add(&self, delta: &Self, context: &str) -> Result<Self, JackLatencySpecError> {
        let min_frames = self
            .min_frames
            .checked_add(delta.min_frames)
            .ok_or_else(|| JackLatencySpecError::LatencyOverflow {
                context: context.to_string(),
            })?;
        let max_frames = self
            .max_frames
            .checked_add(delta.max_frames)
            .ok_or_else(|| JackLatencySpecError::LatencyOverflow {
                context: context.to_string(),
            })?;
        Ok(Self {
            min_frames,
            max_frames,
        })
    }

    pub fn min_micros(&self, sample_rate_hz: u32) -> Result<u64, JackLatencySpecError> {
        frames_to_micros(self.min_frames, sample_rate_hz)
    }

    pub fn max_micros(&self, sample_rate_hz: u32) -> Result<u64, JackLatencySpecError> {
        frames_to_micros(self.max_frames, sample_rate_hz)
    }
}

pub fn frames_to_micros(frames: u32, sample_rate_hz: u32) -> Result<u64, JackLatencySpecError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(JackLatencySpecError::InvalidSampleRate { sample_rate_hz });
    }
    let numerator = (frames as u128) * 1_000_000u128 + (sample_rate_hz as u128) / 2u128;
    let micros = numerator / (sample_rate_hz as u128);
    u64::try_from(micros).map_err(|_| JackLatencySpecError::LatencyOverflow {
        context: String::from("帧数换算微秒溢出"),
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JackPortSpec {
    pub port_id: String,
    pub direction: JackPortDirection,
    pub role: JackPortRole,
    pub terminal_capture_range: Option<JackLatencyRange>,
    pub terminal_playback_range: Option<JackLatencyRange>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JackInternalRoute {
    pub input_port_id: String,
    pub output_port_id: String,
    pub extra_latency: JackLatencyRange,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JackNodeSpec {
    pub node_id: String,
    pub processing_latency: JackLatencyRange,
    pub lookahead_frames: u32,
    pub ports: Vec<JackPortSpec>,
    pub internal_routes: Vec<JackInternalRoute>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct JackConnection {
    pub from_port: String,
    pub to_port: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct JackLatencyBudget {
    pub max_roundtrip_frames: Option<u32>,
    pub max_spread_frames: Option<u32>,
    pub max_compensation_frames: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JackGraphSpec {
    pub graph_id: String,
    pub sample_rate_hz: u32,
    pub period_frames: u32,
    pub periods_per_cycle: u32,
    pub nodes: Vec<JackNodeSpec>,
    pub connections: Vec<JackConnection>,
    pub budget: JackLatencyBudget,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JackPortLatencySnapshot {
    pub port_id: String,
    pub node_id: String,
    pub direction: JackPortDirection,
    pub role: JackPortRole,
    pub capture_range: JackLatencyRange,
    pub playback_range: JackLatencyRange,
    pub roundtrip_range: JackLatencyRange,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JackBranchCompensation {
    pub merge_port_id: String,
    pub source_port_id: String,
    pub source_capture_range: JackLatencyRange,
    pub target_aligned_max_frames: u32,
    pub compensation_frames: u32,
    pub residual_spread_frames: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JackLatencyCallbackStep {
    pub mode: JackLatencyMode,
    pub order_index: usize,
    pub node_id: String,
    pub updated_ports: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JackLatencyCallbackPlan {
    pub capture_pass_nodes: Vec<String>,
    pub playback_pass_nodes: Vec<String>,
    pub steps: Vec<JackLatencyCallbackStep>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JackLatencyDiagnostic {
    pub severity: DiagnosticSeverity,
    pub code: String,
    pub subject_id: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JackLatencyAuditReport {
    pub graph_id: String,
    pub sample_rate_hz: u32,
    pub period_frames: u32,
    pub periods_per_cycle: u32,
    pub hardware_io_cycle_frames: u32,
    pub topological_nodes: Vec<String>,
    pub port_latencies: BTreeMap<String, JackPortLatencySnapshot>,
    pub branch_compensations: Vec<JackBranchCompensation>,
    pub callback_plan: JackLatencyCallbackPlan,
    pub max_roundtrip_frames: u32,
    pub max_roundtrip_micros: u64,
    pub max_spread_frames: u32,
    pub max_compensation_frames: u32,
    pub diagnostics: Vec<JackLatencyDiagnostic>,
    pub compliant: bool,
    pub spec_fingerprint_fnv1a64: u64,
}

#[derive(Debug, Clone)]
struct PortMeta {
    node_id: String,
    direction: JackPortDirection,
    role: JackPortRole,
}

fn validate_non_empty(value: &str, field: &str) -> Result<(), JackLatencySpecError> {
    if value.trim().is_empty() {
        return Err(JackLatencySpecError::EmptyIdentifier {
            field: field.to_string(),
        });
    }
    Ok(())
}

fn merge_optional_range(
    current: Option<JackLatencyRange>,
    incoming: JackLatencyRange,
) -> JackLatencyRange {
    match current {
        Some(existing) => existing.union(&incoming),
        None => incoming,
    }
}

fn resolved_internal_routes(node: &JackNodeSpec) -> Vec<JackInternalRoute> {
    if !node.internal_routes.is_empty() {
        return node.internal_routes.clone();
    }
    let mut inputs = Vec::new();
    let mut outputs = Vec::new();
    for port in &node.ports {
        match port.direction {
            JackPortDirection::Input => inputs.push(port.port_id.clone()),
            JackPortDirection::Output => outputs.push(port.port_id.clone()),
        }
    }
    let mut routes = Vec::new();
    for input_port_id in &inputs {
        for output_port_id in &outputs {
            routes.push(JackInternalRoute {
                input_port_id: input_port_id.clone(),
                output_port_id: output_port_id.clone(),
                extra_latency: JackLatencyRange::zero(),
            });
        }
    }
    routes
}

fn fnv1a_update_bytes(hash: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(FNV1A_PRIME);
    }
}

fn fnv1a_update_u32(hash: &mut u64, value: u32) {
    fnv1a_update_bytes(hash, &value.to_le_bytes());
}

fn compute_report_fingerprint(
    spec: &JackGraphSpec,
    topological_nodes: &[String],
    port_latencies: &BTreeMap<String, JackPortLatencySnapshot>,
    branch_compensations: &[JackBranchCompensation],
) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    fnv1a_update_bytes(&mut hash, spec.graph_id.as_bytes());
    fnv1a_update_u32(&mut hash, spec.sample_rate_hz);
    fnv1a_update_u32(&mut hash, spec.period_frames);
    fnv1a_update_u32(&mut hash, spec.periods_per_cycle);
    for node_id in topological_nodes {
        fnv1a_update_bytes(&mut hash, node_id.as_bytes());
        fnv1a_update_bytes(&mut hash, &[0x1f]);
    }
    for (port_id, snap) in port_latencies {
        fnv1a_update_bytes(&mut hash, port_id.as_bytes());
        fnv1a_update_u32(&mut hash, snap.capture_range.min_frames);
        fnv1a_update_u32(&mut hash, snap.capture_range.max_frames);
        fnv1a_update_u32(&mut hash, snap.playback_range.min_frames);
        fnv1a_update_u32(&mut hash, snap.playback_range.max_frames);
    }
    for comp in branch_compensations {
        fnv1a_update_bytes(&mut hash, comp.merge_port_id.as_bytes());
        fnv1a_update_bytes(&mut hash, comp.source_port_id.as_bytes());
        fnv1a_update_u32(&mut hash, comp.compensation_frames);
    }
    hash
}

pub fn evaluate_jack_latency_graph(
    spec: &JackGraphSpec,
) -> Result<JackLatencyAuditReport, JackLatencySpecError> {
    validate_non_empty(&spec.graph_id, "音频图标识")?;
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&spec.sample_rate_hz) {
        return Err(JackLatencySpecError::InvalidSampleRate {
            sample_rate_hz: spec.sample_rate_hz,
        });
    }
    if !(MIN_PERIOD_FRAMES..=MAX_PERIOD_FRAMES).contains(&spec.period_frames) {
        return Err(JackLatencySpecError::InvalidPeriodFrames {
            period_frames: spec.period_frames,
        });
    }
    if !(MIN_PERIODS_PER_CYCLE..=MAX_PERIODS_PER_CYCLE).contains(&spec.periods_per_cycle) {
        return Err(JackLatencySpecError::InvalidPeriodsPerCycle {
            periods_per_cycle: spec.periods_per_cycle,
        });
    }

    let hardware_io_cycle_frames = spec
        .period_frames
        .checked_mul(spec.periods_per_cycle)
        .ok_or_else(|| JackLatencySpecError::LatencyOverflow {
            context: String::from("硬件周期总帧数计算溢出"),
        })?;

    let mut node_map: BTreeMap<String, &JackNodeSpec> = BTreeMap::new();
    let mut port_map: BTreeMap<String, PortMeta> = BTreeMap::new();

    for node in &spec.nodes {
        validate_non_empty(&node.node_id, "节点标识")?;
        node.processing_latency.validate()?;
        if node_map.contains_key(&node.node_id) {
            return Err(JackLatencySpecError::DuplicateNodeId {
                node_id: node.node_id.clone(),
            });
        }
        node_map.insert(node.node_id.clone(), node);

        let mut local_inputs: BTreeSet<String> = BTreeSet::new();
        let mut local_outputs: BTreeSet<String> = BTreeSet::new();
        for port in &node.ports {
            validate_non_empty(&port.port_id, "端口标识")?;
            if let Some(range) = port.terminal_capture_range {
                range.validate()?;
            }
            if let Some(range) = port.terminal_playback_range {
                range.validate()?;
            }
            if port_map.contains_key(&port.port_id) {
                return Err(JackLatencySpecError::DuplicatePortId {
                    port_id: port.port_id.clone(),
                });
            }
            match port.direction {
                JackPortDirection::Input => {
                    local_inputs.insert(port.port_id.clone());
                }
                JackPortDirection::Output => {
                    local_outputs.insert(port.port_id.clone());
                }
            }
            port_map.insert(
                port.port_id.clone(),
                PortMeta {
                    node_id: node.node_id.clone(),
                    direction: port.direction,
                    role: port.role,
                },
            );
        }

        for route in &node.internal_routes {
            route.extra_latency.validate()?;
            if !local_inputs.contains(&route.input_port_id) {
                return Err(JackLatencySpecError::UnknownInternalRoutePort {
                    node_id: node.node_id.clone(),
                    port_id: route.input_port_id.clone(),
                });
            }
            if !local_outputs.contains(&route.output_port_id) {
                return Err(JackLatencySpecError::UnknownInternalRoutePort {
                    node_id: node.node_id.clone(),
                    port_id: route.output_port_id.clone(),
                });
            }
        }
    }

    let mut seen_connections: BTreeSet<(String, String)> = BTreeSet::new();
    let mut incoming_by_port: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut outgoing_by_port: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut node_adj: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut in_degree: BTreeMap<String, usize> = BTreeMap::new();

    for node_id in node_map.keys() {
        node_adj.insert(node_id.clone(), BTreeSet::new());
        in_degree.insert(node_id.clone(), 0);
    }

    for conn in &spec.connections {
        let from_meta =
            port_map
                .get(&conn.from_port)
                .ok_or_else(|| JackLatencySpecError::UnknownPort {
                    port_id: conn.from_port.clone(),
                })?;
        let to_meta =
            port_map
                .get(&conn.to_port)
                .ok_or_else(|| JackLatencySpecError::UnknownPort {
                    port_id: conn.to_port.clone(),
                })?;
        if from_meta.direction != JackPortDirection::Output
            || to_meta.direction != JackPortDirection::Input
        {
            return Err(JackLatencySpecError::InvalidConnectionDirection {
                from_port: conn.from_port.clone(),
                to_port: conn.to_port.clone(),
            });
        }
        if from_meta.node_id == to_meta.node_id {
            return Err(JackLatencySpecError::SelfLoopConnection {
                node_id: from_meta.node_id.clone(),
                port_id: conn.from_port.clone(),
            });
        }
        let pair = (conn.from_port.clone(), conn.to_port.clone());
        if !seen_connections.insert(pair) {
            return Err(JackLatencySpecError::DuplicateConnection {
                from_port: conn.from_port.clone(),
                to_port: conn.to_port.clone(),
            });
        }
        incoming_by_port
            .entry(conn.to_port.clone())
            .or_default()
            .push(conn.from_port.clone());
        outgoing_by_port
            .entry(conn.from_port.clone())
            .or_default()
            .push(conn.to_port.clone());

        if let Some(targets) = node_adj.get_mut(&from_meta.node_id) {
            if targets.insert(to_meta.node_id.clone()) {
                if let Some(deg) = in_degree.get_mut(&to_meta.node_id) {
                    *deg += 1;
                }
            }
        }
    }

    for list in incoming_by_port.values_mut() {
        list.sort();
    }
    for list in outgoing_by_port.values_mut() {
        list.sort();
    }

    let mut ready_queue: BTreeSet<String> = in_degree
        .iter()
        .filter(|&(_, &deg)| deg == 0)
        .map(|(node_id, _)| node_id.clone())
        .collect();
    let mut topological_nodes: Vec<String> = Vec::with_capacity(node_map.len());

    while let Some(current_node) = ready_queue.pop_first() {
        topological_nodes.push(current_node.clone());
        if let Some(neighbors) = node_adj.get(&current_node) {
            for next_node in neighbors {
                if let Some(deg) = in_degree.get_mut(next_node) {
                    if *deg > 0 {
                        *deg -= 1;
                        if *deg == 0 {
                            ready_queue.insert(next_node.clone());
                        }
                    }
                }
            }
        }
    }

    if topological_nodes.len() != node_map.len() {
        let resolved: BTreeSet<String> = topological_nodes.iter().cloned().collect();
        let involved_nodes: Vec<String> = node_map
            .keys()
            .filter(|id| !resolved.contains(*id))
            .cloned()
            .collect();
        return Err(JackLatencySpecError::CycleDetected { involved_nodes });
    }

    let mut capture_ranges: BTreeMap<String, JackLatencyRange> = BTreeMap::new();
    let mut playback_ranges: BTreeMap<String, JackLatencyRange> = BTreeMap::new();

    for node_id in &topological_nodes {
        let node = match node_map.get(node_id) {
            Some(found) => *found,
            None => continue,
        };
        let node_base = node.processing_latency.checked_add(
            &JackLatencyRange::fixed(node.lookahead_frames),
            "节点处理与前瞻延迟相加",
        )?;

        for port in &node.ports {
            if port.direction == JackPortDirection::Input {
                let mut merged: Option<JackLatencyRange> = None;
                if let Some(upstream_ports) = incoming_by_port.get(&port.port_id) {
                    for upstream_port in upstream_ports {
                        if let Some(&upstream_range) = capture_ranges.get(upstream_port) {
                            merged = Some(merge_optional_range(merged, upstream_range));
                        }
                    }
                }
                if let Some(terminal_range) = port.terminal_capture_range {
                    merged = Some(merge_optional_range(merged, terminal_range));
                }
                capture_ranges.insert(
                    port.port_id.clone(),
                    merged.unwrap_or_else(JackLatencyRange::zero),
                );
            }
        }

        let routes = resolved_internal_routes(node);
        for port in &node.ports {
            if port.direction == JackPortDirection::Output {
                let mut merged: Option<JackLatencyRange> = None;
                for route in &routes {
                    if route.output_port_id == port.port_id {
                        let input_range = capture_ranges
                            .get(&route.input_port_id)
                            .copied()
                            .unwrap_or_else(JackLatencyRange::zero);
                        let with_node =
                            input_range.checked_add(&node_base, "前向采集延迟累加节点耗时")?;
                        let total = with_node.checked_add(
                            &route.extra_latency,
                            "前向采集延迟累加内部路由附加耗时",
                        )?;
                        merged = Some(merge_optional_range(merged, total));
                    }
                }
                if let Some(terminal_range) = port.terminal_capture_range {
                    let with_node =
                        terminal_range.checked_add(&node_base, "终端采集延迟累加节点耗时")?;
                    merged = Some(merge_optional_range(merged, with_node));
                }
                capture_ranges.insert(port.port_id.clone(), merged.unwrap_or(node_base));
            }
        }
    }

    for node_id in topological_nodes.iter().rev() {
        let node = match node_map.get(node_id) {
            Some(found) => *found,
            None => continue,
        };
        let node_base = node.processing_latency.checked_add(
            &JackLatencyRange::fixed(node.lookahead_frames),
            "节点处理与前瞻延迟相加",
        )?;

        for port in &node.ports {
            if port.direction == JackPortDirection::Output {
                let mut merged: Option<JackLatencyRange> = None;
                if let Some(downstream_ports) = outgoing_by_port.get(&port.port_id) {
                    for downstream_port in downstream_ports {
                        if let Some(&downstream_range) = playback_ranges.get(downstream_port) {
                            merged = Some(merge_optional_range(merged, downstream_range));
                        }
                    }
                }
                if let Some(terminal_range) = port.terminal_playback_range {
                    merged = Some(merge_optional_range(merged, terminal_range));
                }
                playback_ranges.insert(
                    port.port_id.clone(),
                    merged.unwrap_or_else(JackLatencyRange::zero),
                );
            }
        }

        let routes = resolved_internal_routes(node);
        for port in &node.ports {
            if port.direction == JackPortDirection::Input {
                let mut merged: Option<JackLatencyRange> = None;
                for route in &routes {
                    if route.input_port_id == port.port_id {
                        let output_range = playback_ranges
                            .get(&route.output_port_id)
                            .copied()
                            .unwrap_or_else(JackLatencyRange::zero);
                        let with_node =
                            output_range.checked_add(&node_base, "反向回放延迟累加节点耗时")?;
                        let total = with_node.checked_add(
                            &route.extra_latency,
                            "反向回放延迟累加内部路由附加耗时",
                        )?;
                        merged = Some(merge_optional_range(merged, total));
                    }
                }
                if let Some(terminal_range) = port.terminal_playback_range {
                    let with_node =
                        terminal_range.checked_add(&node_base, "终端回放延迟累加节点耗时")?;
                    merged = Some(merge_optional_range(merged, with_node));
                }
                playback_ranges.insert(port.port_id.clone(), merged.unwrap_or(node_base));
            }
        }
    }

    let mut port_latencies: BTreeMap<String, JackPortLatencySnapshot> = BTreeMap::new();
    let mut max_roundtrip_frames: u32 = 0;
    let mut max_spread_frames: u32 = 0;

    for (port_id, meta) in &port_map {
        let capture_range = capture_ranges
            .get(port_id)
            .copied()
            .unwrap_or_else(JackLatencyRange::zero);
        let playback_range = playback_ranges
            .get(port_id)
            .copied()
            .unwrap_or_else(JackLatencyRange::zero);
        let roundtrip_range = capture_range.checked_add(&playback_range, "端口往返延迟合并计算")?;

        max_roundtrip_frames = max_roundtrip_frames.max(roundtrip_range.max_frames);
        max_spread_frames = max_spread_frames
            .max(capture_range.spread_frames())
            .max(playback_range.spread_frames());

        port_latencies.insert(
            port_id.clone(),
            JackPortLatencySnapshot {
                port_id: port_id.clone(),
                node_id: meta.node_id.clone(),
                direction: meta.direction,
                role: meta.role,
                capture_range,
                playback_range,
                roundtrip_range,
            },
        );
    }

    let mut branch_compensations: Vec<JackBranchCompensation> = Vec::new();
    let mut max_compensation_frames: u32 = 0;
    let mut diagnostics: Vec<JackLatencyDiagnostic> = Vec::new();

    if !spec.period_frames.is_power_of_two() {
        diagnostics.push(JackLatencyDiagnostic {
            severity: DiagnosticSeverity::Warning,
            code: String::from("NON_POWER_OF_TWO_PERIOD"),
            subject_id: spec.graph_id.clone(),
            message: format!(
                "周期帧数 {} 不是二的整数次幂，部分音频驱动可能触发额外缓冲对齐开销",
                spec.period_frames
            ),
        });
    }

    for (merge_port_id, sources) in &incoming_by_port {
        if sources.len() < 2 {
            continue;
        }
        let mut target_max: u32 = 0;
        for source_port_id in sources {
            if let Some(range) = capture_ranges.get(source_port_id) {
                target_max = target_max.max(range.max_frames);
            }
        }
        let mut has_mismatch = false;
        let mut has_variable_spread = false;
        for source_port_id in sources {
            let source_range = capture_ranges
                .get(source_port_id)
                .copied()
                .unwrap_or_else(JackLatencyRange::zero);
            let compensation_frames = target_max.saturating_sub(source_range.max_frames);
            let residual_spread_frames = source_range.spread_frames();
            if compensation_frames > 0 {
                has_mismatch = true;
            }
            if residual_spread_frames > 0 {
                has_variable_spread = true;
            }
            max_compensation_frames = max_compensation_frames.max(compensation_frames);
            branch_compensations.push(JackBranchCompensation {
                merge_port_id: merge_port_id.clone(),
                source_port_id: source_port_id.clone(),
                source_capture_range: source_range,
                target_aligned_max_frames: target_max,
                compensation_frames,
                residual_spread_frames,
            });
        }
        if has_mismatch {
            diagnostics.push(JackLatencyDiagnostic {
                severity: DiagnosticSeverity::Info,
                code: String::from("PDC_COMPENSATION_REQUIRED"),
                subject_id: merge_port_id.clone(),
                message: format!(
                    "汇聚端口 {} 的并行分支最大采集延迟不一致，已按目标 {} 帧计算延迟补偿",
                    merge_port_id, target_max
                ),
            });
        }
        if has_variable_spread {
            diagnostics.push(JackLatencyDiagnostic {
                severity: DiagnosticSeverity::Warning,
                code: String::from("VARIABLE_LATENCY_SPREAD_AT_MERGE"),
                subject_id: merge_port_id.clone(),
                message: format!(
                    "汇聚端口 {} 存在最小与最大延迟不等的可变延迟分支，固定延迟线无法消除全部相位差",
                    merge_port_id
                ),
            });
        }
    }

    for (port_id, meta) in &port_map {
        let has_in = incoming_by_port.contains_key(port_id);
        let has_out = outgoing_by_port.contains_key(port_id);
        if meta.role == JackPortRole::ClientPort && !has_in && !has_out {
            diagnostics.push(JackLatencyDiagnostic {
                severity: DiagnosticSeverity::Warning,
                code: String::from("DISCONNECTED_CLIENT_PORT"),
                subject_id: port_id.clone(),
                message: format!("客户端端口 {} 未连接到任何图路径，延迟保持默认值", port_id),
            });
        }
    }

    if let Some(limit) = spec.budget.max_roundtrip_frames {
        if max_roundtrip_frames > limit {
            diagnostics.push(JackLatencyDiagnostic {
                severity: DiagnosticSeverity::Error,
                code: String::from("BUDGET_ROUNDTRIP_EXCEEDED"),
                subject_id: spec.graph_id.clone(),
                message: format!(
                    "最大端到端往返延迟 {} 帧超过预算上限 {} 帧",
                    max_roundtrip_frames, limit
                ),
            });
        }
    }

    if let Some(limit) = spec.budget.max_spread_frames {
        if max_spread_frames > limit {
            diagnostics.push(JackLatencyDiagnostic {
                severity: DiagnosticSeverity::Error,
                code: String::from("BUDGET_SPREAD_EXCEEDED"),
                subject_id: spec.graph_id.clone(),
                message: format!(
                    "最大端口延迟跨度 {} 帧超过预算上限 {} 帧",
                    max_spread_frames, limit
                ),
            });
        }
    }

    if let Some(limit) = spec.budget.max_compensation_frames {
        if max_compensation_frames > limit {
            diagnostics.push(JackLatencyDiagnostic {
                severity: DiagnosticSeverity::Error,
                code: String::from("BUDGET_COMPENSATION_EXCEEDED"),
                subject_id: spec.graph_id.clone(),
                message: format!(
                    "最大并行分支延迟补偿 {} 帧超过预算上限 {} 帧",
                    max_compensation_frames, limit
                ),
            });
        }
    }

    let capture_pass_nodes = topological_nodes.clone();
    let mut playback_pass_nodes = topological_nodes.clone();
    playback_pass_nodes.reverse();

    let mut steps: Vec<JackLatencyCallbackStep> = Vec::new();
    for (order_index, node_id) in capture_pass_nodes.iter().enumerate() {
        let mut updated_ports: Vec<String> = node_map
            .get(node_id)
            .map(|n| {
                n.ports
                    .iter()
                    .filter(|p| p.direction == JackPortDirection::Output)
                    .map(|p| p.port_id.clone())
                    .collect()
            })
            .unwrap_or_default();
        updated_ports.sort();
        steps.push(JackLatencyCallbackStep {
            mode: JackLatencyMode::Capture,
            order_index,
            node_id: node_id.clone(),
            updated_ports,
        });
    }
    for (order_index, node_id) in playback_pass_nodes.iter().enumerate() {
        let mut updated_ports: Vec<String> = node_map
            .get(node_id)
            .map(|n| {
                n.ports
                    .iter()
                    .filter(|p| p.direction == JackPortDirection::Input)
                    .map(|p| p.port_id.clone())
                    .collect()
            })
            .unwrap_or_default();
        updated_ports.sort();
        steps.push(JackLatencyCallbackStep {
            mode: JackLatencyMode::Playback,
            order_index,
            node_id: node_id.clone(),
            updated_ports,
        });
    }

    let callback_plan = JackLatencyCallbackPlan {
        capture_pass_nodes,
        playback_pass_nodes,
        steps,
    };

    let max_roundtrip_micros = frames_to_micros(max_roundtrip_frames, spec.sample_rate_hz)?;
    let compliant = !diagnostics
        .iter()
        .any(|d| d.severity == DiagnosticSeverity::Error);
    let spec_fingerprint_fnv1a64 = compute_report_fingerprint(
        spec,
        &topological_nodes,
        &port_latencies,
        &branch_compensations,
    );

    Ok(JackLatencyAuditReport {
        graph_id: spec.graph_id.clone(),
        sample_rate_hz: spec.sample_rate_hz,
        period_frames: spec.period_frames,
        periods_per_cycle: spec.periods_per_cycle,
        hardware_io_cycle_frames,
        topological_nodes,
        port_latencies,
        branch_compensations,
        callback_plan,
        max_roundtrip_frames,
        max_roundtrip_micros,
        max_spread_frames,
        max_compensation_frames,
        diagnostics,
        compliant,
        spec_fingerprint_fnv1a64,
    })
}

#[derive(Debug, Default, Clone)]
pub struct JackLatencyGraphRegistry {
    reports: BTreeMap<String, JackLatencyAuditReport>,
}

impl JackLatencyGraphRegistry {
    pub fn new() -> Self {
        Self {
            reports: BTreeMap::new(),
        }
    }

    pub fn register_graph(
        &mut self,
        spec: &JackGraphSpec,
    ) -> Result<JackLatencyAuditReport, JackLatencySpecError> {
        let report = evaluate_jack_latency_graph(spec)?;
        self.reports.insert(report.graph_id.clone(), report.clone());
        Ok(report)
    }

    pub fn get_report(
        &self,
        graph_id: &str,
    ) -> Result<&JackLatencyAuditReport, JackLatencySpecError> {
        self.reports
            .get(graph_id)
            .ok_or_else(|| JackLatencySpecError::SnapshotNotFound {
                graph_id: graph_id.to_string(),
            })
    }

    pub fn remove_graph(&mut self, graph_id: &str) -> bool {
        self.reports.remove(graph_id).is_some()
    }

    pub fn list_graph_ids(&self) -> Vec<String> {
        self.reports.keys().cloned().collect()
    }

    pub fn non_compliant_graph_ids(&self) -> Vec<String> {
        self.reports
            .iter()
            .filter(|(_, report)| !report.compliant)
            .map(|(graph_id, _)| graph_id.clone())
            .collect()
    }
}

#[cfg(test)]
mod tests;

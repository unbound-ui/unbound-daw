use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::error::Error;
use std::f64::consts::FRAC_PI_2;
use std::fmt;

const MAX_SUPPORTED_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_SUPPORTED_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_PLUGIN_LATENCY_SECONDS: u64 = 10;
const MAX_OVERSAMPLING_FACTOR: u32 = 64;
const MAX_GRAPH_NODES: usize = 512;
const MAX_GRAPH_EDGES: usize = 2048;
const MAX_PLUGINS_PER_NODE: usize = 64;
const MAX_HISTORY_ENTRIES: usize = 256;
const DEFAULT_LIVE_BUDGET_MS: f64 = 10.0;
const DEFAULT_MIN_CROSSFADE_SAMPLES: u64 = 32;
const DEFAULT_MAX_CROSSFADE_SAMPLES: u64 = 4096;
const DEFAULT_CROSSFADE_MS: f64 = 2.0;
const DEFAULT_SMALL_JUMP_THRESHOLD_SAMPLES: u64 = 64;
const DEFAULT_LARGE_JUMP_THRESHOLD_SAMPLES: u64 = 4096;
const DEFAULT_MUTE_HOLD_SAMPLES: u64 = 64;
const DEFAULT_MAX_GAIN_STEP_PER_SAMPLE: f64 = 0.05;
const MAX_ID_BYTES: usize = 128;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LatencySpecError {
    EmptyIdentifier,
    IdentifierTooLong {
        max_bytes: usize,
        actual_bytes: usize,
    },
    InvalidSampleRate {
        rate_hz: u32,
    },
    InvalidOversampling {
        factor: u32,
    },
    LatencyExceedsLimit {
        reported_samples: u64,
        max_samples: u64,
    },
    LookaheadExceedsLatency {
        lookahead_samples: u64,
        reported_samples: u64,
    },
    StaleReportSequence {
        plugin_id: String,
        previous_sequence: u64,
        incoming_sequence: u64,
    },
    DynamicChangeForbidden {
        plugin_id: String,
    },
    DuplicateNode {
        node_id: String,
    },
    MissingNode {
        node_id: String,
    },
    DuplicateEdge {
        from: String,
        to: String,
    },
    SelfLoopForbidden {
        node_id: String,
    },
    GraphCycleDetected,
    GraphNodeLimitExceeded {
        limit: usize,
    },
    GraphEdgeLimitExceeded {
        limit: usize,
    },
    NodePluginLimitExceeded {
        node_id: String,
        limit: usize,
    },
    UnknownPluginReference {
        node_id: String,
        plugin_id: String,
    },
    ArithmeticOverflow,
    InvalidAntiPopPolicy,
    InvalidCrossfadeProgress,
    BufferLengthMismatch {
        expected: usize,
        actual: usize,
    },
    InvalidCompensationTarget {
        target_id: String,
    },
}

impl fmt::Display for LatencySpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier => f.write_str("标识符不能为空"),
            Self::IdentifierTooLong {
                max_bytes,
                actual_bytes,
            } => write!(
                f,
                "标识符字节长度超出上限：当前 {actual_bytes} 字节，最大允许 {max_bytes} 字节"
            ),
            Self::InvalidSampleRate { rate_hz } => {
                write!(f, "采样率不受支持：{rate_hz} 赫兹")
            }
            Self::InvalidOversampling { factor } => {
                write!(f, "过采样倍率无效：{factor} 倍（需为不超过上限的 2 的幂）")
            }
            Self::LatencyExceedsLimit {
                reported_samples,
                max_samples,
            } => write!(
                f,
                "插件延迟采样点超出上限：上报 {reported_samples} 采样点，最大允许 {max_samples} 采样点"
            ),
            Self::LookaheadExceedsLatency {
                lookahead_samples,
                reported_samples,
            } => write!(
                f,
                "前瞻缓冲 {lookahead_samples} 采样点不能大于总延迟 {reported_samples} 采样点"
            ),
            Self::StaleReportSequence {
                plugin_id,
                previous_sequence,
                incoming_sequence,
            } => write!(
                f,
                "插件 {plugin_id} 的延迟上报序号已过期：当前序号 {previous_sequence}，新序号 {incoming_sequence}"
            ),
            Self::DynamicChangeForbidden { plugin_id } => {
                write!(f, "插件 {plugin_id} 当前不允许动态修改延迟")
            }
            Self::DuplicateNode { node_id } => {
                write!(f, "路由图中已存在重复节点：{node_id}")
            }
            Self::MissingNode { node_id } => {
                write!(f, "路由图中找不到指定节点：{node_id}")
            }
            Self::DuplicateEdge { from, to } => {
                write!(f, "路由图中已存在重复连线：{from} 至 {to}")
            }
            Self::SelfLoopForbidden { node_id } => {
                write!(f, "路由节点禁止自环连接：{node_id}")
            }
            Self::GraphCycleDetected => f.write_str("路由图中检测到循环依赖，无法完成延迟补偿计算"),
            Self::GraphNodeLimitExceeded { limit } => {
                write!(f, "路由图节点数量超出上限：最大允许 {limit} 个")
            }
            Self::GraphEdgeLimitExceeded { limit } => {
                write!(f, "路由图连线数量超出上限：最大允许 {limit} 条")
            }
            Self::NodePluginLimitExceeded { node_id, limit } => {
                write!(
                    f,
                    "节点 {node_id} 挂载插件数量超出上限：最大允许 {limit} 个"
                )
            }
            Self::UnknownPluginReference { node_id, plugin_id } => {
                write!(f, "节点 {node_id} 引用了未注册的插件：{plugin_id}")
            }
            Self::ArithmeticOverflow => f.write_str("延迟补偿计算发生整数溢出"),
            Self::InvalidAntiPopPolicy => f.write_str("跳变防爆音策略参数不合法"),
            Self::InvalidCrossfadeProgress => {
                f.write_str("淡变进度参数必须在 0 到 1 之间且为有限值")
            }
            Self::BufferLengthMismatch { expected, actual } => {
                write!(
                    f,
                    "音频缓冲长度不一致：预期 {expected} 帧，实际 {actual} 帧"
                )
            }
            Self::InvalidCompensationTarget { target_id } => {
                write!(f, "补偿目标标识无效：{target_id}")
            }
        }
    }
}

impl Error for LatencySpecError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LatencyChangeReason {
    InitialLoad,
    PresetSwitch,
    LookaheadAdjust,
    OversamplingSwitch,
    BypassToggle,
    LiveLowLatencyMode,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RoutingNodeKind {
    Track,
    SeriesChain,
    ParallelBus,
    SidechainSend,
    MasterBus,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransportPlayState {
    Stopped,
    Playing,
    Recording,
    OfflineBouncing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AntiPopStrategy {
    None,
    CrossfadeLinear,
    CrossfadeEqualPower,
    ZeroCrossAligned,
    SilentMuteRamp,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginLatencyReport {
    pub plugin_id: String,
    pub reported_samples: u64,
    pub lookahead_samples: u64,
    pub oversampling_factor: u32,
    pub sample_rate_hz: u32,
    pub sequence: u64,
    pub change_reason: LatencyChangeReason,
    pub bypassed: bool,
    pub dynamic_allowed: bool,
}

impl PluginLatencyReport {
    pub fn effective_samples(&self) -> u64 {
        if self.bypassed {
            0
        } else {
            self.reported_samples
        }
    }

    pub fn validate(&self) -> Result<(), LatencySpecError> {
        validate_identifier(&self.plugin_id)?;
        if self.sample_rate_hz < MIN_SUPPORTED_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SUPPORTED_SAMPLE_RATE_HZ
        {
            return Err(LatencySpecError::InvalidSampleRate {
                rate_hz: self.sample_rate_hz,
            });
        }
        if self.oversampling_factor == 0
            || self.oversampling_factor > MAX_OVERSAMPLING_FACTOR
            || !self.oversampling_factor.is_power_of_two()
        {
            return Err(LatencySpecError::InvalidOversampling {
                factor: self.oversampling_factor,
            });
        }
        let max_samples = u64::from(self.sample_rate_hz)
            .checked_mul(MAX_PLUGIN_LATENCY_SECONDS)
            .ok_or(LatencySpecError::ArithmeticOverflow)?;
        if self.reported_samples > max_samples {
            return Err(LatencySpecError::LatencyExceedsLimit {
                reported_samples: self.reported_samples,
                max_samples,
            });
        }
        if !self.bypassed && self.lookahead_samples > self.reported_samples {
            return Err(LatencySpecError::LookaheadExceedsLatency {
                lookahead_samples: self.lookahead_samples,
                reported_samples: self.reported_samples,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LatencyReportReceipt {
    pub plugin_id: String,
    pub sequence: u64,
    pub previous_effective_samples: u64,
    pub new_effective_samples: u64,
    pub delta_samples: i64,
    pub changed: bool,
    pub reason: LatencyChangeReason,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LatencyReportTracker {
    reports: BTreeMap<String, PluginLatencyReport>,
    history: Vec<LatencyReportReceipt>,
}

impl Default for LatencyReportTracker {
    fn default() -> Self {
        Self::new()
    }
}

impl LatencyReportTracker {
    pub fn new() -> Self {
        Self {
            reports: BTreeMap::new(),
            history: Vec::new(),
        }
    }

    pub fn submit_report(
        &mut self,
        report: PluginLatencyReport,
    ) -> Result<LatencyReportReceipt, LatencySpecError> {
        report.validate()?;
        let previous_effective = match self.reports.get(&report.plugin_id) {
            Some(prev) => {
                if report.sequence <= prev.sequence {
                    return Err(LatencySpecError::StaleReportSequence {
                        plugin_id: report.plugin_id,
                        previous_sequence: prev.sequence,
                        incoming_sequence: report.sequence,
                    });
                }
                if !prev.dynamic_allowed
                    && report.effective_samples() != prev.effective_samples()
                    && report.change_reason != LatencyChangeReason::BypassToggle
                {
                    return Err(LatencySpecError::DynamicChangeForbidden {
                        plugin_id: report.plugin_id,
                    });
                }
                prev.effective_samples()
            }
            None => 0,
        };
        let new_effective = report.effective_samples();
        let delta_samples = checked_delta_i64(previous_effective, new_effective)?;
        let receipt = LatencyReportReceipt {
            plugin_id: report.plugin_id.clone(),
            sequence: report.sequence,
            previous_effective_samples: previous_effective,
            new_effective_samples: new_effective,
            delta_samples,
            changed: delta_samples != 0,
            reason: report.change_reason,
        };
        self.reports.insert(report.plugin_id.clone(), report);
        if self.history.len() >= MAX_HISTORY_ENTRIES {
            self.history.remove(0);
        }
        self.history.push(receipt.clone());
        Ok(receipt)
    }

    pub fn get_report(&self, plugin_id: &str) -> Option<&PluginLatencyReport> {
        self.reports.get(plugin_id)
    }

    pub fn effective_latency(&self, plugin_id: &str) -> Option<u64> {
        self.reports
            .get(plugin_id)
            .map(PluginLatencyReport::effective_samples)
    }

    pub fn reports(&self) -> &BTreeMap<String, PluginLatencyReport> {
        &self.reports
    }

    pub fn history(&self) -> &[LatencyReportReceipt] {
        &self.history
    }

    pub fn snapshot_effective_latencies(&self) -> BTreeMap<String, u64> {
        let mut out = BTreeMap::new();
        for (id, report) in &self.reports {
            out.insert(id.clone(), report.effective_samples());
        }
        out
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PdcNode {
    pub id: String,
    pub label: String,
    pub kind: RoutingNodeKind,
    pub plugin_ids: Vec<String>,
    pub extra_fixed_samples: u64,
    pub bypassed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct PdcEdge {
    pub from: String,
    pub to: String,
    pub is_sidechain: bool,
    pub enabled: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NodePdcReport {
    pub node_id: String,
    pub kind: RoutingNodeKind,
    pub arrival_latency_samples: u64,
    pub self_latency_samples: u64,
    pub output_latency_samples: u64,
    pub bypassed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EdgeCompensation {
    pub from: String,
    pub to: String,
    pub is_sidechain: bool,
    pub delay_samples: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PdcCompensationPlan {
    pub sample_rate_hz: u32,
    pub topological_order: Vec<String>,
    pub node_reports: BTreeMap<String, NodePdcReport>,
    pub edge_compensations: Vec<EdgeCompensation>,
    pub total_graph_latency_samples: u64,
    pub total_graph_latency_ms: f64,
    pub live_budget_ms: f64,
    pub exceeds_live_budget: bool,
    pub max_single_compensation_samples: u64,
}

impl PdcCompensationPlan {
    pub fn edge_delay_map(&self) -> BTreeMap<(String, String, bool), u64> {
        let mut map = BTreeMap::new();
        for comp in &self.edge_compensations {
            map.insert(
                (comp.from.clone(), comp.to.clone(), comp.is_sidechain),
                comp.delay_samples,
            );
        }
        map
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PdcGraph {
    nodes: BTreeMap<String, PdcNode>,
    edges: Vec<PdcEdge>,
    edge_keys: BTreeSet<(String, String, bool)>,
    sample_rate_hz: u32,
    live_budget_ms: f64,
}

impl PdcGraph {
    pub fn new(sample_rate_hz: u32) -> Result<Self, LatencySpecError> {
        if !(MIN_SUPPORTED_SAMPLE_RATE_HZ..=MAX_SUPPORTED_SAMPLE_RATE_HZ).contains(&sample_rate_hz)
        {
            return Err(LatencySpecError::InvalidSampleRate {
                rate_hz: sample_rate_hz,
            });
        }
        Ok(Self {
            nodes: BTreeMap::new(),
            edges: Vec::new(),
            edge_keys: BTreeSet::new(),
            sample_rate_hz,
            live_budget_ms: DEFAULT_LIVE_BUDGET_MS,
        })
    }

    pub fn set_live_budget_ms(&mut self, live_budget_ms: f64) -> Result<(), LatencySpecError> {
        if !live_budget_ms.is_finite() || live_budget_ms < 0.0 {
            return Err(LatencySpecError::InvalidAntiPopPolicy);
        }
        self.live_budget_ms = live_budget_ms;
        Ok(())
    }

    pub fn add_node(&mut self, node: PdcNode) -> Result<(), LatencySpecError> {
        validate_identifier(&node.id)?;
        if self.nodes.len() >= MAX_GRAPH_NODES {
            return Err(LatencySpecError::GraphNodeLimitExceeded {
                limit: MAX_GRAPH_NODES,
            });
        }
        if self.nodes.contains_key(&node.id) {
            return Err(LatencySpecError::DuplicateNode { node_id: node.id });
        }
        if node.plugin_ids.len() > MAX_PLUGINS_PER_NODE {
            return Err(LatencySpecError::NodePluginLimitExceeded {
                node_id: node.id,
                limit: MAX_PLUGINS_PER_NODE,
            });
        }
        for plugin_id in &node.plugin_ids {
            validate_identifier(plugin_id)?;
        }
        self.nodes.insert(node.id.clone(), node);
        Ok(())
    }

    pub fn add_edge(&mut self, edge: PdcEdge) -> Result<(), LatencySpecError> {
        validate_identifier(&edge.from)?;
        validate_identifier(&edge.to)?;
        if self.edges.len() >= MAX_GRAPH_EDGES {
            return Err(LatencySpecError::GraphEdgeLimitExceeded {
                limit: MAX_GRAPH_EDGES,
            });
        }
        if edge.from == edge.to {
            return Err(LatencySpecError::SelfLoopForbidden { node_id: edge.from });
        }
        if !self.nodes.contains_key(&edge.from) {
            return Err(LatencySpecError::MissingNode { node_id: edge.from });
        }
        if !self.nodes.contains_key(&edge.to) {
            return Err(LatencySpecError::MissingNode { node_id: edge.to });
        }
        let key = (edge.from.clone(), edge.to.clone(), edge.is_sidechain);
        if self.edge_keys.contains(&key) {
            return Err(LatencySpecError::DuplicateEdge {
                from: edge.from,
                to: edge.to,
            });
        }
        self.edge_keys.insert(key);
        self.edges.push(edge);
        self.edges.sort();
        Ok(())
    }

    pub fn node(&self, node_id: &str) -> Option<&PdcNode> {
        self.nodes.get(node_id)
    }

    pub fn recalculate_pdc(
        &self,
        plugin_latencies: &BTreeMap<String, u64>,
        strict_plugin_lookup: bool,
    ) -> Result<PdcCompensationPlan, LatencySpecError> {
        let mut indegree: BTreeMap<String, usize> = BTreeMap::new();
        let mut outgoing: BTreeMap<String, Vec<PdcEdge>> = BTreeMap::new();
        let mut incoming: BTreeMap<String, Vec<PdcEdge>> = BTreeMap::new();

        for id in self.nodes.keys() {
            indegree.insert(id.clone(), 0);
            outgoing.insert(id.clone(), Vec::new());
            incoming.insert(id.clone(), Vec::new());
        }

        for edge in &self.edges {
            if !edge.enabled {
                continue;
            }
            if let Some(deg) = indegree.get_mut(&edge.to) {
                *deg = deg
                    .checked_add(1)
                    .ok_or(LatencySpecError::ArithmeticOverflow)?;
            }
            if let Some(list) = outgoing.get_mut(&edge.from) {
                list.push(edge.clone());
            }
            if let Some(list) = incoming.get_mut(&edge.to) {
                list.push(edge.clone());
            }
        }

        let mut ready: VecDeque<String> = VecDeque::new();
        for (id, deg) in &indegree {
            if *deg == 0 {
                ready.push_back(id.clone());
            }
        }

        let mut topological_order = Vec::with_capacity(self.nodes.len());
        while let Some(node_id) = ready.pop_front() {
            topological_order.push(node_id.clone());
            if let Some(edges) = outgoing.get(&node_id) {
                for edge in edges {
                    if let Some(deg) = indegree.get_mut(&edge.to) {
                        *deg = deg.saturating_sub(1);
                        if *deg == 0 {
                            ready.push_back(edge.to.clone());
                        }
                    }
                }
            }
        }

        if topological_order.len() != self.nodes.len() {
            return Err(LatencySpecError::GraphCycleDetected);
        }

        let mut node_reports: BTreeMap<String, NodePdcReport> = BTreeMap::new();
        let mut edge_compensations: Vec<EdgeCompensation> = Vec::new();
        let mut total_graph_latency_samples: u64 = 0;
        let mut max_single_compensation_samples: u64 = 0;

        for node_id in &topological_order {
            let node = self
                .nodes
                .get(node_id)
                .ok_or_else(|| LatencySpecError::MissingNode {
                    node_id: node_id.clone(),
                })?;

            let mut self_latency_samples = node.extra_fixed_samples;
            if !node.bypassed {
                for plugin_id in &node.plugin_ids {
                    let plugin_latency = match plugin_latencies.get(plugin_id) {
                        Some(v) => *v,
                        None if strict_plugin_lookup => {
                            return Err(LatencySpecError::UnknownPluginReference {
                                node_id: node.id.clone(),
                                plugin_id: plugin_id.clone(),
                            });
                        }
                        None => 0,
                    };
                    self_latency_samples = self_latency_samples
                        .checked_add(plugin_latency)
                        .ok_or(LatencySpecError::ArithmeticOverflow)?;
                }
            }

            let mut arrival_latency_samples: u64 = 0;
            if let Some(in_edges) = incoming.get(node_id) {
                for edge in in_edges {
                    let upstream_output = node_reports
                        .get(&edge.from)
                        .map(|r| r.output_latency_samples)
                        .ok_or_else(|| LatencySpecError::MissingNode {
                            node_id: edge.from.clone(),
                        })?;
                    if upstream_output > arrival_latency_samples {
                        arrival_latency_samples = upstream_output;
                    }
                }
                for edge in in_edges {
                    let upstream_output = node_reports
                        .get(&edge.from)
                        .map(|r| r.output_latency_samples)
                        .ok_or_else(|| LatencySpecError::MissingNode {
                            node_id: edge.from.clone(),
                        })?;
                    let delay_samples = arrival_latency_samples.saturating_sub(upstream_output);
                    if delay_samples > max_single_compensation_samples {
                        max_single_compensation_samples = delay_samples;
                    }
                    edge_compensations.push(EdgeCompensation {
                        from: edge.from.clone(),
                        to: edge.to.clone(),
                        is_sidechain: edge.is_sidechain,
                        delay_samples,
                    });
                }
            }

            let output_latency_samples = arrival_latency_samples
                .checked_add(self_latency_samples)
                .ok_or(LatencySpecError::ArithmeticOverflow)?;
            if output_latency_samples > total_graph_latency_samples {
                total_graph_latency_samples = output_latency_samples;
            }

            node_reports.insert(
                node_id.clone(),
                NodePdcReport {
                    node_id: node.id.clone(),
                    kind: node.kind,
                    arrival_latency_samples,
                    self_latency_samples,
                    output_latency_samples,
                    bypassed: node.bypassed,
                },
            );
        }

        let total_graph_latency_ms =
            samples_to_ms(total_graph_latency_samples, self.sample_rate_hz);
        let exceeds_live_budget = total_graph_latency_ms > self.live_budget_ms;

        Ok(PdcCompensationPlan {
            sample_rate_hz: self.sample_rate_hz,
            topological_order,
            node_reports,
            edge_compensations,
            total_graph_latency_samples,
            total_graph_latency_ms,
            live_budget_ms: self.live_budget_ms,
            exceeds_live_budget,
            max_single_compensation_samples,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct AntiPopPolicy {
    pub min_crossfade_samples: u64,
    pub max_crossfade_samples: u64,
    pub default_crossfade_ms: f64,
    pub small_jump_threshold_samples: u64,
    pub large_jump_threshold_samples: u64,
    pub mute_hold_samples: u64,
    pub max_allowed_gain_step_per_sample: f64,
    pub allow_immediate_when_stopped: bool,
    pub prefer_equal_power_for_bus: bool,
}

impl Default for AntiPopPolicy {
    fn default() -> Self {
        Self {
            min_crossfade_samples: DEFAULT_MIN_CROSSFADE_SAMPLES,
            max_crossfade_samples: DEFAULT_MAX_CROSSFADE_SAMPLES,
            default_crossfade_ms: DEFAULT_CROSSFADE_MS,
            small_jump_threshold_samples: DEFAULT_SMALL_JUMP_THRESHOLD_SAMPLES,
            large_jump_threshold_samples: DEFAULT_LARGE_JUMP_THRESHOLD_SAMPLES,
            mute_hold_samples: DEFAULT_MUTE_HOLD_SAMPLES,
            max_allowed_gain_step_per_sample: DEFAULT_MAX_GAIN_STEP_PER_SAMPLE,
            allow_immediate_when_stopped: true,
            prefer_equal_power_for_bus: true,
        }
    }
}

impl AntiPopPolicy {
    pub fn validate(&self) -> Result<(), LatencySpecError> {
        if self.min_crossfade_samples == 0
            || self.min_crossfade_samples > self.max_crossfade_samples
            || !self.default_crossfade_ms.is_finite()
            || self.default_crossfade_ms <= 0.0
            || self.small_jump_threshold_samples > self.large_jump_threshold_samples
            || !self.max_allowed_gain_step_per_sample.is_finite()
            || self.max_allowed_gain_step_per_sample <= 0.0
            || self.max_allowed_gain_step_per_sample > 1.0
        {
            return Err(LatencySpecError::InvalidAntiPopPolicy);
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TransitionPlan {
    pub target_id: String,
    pub old_delay_samples: u64,
    pub new_delay_samples: u64,
    pub delta_samples: i64,
    pub strategy: AntiPopStrategy,
    pub crossfade_samples: u64,
    pub mute_hold_samples: u64,
    pub requires_dual_tap: bool,
    pub max_step_delta: f64,
    pub duration_ms: f64,
    pub immediate: bool,
}

pub fn plan_anti_pop_transition(
    target_id: &str,
    old_delay_samples: u64,
    new_delay_samples: u64,
    sample_rate_hz: u32,
    play_state: TransportPlayState,
    policy: &AntiPopPolicy,
) -> Result<TransitionPlan, LatencySpecError> {
    if target_id.trim().is_empty() {
        return Err(LatencySpecError::InvalidCompensationTarget {
            target_id: target_id.to_owned(),
        });
    }
    if !(MIN_SUPPORTED_SAMPLE_RATE_HZ..=MAX_SUPPORTED_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(LatencySpecError::InvalidSampleRate {
            rate_hz: sample_rate_hz,
        });
    }
    policy.validate()?;

    let delta_samples = checked_delta_i64(old_delay_samples, new_delay_samples)?;
    let abs_delta = delta_samples.unsigned_abs();

    if abs_delta == 0 {
        return Ok(TransitionPlan {
            target_id: target_id.to_owned(),
            old_delay_samples,
            new_delay_samples,
            delta_samples: 0,
            strategy: AntiPopStrategy::None,
            crossfade_samples: 0,
            mute_hold_samples: 0,
            requires_dual_tap: false,
            max_step_delta: 0.0,
            duration_ms: 0.0,
            immediate: true,
        });
    }

    if play_state == TransportPlayState::Stopped && policy.allow_immediate_when_stopped {
        return Ok(TransitionPlan {
            target_id: target_id.to_owned(),
            old_delay_samples,
            new_delay_samples,
            delta_samples,
            strategy: AntiPopStrategy::None,
            crossfade_samples: 0,
            mute_hold_samples: 0,
            requires_dual_tap: false,
            max_step_delta: 0.0,
            duration_ms: 0.0,
            immediate: true,
        });
    }

    let base_fade = ms_to_samples(policy.default_crossfade_ms, sample_rate_hz)
        .clamp(policy.min_crossfade_samples, policy.max_crossfade_samples);

    let (strategy, crossfade_samples, mute_hold_samples, requires_dual_tap) =
        if abs_delta >= policy.large_jump_threshold_samples {
            let fade = base_fade.max(min_slew_samples(
                1.0,
                policy.max_allowed_gain_step_per_sample,
            ));
            let clamped = fade.clamp(policy.min_crossfade_samples, policy.max_crossfade_samples);
            (
                AntiPopStrategy::SilentMuteRamp,
                clamped,
                policy.mute_hold_samples,
                false,
            )
        } else if abs_delta <= policy.small_jump_threshold_samples {
            let fade = base_fade.max(min_slew_samples(
                1.0,
                policy.max_allowed_gain_step_per_sample,
            ));
            let clamped = fade.clamp(policy.min_crossfade_samples, policy.max_crossfade_samples);
            let strat = if policy.prefer_equal_power_for_bus {
                AntiPopStrategy::CrossfadeEqualPower
            } else {
                AntiPopStrategy::CrossfadeLinear
            };
            (strat, clamped, 0, true)
        } else if play_state == TransportPlayState::OfflineBouncing {
            let fade = base_fade.max(min_slew_samples(
                1.0,
                policy.max_allowed_gain_step_per_sample,
            ));
            let clamped = fade.clamp(policy.min_crossfade_samples, policy.max_crossfade_samples);
            (AntiPopStrategy::CrossfadeEqualPower, clamped, 0, true)
        } else {
            let fade = base_fade.max(min_slew_samples(
                1.0,
                policy.max_allowed_gain_step_per_sample,
            ));
            let clamped = fade.clamp(policy.min_crossfade_samples, policy.max_crossfade_samples);
            (AntiPopStrategy::ZeroCrossAligned, clamped, 0, true)
        };

    let peak_slope = match strategy {
        AntiPopStrategy::CrossfadeEqualPower => FRAC_PI_2,
        AntiPopStrategy::None => 0.0,
        AntiPopStrategy::CrossfadeLinear
        | AntiPopStrategy::ZeroCrossAligned
        | AntiPopStrategy::SilentMuteRamp => 1.0,
    };
    let max_step_delta = if crossfade_samples == 0 {
        0.0
    } else {
        peak_slope / (crossfade_samples as f64)
    };
    let total_transition_samples = crossfade_samples
        .checked_add(mute_hold_samples)
        .ok_or(LatencySpecError::ArithmeticOverflow)?;
    let duration_ms = samples_to_ms(total_transition_samples, sample_rate_hz);

    Ok(TransitionPlan {
        target_id: target_id.to_owned(),
        old_delay_samples,
        new_delay_samples,
        delta_samples,
        strategy,
        crossfade_samples,
        mute_hold_samples,
        requires_dual_tap,
        max_step_delta,
        duration_ms,
        immediate: false,
    })
}

pub fn evaluate_crossfade_gains(
    strategy: AntiPopStrategy,
    progress: f64,
) -> Result<(f64, f64), LatencySpecError> {
    if !progress.is_finite() || !(0.0..=1.0).contains(&progress) {
        return Err(LatencySpecError::InvalidCrossfadeProgress);
    }
    let gains = match strategy {
        AntiPopStrategy::None => {
            if progress < 1.0 {
                (1.0, 0.0)
            } else {
                (0.0, 1.0)
            }
        }
        AntiPopStrategy::CrossfadeLinear | AntiPopStrategy::ZeroCrossAligned => {
            (1.0 - progress, progress)
        }
        AntiPopStrategy::CrossfadeEqualPower => {
            let angle = progress * FRAC_PI_2;
            (angle.cos(), angle.sin())
        }
        AntiPopStrategy::SilentMuteRamp => {
            if progress <= 0.5 {
                let fade_out = 1.0 - (progress * 2.0);
                (fade_out, 0.0)
            } else {
                let fade_in = (progress - 0.5) * 2.0;
                (0.0, fade_in)
            }
        }
    };
    Ok(gains)
}

pub fn apply_anti_pop_crossfade(
    old_block: &[f32],
    new_block: &[f32],
    strategy: AntiPopStrategy,
    start_frame: u64,
    total_fade_samples: u64,
    output: &mut [f32],
) -> Result<(), LatencySpecError> {
    if old_block.len() != new_block.len() {
        return Err(LatencySpecError::BufferLengthMismatch {
            expected: old_block.len(),
            actual: new_block.len(),
        });
    }
    if output.len() != old_block.len() {
        return Err(LatencySpecError::BufferLengthMismatch {
            expected: old_block.len(),
            actual: output.len(),
        });
    }
    for idx in 0..old_block.len() {
        let frame_pos = start_frame.saturating_add(idx as u64);
        let progress = if total_fade_samples == 0 {
            1.0
        } else {
            (frame_pos as f64 / total_fade_samples as f64).clamp(0.0, 1.0)
        };
        let (old_gain, new_gain) = evaluate_crossfade_gains(strategy, progress)?;
        let sample =
            (f64::from(old_block[idx]) * old_gain) + (f64::from(new_block[idx]) * new_gain);
        output[idx] = sample as f32;
    }
    Ok(())
}

pub fn compute_max_sample_step(samples: &[f32]) -> f32 {
    let mut max_step = 0.0_f32;
    let mut iter = samples.iter();
    if let Some(first) = iter.next() {
        let mut prev = *first;
        for curr in iter {
            let diff = (*curr - prev).abs();
            if diff > max_step {
                max_step = diff;
            }
            prev = *curr;
        }
    }
    max_step
}

#[derive(Clone, Debug, PartialEq)]
pub struct LatencyUpdateBatch {
    pub receipt: LatencyReportReceipt,
    pub previous_total_latency_samples: u64,
    pub new_plan: PdcCompensationPlan,
    pub transitions: Vec<TransitionPlan>,
    pub total_delta_samples: i64,
    pub requires_audio_thread_swap: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LatencyReportCoordinator {
    tracker: LatencyReportTracker,
    graph: PdcGraph,
    policy: AntiPopPolicy,
    active_plan: PdcCompensationPlan,
}

impl LatencyReportCoordinator {
    pub fn new(graph: PdcGraph, policy: AntiPopPolicy) -> Result<Self, LatencySpecError> {
        policy.validate()?;
        let tracker = LatencyReportTracker::new();
        let active_plan = graph.recalculate_pdc(&BTreeMap::new(), false)?;
        Ok(Self {
            tracker,
            graph,
            policy,
            active_plan,
        })
    }

    pub fn active_plan(&self) -> &PdcCompensationPlan {
        &self.active_plan
    }

    pub fn tracker(&self) -> &LatencyReportTracker {
        &self.tracker
    }

    pub fn graph(&self) -> &PdcGraph {
        &self.graph
    }

    pub fn apply_latency_report(
        &mut self,
        report: PluginLatencyReport,
        play_state: TransportPlayState,
    ) -> Result<LatencyUpdateBatch, LatencySpecError> {
        let mut staged_tracker = self.tracker.clone();
        let receipt = staged_tracker.submit_report(report)?;
        let staged_latencies = staged_tracker.snapshot_effective_latencies();
        let new_plan = self.graph.recalculate_pdc(&staged_latencies, false)?;

        let old_edges = self.active_plan.edge_delay_map();
        let new_edges = new_plan.edge_delay_map();
        let mut transitions = Vec::new();
        for (edge_key, new_delay) in &new_edges {
            let old_delay = old_edges.get(edge_key).copied().unwrap_or(0);
            if old_delay != *new_delay {
                let target_id = format!(
                    "{}->{}[{}]",
                    edge_key.0,
                    edge_key.1,
                    if edge_key.2 { "sc" } else { "main" }
                );
                let plan = plan_anti_pop_transition(
                    &target_id,
                    old_delay,
                    *new_delay,
                    new_plan.sample_rate_hz,
                    play_state,
                    &self.policy,
                )?;
                transitions.push(plan);
            }
        }

        let previous_total = self.active_plan.total_graph_latency_samples;
        let total_delta_samples =
            checked_delta_i64(previous_total, new_plan.total_graph_latency_samples)?;
        let requires_audio_thread_swap = !transitions.is_empty() || total_delta_samples != 0;

        self.tracker = staged_tracker;
        self.active_plan = new_plan.clone();

        Ok(LatencyUpdateBatch {
            receipt,
            previous_total_latency_samples: previous_total,
            new_plan,
            transitions,
            total_delta_samples,
            requires_audio_thread_swap,
        })
    }
}

fn validate_identifier(id: &str) -> Result<(), LatencySpecError> {
    if id.trim().is_empty() {
        return Err(LatencySpecError::EmptyIdentifier);
    }
    if id.len() > MAX_ID_BYTES {
        return Err(LatencySpecError::IdentifierTooLong {
            max_bytes: MAX_ID_BYTES,
            actual_bytes: id.len(),
        });
    }
    Ok(())
}

fn checked_delta_i64(previous: u64, next: u64) -> Result<i64, LatencySpecError> {
    let diff = i128::from(next) - i128::from(previous);
    i64::try_from(diff).map_err(|_| LatencySpecError::ArithmeticOverflow)
}

fn samples_to_ms(samples: u64, sample_rate_hz: u32) -> f64 {
    if sample_rate_hz == 0 {
        0.0
    } else {
        (samples as f64) * 1000.0 / (sample_rate_hz as f64)
    }
}

fn ms_to_samples(ms: f64, sample_rate_hz: u32) -> u64 {
    ((ms * f64::from(sample_rate_hz)) / 1000.0).ceil().max(1.0) as u64
}

fn min_slew_samples(peak_gain: f64, max_step_per_sample: f64) -> u64 {
    (peak_gain / max_step_per_sample).ceil().max(1.0) as u64
}

#[cfg(test)]
mod tests;

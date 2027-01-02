use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

fn fnv1a_init() -> u64 {
    0xcbf2_9ce4_8422_2325
}

fn fnv1a_byte(hash: &mut u64, byte: u8) {
    *hash ^= u64::from(byte);
    *hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
}

fn fnv1a_bytes(hash: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        fnv1a_byte(hash, *byte);
    }
}

fn fnv1a_str(hash: &mut u64, text: &str) {
    fnv1a_u64(hash, text.len() as u64);
    fnv1a_bytes(hash, text.as_bytes());
}

fn fnv1a_u64(hash: &mut u64, value: u64) {
    fnv1a_bytes(hash, &value.to_le_bytes());
}

fn fnv1a_i64(hash: &mut u64, value: i64) {
    fnv1a_bytes(hash, &value.to_le_bytes());
}

fn fnv1a_bool(hash: &mut u64, value: bool) {
    fnv1a_byte(hash, u8::from(value));
}

fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() {
        return 0.0;
    }
    let clamped = db.clamp(-144.0, 48.0);
    10.0_f64.powf(clamped / 20.0)
}

fn validate_identifier(raw: &str, label: &str) -> Result<String, SidechainAlignError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(SidechainAlignError::EmptyIdentifier {
            field: label.to_string(),
        });
    }
    if trimmed.len() > 128 {
        return Err(SidechainAlignError::IdentifierTooLong {
            field: label.to_string(),
            max_len: 128,
            actual_len: trimmed.len(),
        });
    }
    if trimmed.chars().any(char::is_control) {
        return Err(SidechainAlignError::InvalidIdentifierChar {
            field: label.to_string(),
            value: trimmed.to_string(),
        });
    }
    Ok(trimmed.to_string())
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BusNodeId(String);

impl BusNodeId {
    pub fn new(raw: impl AsRef<str>) -> Result<Self, SidechainAlignError> {
        Ok(Self(validate_identifier(raw.as_ref(), "总线节点标识")?))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for BusNodeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SidechainEdgeId(String);

impl SidechainEdgeId {
    pub fn new(raw: impl AsRef<str>) -> Result<Self, SidechainAlignError> {
        Ok(Self(validate_identifier(raw.as_ref(), "侧链路由标识")?))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for SidechainEdgeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProcessorId(String);

impl ProcessorId {
    pub fn new(raw: impl AsRef<str>) -> Result<Self, SidechainAlignError> {
        Ok(Self(validate_identifier(raw.as_ref(), "处理器标识")?))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ProcessorId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SidechainAlignError {
    EmptyIdentifier {
        field: String,
    },
    IdentifierTooLong {
        field: String,
        max_len: usize,
        actual_len: usize,
    },
    InvalidIdentifierChar {
        field: String,
        value: String,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidBudget {
        field: String,
        value: u64,
    },
    InvalidDelayMs {
        value_ms: String,
    },
    InvalidGainDb {
        value_db: String,
    },
    InvalidChannelCount {
        channels: usize,
    },
    DuplicateNode {
        node_id: String,
    },
    DuplicateProcessor {
        node_id: String,
        processor_id: String,
    },
    DuplicateSidechainEdge {
        edge_id: String,
    },
    MissingNode {
        node_id: String,
        context: String,
    },
    MissingProcessor {
        node_id: String,
        processor_id: String,
    },
    SelfLoopDetected {
        node_id: String,
    },
    CycleDetected {
        cycle_nodes: Vec<String>,
    },
    GraphDepthExceeded {
        max_depth: usize,
        actual_depth: usize,
    },
    LatencyOverflow {
        context: String,
    },
    CompensationBudgetExceeded {
        edge_id: String,
        required_samples: u64,
        max_samples: u64,
    },
    BufferLengthMismatch {
        expected: usize,
        actual: usize,
        context: String,
    },
    DelayExceedsCapacity {
        delay_samples: usize,
        capacity_samples: usize,
    },
    InvalidImpulsePosition {
        position: usize,
        length: usize,
    },
    MissingImpulsePeak {
        path: String,
    },
}

impl fmt::Display for SidechainAlignError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { field } => write!(f, "{field}不能为空"),
            Self::IdentifierTooLong {
                field,
                max_len,
                actual_len,
            } => write!(
                f,
                "{field}长度超出上限：允许最大 {max_len} 字节，实际 {actual_len} 字节"
            ),
            Self::InvalidIdentifierChar { field, value } => {
                write!(f, "{field}包含非法控制字符：{value}")
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率非法：{sample_rate_hz} Hz，必须在 8000..=768000 范围内"
                )
            }
            Self::InvalidBudget { field, value } => {
                write!(f, "延迟补偿配置参数非法：{field}={value}")
            }
            Self::InvalidDelayMs { value_ms } => {
                write!(f, "毫秒延迟数值非法：{value_ms}，必须为非负有限值")
            }
            Self::InvalidGainDb { value_db } => {
                write!(f, "侧链键控增益数值非法：{value_db} dB，必须为有限值")
            }
            Self::InvalidChannelCount { channels } => {
                write!(f, "声道数非法：{channels}，仅支持 1..=64 声道")
            }
            Self::DuplicateNode { node_id } => write!(f, "存在重复总线节点：{node_id}"),
            Self::DuplicateProcessor {
                node_id,
                processor_id,
            } => write!(f, "节点 {node_id} 内存在重复处理器：{processor_id}"),
            Self::DuplicateSidechainEdge { edge_id } => {
                write!(f, "存在重复侧链路由：{edge_id}")
            }
            Self::MissingNode { node_id, context } => {
                write!(f, "{context}引用的总线节点不存在：{node_id}")
            }
            Self::MissingProcessor {
                node_id,
                processor_id,
            } => write!(f, "总线节点 {node_id} 中不存在目标处理器：{processor_id}"),
            Self::SelfLoopDetected { node_id } => {
                write!(f, "检测到节点自环反馈：{node_id}")
            }
            Self::CycleDetected { cycle_nodes } => {
                write!(f, "检测到音频或侧链反馈环路：{}", cycle_nodes.join(" -> "))
            }
            Self::GraphDepthExceeded {
                max_depth,
                actual_depth,
            } => write!(
                f,
                "音频总线拓扑深度超限：上限 {max_depth}，实际 {actual_depth}"
            ),
            Self::LatencyOverflow { context } => {
                write!(f, "延迟累加发生整数溢出：{context}")
            }
            Self::CompensationBudgetExceeded {
                edge_id,
                required_samples,
                max_samples,
            } => write!(
                f,
                "侧链路由 {edge_id} 所需补偿延迟 {required_samples} 采样超出预算上限 {max_samples} 采样"
            ),
            Self::BufferLengthMismatch {
                expected,
                actual,
                context,
            } => write!(
                f,
                "{context}缓冲区长度不一致：期望 {expected}，实际 {actual}"
            ),
            Self::DelayExceedsCapacity {
                delay_samples,
                capacity_samples,
            } => write!(
                f,
                "延迟线目标延迟 {delay_samples} 采样超出环形缓冲区容量 {capacity_samples} 采样"
            ),
            Self::InvalidImpulsePosition { position, length } => {
                write!(f, "脉冲校验位置越界：位置 {position}，长度 {length}")
            }
            Self::MissingImpulsePeak { path } => {
                write!(f, "脉冲对齐校验未在 {path} 检测到有效峰值")
            }
        }
    }
}

impl Error for SidechainAlignError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BusNodeKind {
    AudioTrack,
    AuxBus,
    GroupBus,
    SidechainSplitter,
    DynamicsProcessor,
    MasterBus,
}

impl BusNodeKind {
    pub fn tag(self) -> u8 {
        match self {
            Self::AudioTrack => 1,
            Self::AuxBus => 2,
            Self::GroupBus => 3,
            Self::SidechainSplitter => 4,
            Self::DynamicsProcessor => 5,
            Self::MasterBus => 6,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TapPoint {
    PreFx,
    PreFader,
    PostFader,
    PostPan,
}

impl TapPoint {
    pub fn tag(self) -> u8 {
        match self {
            Self::PreFx => 1,
            Self::PreFader => 2,
            Self::PostFader => 3,
            Self::PostPan => 4,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DelayUnit {
    Samples(u64),
    Milliseconds(f64),
}

impl DelayUnit {
    pub fn to_samples(self, sample_rate_hz: u32) -> Result<u64, SidechainAlignError> {
        if !(8_000..=768_000).contains(&sample_rate_hz) {
            return Err(SidechainAlignError::InvalidSampleRate { sample_rate_hz });
        }
        match self {
            Self::Samples(value) => Ok(value),
            Self::Milliseconds(ms) => {
                if !ms.is_finite() || ms < 0.0 {
                    return Err(SidechainAlignError::InvalidDelayMs {
                        value_ms: format!("{ms}"),
                    });
                }
                let scaled = (ms * f64::from(sample_rate_hz)) / 1000.0;
                if !scaled.is_finite() || scaled > u64::MAX as f64 {
                    return Err(SidechainAlignError::LatencyOverflow {
                        context: "毫秒到采样换算".to_string(),
                    });
                }
                Ok(scaled.round() as u64)
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SidechainChannelPolicy {
    MonoSum,
    StereoLinked,
    LeftOnly,
    RightOnly,
    MidOnly,
    SideOnly,
}

impl SidechainChannelPolicy {
    pub fn tag(self) -> u8 {
        match self {
            Self::MonoSum => 1,
            Self::StereoLinked => 2,
            Self::LeftOnly => 3,
            Self::RightOnly => 4,
            Self::MidOnly => 5,
            Self::SideOnly => 6,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlignmentMode {
    AutoCompensate,
    StrictRejectOverflow,
    ManualOffset { offset_samples: i64 },
    Bypass,
}

impl AlignmentMode {
    pub fn tag(self) -> u8 {
        match self {
            Self::AutoCompensate => 1,
            Self::StrictRejectOverflow => 2,
            Self::ManualOffset { .. } => 3,
            Self::Bypass => 4,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompensationConfig {
    pub sample_rate_hz: u32,
    pub max_compensation_samples: u64,
    pub max_lookahead_samples: u64,
    pub default_block_size: usize,
    pub alignment_mode: AlignmentMode,
    pub warn_threshold_samples: u64,
    pub allow_negative_key_advance: bool,
    pub max_graph_depth: usize,
}

impl CompensationConfig {
    pub fn studio_default(sample_rate_hz: u32) -> Result<Self, SidechainAlignError> {
        if !(8_000..=768_000).contains(&sample_rate_hz) {
            return Err(SidechainAlignError::InvalidSampleRate { sample_rate_hz });
        }
        Ok(Self {
            sample_rate_hz,
            max_compensation_samples: u64::from(sample_rate_hz) * 2,
            max_lookahead_samples: u64::from(sample_rate_hz) / 4,
            default_block_size: 256,
            alignment_mode: AlignmentMode::AutoCompensate,
            warn_threshold_samples: 64,
            allow_negative_key_advance: false,
            max_graph_depth: 64,
        })
    }

    pub fn validate(&self) -> Result<(), SidechainAlignError> {
        if !(8_000..=768_000).contains(&self.sample_rate_hz) {
            return Err(SidechainAlignError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.max_compensation_samples == 0 {
            return Err(SidechainAlignError::InvalidBudget {
                field: "最大补偿延迟".to_string(),
                value: self.max_compensation_samples,
            });
        }
        if self.default_block_size == 0 || self.default_block_size > 65_536 {
            return Err(SidechainAlignError::InvalidBudget {
                field: "默认处理块大小".to_string(),
                value: self.default_block_size as u64,
            });
        }
        if self.max_graph_depth == 0 || self.max_graph_depth > 1024 {
            return Err(SidechainAlignError::InvalidBudget {
                field: "最大拓扑深度".to_string(),
                value: self.max_graph_depth as u64,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProcessorLatency {
    pub id: ProcessorId,
    pub name: String,
    pub processing_latency_samples: u64,
    pub lookahead_samples: u64,
    pub bypassed: bool,
    pub is_sidechain_detector: bool,
}

impl ProcessorLatency {
    pub fn effective_processing_latency(&self) -> u64 {
        if self.bypassed {
            0
        } else {
            self.processing_latency_samples
        }
    }

    pub fn effective_lookahead(&self) -> u64 {
        if self.bypassed {
            0
        } else {
            self.lookahead_samples
        }
    }

    pub fn total_latency_samples(&self) -> Result<u64, SidechainAlignError> {
        self.effective_processing_latency()
            .checked_add(self.effective_lookahead())
            .ok_or_else(|| SidechainAlignError::LatencyOverflow {
                context: format!("处理器 {}", self.id),
            })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BusNodeSpec {
    pub id: BusNodeId,
    pub label: String,
    pub kind: BusNodeKind,
    pub channels: usize,
    pub fader_latency_samples: u64,
    pub pan_latency_samples: u64,
    pub processors: Vec<ProcessorLatency>,
}

impl BusNodeSpec {
    pub fn validate(&self) -> Result<(), SidechainAlignError> {
        if self.channels == 0 || self.channels > 64 {
            return Err(SidechainAlignError::InvalidChannelCount {
                channels: self.channels,
            });
        }
        let mut seen = BTreeSet::new();
        for proc_item in &self.processors {
            if !seen.insert(proc_item.id.clone()) {
                return Err(SidechainAlignError::DuplicateProcessor {
                    node_id: self.id.to_string(),
                    processor_id: proc_item.id.to_string(),
                });
            }
        }
        Ok(())
    }

    pub fn internal_latency_at_tap(&self, tap_point: TapPoint) -> Result<u64, SidechainAlignError> {
        match tap_point {
            TapPoint::PreFx => Ok(0),
            TapPoint::PreFader => self.total_fx_latency(),
            TapPoint::PostFader => self
                .total_fx_latency()?
                .checked_add(self.fader_latency_samples)
                .ok_or_else(|| SidechainAlignError::LatencyOverflow {
                    context: format!("节点 {} 推子后取点", self.id),
                }),
            TapPoint::PostPan => self
                .total_fx_latency()?
                .checked_add(self.fader_latency_samples)
                .and_then(|v| v.checked_add(self.pan_latency_samples))
                .ok_or_else(|| SidechainAlignError::LatencyOverflow {
                    context: format!("节点 {} 声像后取点", self.id),
                }),
        }
    }

    pub fn total_fx_latency(&self) -> Result<u64, SidechainAlignError> {
        let mut acc = 0_u64;
        for proc_item in &self.processors {
            let add = proc_item.total_latency_samples()?;
            acc = acc
                .checked_add(add)
                .ok_or_else(|| SidechainAlignError::LatencyOverflow {
                    context: format!("节点 {} 效果器链", self.id),
                })?;
        }
        Ok(acc)
    }

    pub fn latency_before_processor(
        &self,
        processor_id: &ProcessorId,
    ) -> Result<(u64, u64), SidechainAlignError> {
        let mut before = 0_u64;
        for proc_item in &self.processors {
            if &proc_item.id == processor_id {
                return Ok((before, proc_item.effective_lookahead()));
            }
            before = before
                .checked_add(proc_item.total_latency_samples()?)
                .ok_or_else(|| SidechainAlignError::LatencyOverflow {
                    context: format!("节点 {} 处理器 {processor_id} 前置链", self.id),
                })?;
        }
        Err(SidechainAlignError::MissingProcessor {
            node_id: self.id.to_string(),
            processor_id: processor_id.to_string(),
        })
    }

    pub fn total_node_latency(&self) -> Result<u64, SidechainAlignError> {
        self.internal_latency_at_tap(TapPoint::PostPan)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct AudioEdge {
    pub source: BusNodeId,
    pub target: BusNodeId,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SidechainEdge {
    pub id: SidechainEdgeId,
    pub key_source: BusNodeId,
    pub tap_point: TapPoint,
    pub target_node: BusNodeId,
    pub target_processor: ProcessorId,
    pub extra_filter_latency_samples: u64,
    pub pre_delay_samples: u64,
    pub key_gain_db: f64,
    pub channel_policy: SidechainChannelPolicy,
    pub enabled: bool,
}

impl SidechainEdge {
    pub fn validate(&self) -> Result<(), SidechainAlignError> {
        if !self.key_gain_db.is_finite() {
            return Err(SidechainAlignError::InvalidGainDb {
                value_db: format!("{}", self.key_gain_db),
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NodeLatencySummary {
    pub node_id: BusNodeId,
    pub upstream_arrival_samples: u64,
    pub max_upstream_arrival_samples: u64,
    pub min_upstream_arrival_samples: u64,
    pub branch_skew_samples: u64,
    pub own_total_latency_samples: u64,
    pub output_latency_samples: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AlignmentStatus {
    AlignedExact,
    AlignedWithKeyDelay,
    AlignedWithAudioDelay,
    ClampedByBudget,
    ManualOverride,
    Bypassed,
}

impl AlignmentStatus {
    pub fn tag(self) -> u8 {
        match self {
            Self::AlignedExact => 1,
            Self::AlignedWithKeyDelay => 2,
            Self::AlignedWithAudioDelay => 3,
            Self::ClampedByBudget => 4,
            Self::ManualOverride => 5,
            Self::Bypassed => 6,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AlignmentWarningKind {
    BudgetClamped,
    LookaheadHigh,
    ResidualSkewHigh,
    UpstreamBranchSkew,
    ManualOverrideApplied,
    KeyFilterLatencyPresent,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AlignmentWarning {
    pub edge_id: SidechainEdgeId,
    pub kind: AlignmentWarningKind,
    pub detail: String,
    pub value_samples: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SidechainEdgePlan {
    pub edge_id: SidechainEdgeId,
    pub key_source: BusNodeId,
    pub target_node: BusNodeId,
    pub target_processor: ProcessorId,
    pub tap_point: TapPoint,
    pub channel_policy: SidechainChannelPolicy,
    pub key_gain_linear: f64,
    pub key_path_latency_samples: u64,
    pub audio_arrival_latency_samples: u64,
    pub detector_lookahead_samples: u64,
    pub raw_delta_samples: i64,
    pub key_delay_samples: u64,
    pub audio_delay_samples: u64,
    pub effective_residual_skew_samples: i64,
    pub status: AlignmentStatus,
    pub warnings: Vec<AlignmentWarning>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AlignmentSummary {
    pub total_nodes: usize,
    pub total_sidechain_edges: usize,
    pub active_sidechain_edges: usize,
    pub exact_aligned_count: usize,
    pub key_delayed_count: usize,
    pub audio_delayed_count: usize,
    pub clamped_count: usize,
    pub bypassed_count: usize,
    pub max_key_delay_samples: u64,
    pub max_audio_delay_samples: u64,
    pub max_abs_residual_skew_samples: u64,
    pub total_warning_count: usize,
    pub total_graph_latency_samples: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AlignmentPlan {
    pub sample_rate_hz: u32,
    pub topological_order: Vec<BusNodeId>,
    pub node_latencies: BTreeMap<BusNodeId, NodeLatencySummary>,
    pub sidechain_plans: BTreeMap<SidechainEdgeId, SidechainEdgePlan>,
    pub summary: AlignmentSummary,
    pub fingerprint: u64,
}

impl AlignmentPlan {
    pub fn has_warnings(&self) -> bool {
        self.summary.total_warning_count > 0
    }

    pub fn is_fully_compensated(&self) -> bool {
        self.summary.clamped_count == 0 && self.summary.max_abs_residual_skew_samples == 0
    }
}

#[derive(Clone, Debug, Default)]
pub struct BusGraph {
    nodes: BTreeMap<BusNodeId, BusNodeSpec>,
    audio_edges: BTreeSet<AudioEdge>,
    sidechain_edges: BTreeMap<SidechainEdgeId, SidechainEdge>,
}

impl BusGraph {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_node(&mut self, node: BusNodeSpec) -> Result<(), SidechainAlignError> {
        node.validate()?;
        if self.nodes.contains_key(&node.id) {
            return Err(SidechainAlignError::DuplicateNode {
                node_id: node.id.to_string(),
            });
        }
        self.nodes.insert(node.id.clone(), node);
        Ok(())
    }

    pub fn node(&self, id: &BusNodeId) -> Option<&BusNodeSpec> {
        self.nodes.get(id)
    }

    pub fn add_audio_edge(
        &mut self,
        source: BusNodeId,
        target: BusNodeId,
    ) -> Result<(), SidechainAlignError> {
        if !self.nodes.contains_key(&source) {
            return Err(SidechainAlignError::MissingNode {
                node_id: source.to_string(),
                context: "音频连线起点".to_string(),
            });
        }
        if !self.nodes.contains_key(&target) {
            return Err(SidechainAlignError::MissingNode {
                node_id: target.to_string(),
                context: "音频连线终点".to_string(),
            });
        }
        if source == target {
            return Err(SidechainAlignError::SelfLoopDetected {
                node_id: source.to_string(),
            });
        }
        self.audio_edges.insert(AudioEdge { source, target });
        Ok(())
    }

    pub fn add_sidechain_edge(&mut self, edge: SidechainEdge) -> Result<(), SidechainAlignError> {
        edge.validate()?;
        if self.sidechain_edges.contains_key(&edge.id) {
            return Err(SidechainAlignError::DuplicateSidechainEdge {
                edge_id: edge.id.to_string(),
            });
        }
        if !self.nodes.contains_key(&edge.key_source) {
            return Err(SidechainAlignError::MissingNode {
                node_id: edge.key_source.to_string(),
                context: format!("侧链路由 {} 键控源", edge.id),
            });
        }
        let target_spec =
            self.nodes
                .get(&edge.target_node)
                .ok_or_else(|| SidechainAlignError::MissingNode {
                    node_id: edge.target_node.to_string(),
                    context: format!("侧链路由 {} 目标节点", edge.id),
                })?;
        let _ = target_spec.latency_before_processor(&edge.target_processor)?;
        if edge.key_source == edge.target_node {
            return Err(SidechainAlignError::SelfLoopDetected {
                node_id: edge.key_source.to_string(),
            });
        }
        self.sidechain_edges.insert(edge.id.clone(), edge);
        Ok(())
    }

    fn build_combined_adjacency(&self) -> BTreeMap<BusNodeId, BTreeSet<BusNodeId>> {
        let mut adj: BTreeMap<BusNodeId, BTreeSet<BusNodeId>> = BTreeMap::new();
        for node_id in self.nodes.keys() {
            adj.entry(node_id.clone()).or_default();
        }
        for edge in &self.audio_edges {
            adj.entry(edge.source.clone())
                .or_default()
                .insert(edge.target.clone());
        }
        for edge in self.sidechain_edges.values() {
            if edge.enabled {
                adj.entry(edge.key_source.clone())
                    .or_default()
                    .insert(edge.target_node.clone());
            }
        }
        adj
    }

    fn find_cycle(&self, adj: &BTreeMap<BusNodeId, BTreeSet<BusNodeId>>) -> Option<Vec<String>> {
        let mut visiting = BTreeSet::new();
        let mut visited = BTreeSet::new();
        let mut stack: Vec<BusNodeId> = Vec::new();
        for start in self.nodes.keys() {
            if visited.contains(start) {
                continue;
            }
            if let Some(cycle) = dfs_cycle(start, adj, &mut visiting, &mut visited, &mut stack) {
                return Some(cycle);
            }
        }
        None
    }

    pub fn validate(&self, max_graph_depth: usize) -> Result<Vec<BusNodeId>, SidechainAlignError> {
        let adj = self.build_combined_adjacency();
        if let Some(cycle_nodes) = self.find_cycle(&adj) {
            return Err(SidechainAlignError::CycleDetected { cycle_nodes });
        }
        let mut indegree: BTreeMap<BusNodeId, usize> = BTreeMap::new();
        for node_id in self.nodes.keys() {
            indegree.insert(node_id.clone(), 0);
        }
        for targets in adj.values() {
            for target in targets {
                if let Some(entry) = indegree.get_mut(target) {
                    *entry += 1;
                }
            }
        }
        let mut ready = BTreeSet::new();
        for (node_id, deg) in &indegree {
            if *deg == 0 {
                ready.insert(node_id.clone());
            }
        }
        let mut order = Vec::with_capacity(self.nodes.len());
        let mut depth_map: BTreeMap<BusNodeId, usize> = BTreeMap::new();
        let mut max_seen_depth = 0_usize;
        while let Some(current) = ready.pop_first() {
            let cur_depth = *depth_map.get(&current).unwrap_or(&0);
            if cur_depth > max_seen_depth {
                max_seen_depth = cur_depth;
            }
            order.push(current.clone());
            if let Some(targets) = adj.get(&current) {
                for next in targets {
                    let next_depth = cur_depth + 1;
                    let entry_depth = depth_map.entry(next.clone()).or_insert(0);
                    if next_depth > *entry_depth {
                        *entry_depth = next_depth;
                    }
                    if let Some(deg) = indegree.get_mut(next) {
                        *deg -= 1;
                        if *deg == 0 {
                            ready.insert(next.clone());
                        }
                    }
                }
            }
        }
        if order.len() != self.nodes.len() {
            return Err(SidechainAlignError::CycleDetected {
                cycle_nodes: vec!["未知环路".to_string()],
            });
        }
        if max_seen_depth > max_graph_depth {
            return Err(SidechainAlignError::GraphDepthExceeded {
                max_depth: max_graph_depth,
                actual_depth: max_seen_depth,
            });
        }
        Ok(order)
    }

    pub fn compute_main_path_latencies(
        &self,
        topological_order: &[BusNodeId],
    ) -> Result<BTreeMap<BusNodeId, NodeLatencySummary>, SidechainAlignError> {
        let mut incoming_audio: BTreeMap<BusNodeId, Vec<BusNodeId>> = BTreeMap::new();
        for node_id in self.nodes.keys() {
            incoming_audio.entry(node_id.clone()).or_default();
        }
        for edge in &self.audio_edges {
            incoming_audio
                .entry(edge.target.clone())
                .or_default()
                .push(edge.source.clone());
        }

        let mut results: BTreeMap<BusNodeId, NodeLatencySummary> = BTreeMap::new();
        for node_id in topological_order {
            let node = self
                .nodes
                .get(node_id)
                .ok_or_else(|| SidechainAlignError::MissingNode {
                    node_id: node_id.to_string(),
                    context: "拓扑延迟计算".to_string(),
                })?;
            let own_total = node.total_node_latency()?;
            let sources = incoming_audio
                .get(node_id)
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            let (min_arr, max_arr) = if sources.is_empty() {
                (0_u64, 0_u64)
            } else {
                let mut cur_min = u64::MAX;
                let mut cur_max = 0_u64;
                for src in sources {
                    let src_lat = results
                        .get(src)
                        .ok_or_else(|| SidechainAlignError::MissingNode {
                            node_id: src.to_string(),
                            context: "上游输出延迟".to_string(),
                        })?
                        .output_latency_samples;
                    if src_lat < cur_min {
                        cur_min = src_lat;
                    }
                    if src_lat > cur_max {
                        cur_max = src_lat;
                    }
                }
                (cur_min, cur_max)
            };
            let output_latency = max_arr.checked_add(own_total).ok_or_else(|| {
                SidechainAlignError::LatencyOverflow {
                    context: format!("节点 {node_id} 输出总延迟"),
                }
            })?;
            results.insert(
                node_id.clone(),
                NodeLatencySummary {
                    node_id: node_id.clone(),
                    upstream_arrival_samples: max_arr,
                    max_upstream_arrival_samples: max_arr,
                    min_upstream_arrival_samples: min_arr,
                    branch_skew_samples: max_arr.saturating_sub(min_arr),
                    own_total_latency_samples: own_total,
                    output_latency_samples: output_latency,
                },
            );
        }
        Ok(results)
    }

    pub fn build_alignment_plan(
        &self,
        config: &CompensationConfig,
    ) -> Result<AlignmentPlan, SidechainAlignError> {
        config.validate()?;
        let order = self.validate(config.max_graph_depth)?;
        let node_latencies = self.compute_main_path_latencies(&order)?;

        let mut sidechain_plans: BTreeMap<SidechainEdgeId, SidechainEdgePlan> = BTreeMap::new();
        let mut active_count = 0_usize;
        let mut exact_count = 0_usize;
        let mut key_delayed_count = 0_usize;
        let mut audio_delayed_count = 0_usize;
        let mut clamped_count = 0_usize;
        let mut bypassed_count = 0_usize;
        let mut max_key_delay = 0_u64;
        let mut max_audio_delay = 0_u64;
        let mut max_abs_skew = 0_u64;
        let mut total_warnings = 0_usize;

        for (edge_id, edge) in &self.sidechain_edges {
            let key_node = self.nodes.get(&edge.key_source).ok_or_else(|| {
                SidechainAlignError::MissingNode {
                    node_id: edge.key_source.to_string(),
                    context: format!("侧链路由 {edge_id}"),
                }
            })?;
            let target_node = self.nodes.get(&edge.target_node).ok_or_else(|| {
                SidechainAlignError::MissingNode {
                    node_id: edge.target_node.to_string(),
                    context: format!("侧链路由 {edge_id}"),
                }
            })?;
            let key_upstream = node_latencies
                .get(&edge.key_source)
                .ok_or_else(|| SidechainAlignError::MissingNode {
                    node_id: edge.key_source.to_string(),
                    context: "键控源上游延迟".to_string(),
                })?
                .upstream_arrival_samples;
            let key_internal = key_node.internal_latency_at_tap(edge.tap_point)?;
            let key_path_latency = key_upstream
                .checked_add(key_internal)
                .and_then(|v| v.checked_add(edge.extra_filter_latency_samples))
                .and_then(|v| v.checked_add(edge.pre_delay_samples))
                .ok_or_else(|| SidechainAlignError::LatencyOverflow {
                    context: format!("侧链路由 {edge_id} 键控路径延迟"),
                })?;

            let target_summary = node_latencies.get(&edge.target_node).ok_or_else(|| {
                SidechainAlignError::MissingNode {
                    node_id: edge.target_node.to_string(),
                    context: "目标节点上游延迟".to_string(),
                }
            })?;
            let (before_proc, lookahead) =
                target_node.latency_before_processor(&edge.target_processor)?;
            let audio_arrival = target_summary
                .upstream_arrival_samples
                .checked_add(before_proc)
                .ok_or_else(|| SidechainAlignError::LatencyOverflow {
                    context: format!("侧链路由 {edge_id} 主音频到达延迟"),
                })?;
            let target_key_ref = audio_arrival.checked_add(lookahead).ok_or_else(|| {
                SidechainAlignError::LatencyOverflow {
                    context: format!("侧链路由 {edge_id} 目标参考延迟"),
                }
            })?;

            let delta_i128 = i128::from(target_key_ref) - i128::from(key_path_latency);
            let raw_delta =
                i64::try_from(delta_i128).map_err(|_| SidechainAlignError::LatencyOverflow {
                    context: format!("侧链路由 {edge_id} 延迟差值"),
                })?;

            let mut warnings = Vec::new();
            if target_summary.branch_skew_samples > config.warn_threshold_samples {
                warnings.push(AlignmentWarning {
                    edge_id: edge_id.clone(),
                    kind: AlignmentWarningKind::UpstreamBranchSkew,
                    detail: format!(
                        "目标节点 {} 上游多分支到达偏斜达 {} 采样",
                        edge.target_node, target_summary.branch_skew_samples
                    ),
                    value_samples: target_summary.branch_skew_samples,
                });
            }
            if lookahead > config.max_lookahead_samples {
                warnings.push(AlignmentWarning {
                    edge_id: edge_id.clone(),
                    kind: AlignmentWarningKind::LookaheadHigh,
                    detail: format!(
                        "处理器 {} 前瞻延迟 {} 采样超过建议上限 {} 采样",
                        edge.target_processor, lookahead, config.max_lookahead_samples
                    ),
                    value_samples: lookahead,
                });
            }
            if edge.extra_filter_latency_samples > 0 {
                warnings.push(AlignmentWarning {
                    edge_id: edge_id.clone(),
                    kind: AlignmentWarningKind::KeyFilterLatencyPresent,
                    detail: format!(
                        "键控路径包含额外滤波器延迟 {} 采样",
                        edge.extra_filter_latency_samples
                    ),
                    value_samples: edge.extra_filter_latency_samples,
                });
            }

            let (key_delay, audio_delay, residual, status) = if !edge.enabled
                || matches!(config.alignment_mode, AlignmentMode::Bypass)
            {
                bypassed_count += 1;
                (0_u64, 0_u64, raw_delta, AlignmentStatus::Bypassed)
            } else {
                active_count += 1;
                match config.alignment_mode {
                    AlignmentMode::ManualOffset { offset_samples } => {
                        let (kd, ad) = if offset_samples >= 0 {
                            (offset_samples as u64, 0_u64)
                        } else {
                            (0_u64, offset_samples.unsigned_abs())
                        };
                        let res = raw_delta.saturating_sub(offset_samples);
                        warnings.push(AlignmentWarning {
                            edge_id: edge_id.clone(),
                            kind: AlignmentWarningKind::ManualOverrideApplied,
                            detail: format!("已应用手动延迟偏移 {offset_samples} 采样"),
                            value_samples: offset_samples.unsigned_abs(),
                        });
                        (kd, ad, res, AlignmentStatus::ManualOverride)
                    }
                    AlignmentMode::StrictRejectOverflow => {
                        let abs_req = raw_delta.unsigned_abs();
                        if abs_req > config.max_compensation_samples {
                            return Err(SidechainAlignError::CompensationBudgetExceeded {
                                edge_id: edge_id.to_string(),
                                required_samples: abs_req,
                                max_samples: config.max_compensation_samples,
                            });
                        }
                        if raw_delta == 0 {
                            exact_count += 1;
                            (0, 0, 0, AlignmentStatus::AlignedExact)
                        } else if raw_delta > 0 {
                            key_delayed_count += 1;
                            (raw_delta as u64, 0, 0, AlignmentStatus::AlignedWithKeyDelay)
                        } else {
                            audio_delayed_count += 1;
                            (0, abs_req, 0, AlignmentStatus::AlignedWithAudioDelay)
                        }
                    }
                    AlignmentMode::AutoCompensate => {
                        let abs_req = raw_delta.unsigned_abs();
                        if raw_delta == 0 {
                            exact_count += 1;
                            (0, 0, 0, AlignmentStatus::AlignedExact)
                        } else if raw_delta > 0 {
                            let applied = abs_req.min(config.max_compensation_samples);
                            let res = raw_delta - applied as i64;
                            if res != 0 {
                                clamped_count += 1;
                                warnings.push(AlignmentWarning {
                                    edge_id: edge_id.clone(),
                                    kind: AlignmentWarningKind::BudgetClamped,
                                    detail: format!(
                                        "键控补偿受预算截断：需要 {abs_req} 采样，应用 {applied} 采样"
                                    ),
                                    value_samples: res.unsigned_abs(),
                                });
                                (applied, 0, res, AlignmentStatus::ClampedByBudget)
                            } else {
                                key_delayed_count += 1;
                                (applied, 0, 0, AlignmentStatus::AlignedWithKeyDelay)
                            }
                        } else {
                            let applied = abs_req.min(config.max_compensation_samples);
                            let res = raw_delta + applied as i64;
                            if res != 0 {
                                clamped_count += 1;
                                warnings.push(AlignmentWarning {
                                    edge_id: edge_id.clone(),
                                    kind: AlignmentWarningKind::BudgetClamped,
                                    detail: format!(
                                        "主音频补偿受预算截断：需要 {abs_req} 采样，应用 {applied} 采样"
                                    ),
                                    value_samples: res.unsigned_abs(),
                                });
                                (0, applied, res, AlignmentStatus::ClampedByBudget)
                            } else {
                                audio_delayed_count += 1;
                                (0, applied, 0, AlignmentStatus::AlignedWithAudioDelay)
                            }
                        }
                    }
                    AlignmentMode::Bypass => {
                        bypassed_count += 1;
                        (0, 0, raw_delta, AlignmentStatus::Bypassed)
                    }
                }
            };

            if status != AlignmentStatus::Bypassed
                && residual.unsigned_abs() > config.warn_threshold_samples
            {
                warnings.push(AlignmentWarning {
                    edge_id: edge_id.clone(),
                    kind: AlignmentWarningKind::ResidualSkewHigh,
                    detail: format!(
                        "剩余未对齐偏斜 {} 采样超过阈值 {} 采样",
                        residual, config.warn_threshold_samples
                    ),
                    value_samples: residual.unsigned_abs(),
                });
            }

            max_key_delay = max_key_delay.max(key_delay);
            max_audio_delay = max_audio_delay.max(audio_delay);
            if status != AlignmentStatus::Bypassed {
                max_abs_skew = max_abs_skew.max(residual.unsigned_abs());
            }
            total_warnings += warnings.len();

            sidechain_plans.insert(
                edge_id.clone(),
                SidechainEdgePlan {
                    edge_id: edge_id.clone(),
                    key_source: edge.key_source.clone(),
                    target_node: edge.target_node.clone(),
                    target_processor: edge.target_processor.clone(),
                    tap_point: edge.tap_point,
                    channel_policy: edge.channel_policy,
                    key_gain_linear: db_to_linear(edge.key_gain_db),
                    key_path_latency_samples: key_path_latency,
                    audio_arrival_latency_samples: audio_arrival,
                    detector_lookahead_samples: lookahead,
                    raw_delta_samples: raw_delta,
                    key_delay_samples: key_delay,
                    audio_delay_samples: audio_delay,
                    effective_residual_skew_samples: residual,
                    status,
                    warnings,
                },
            );
        }

        let total_graph_latency = node_latencies
            .values()
            .map(|item| item.output_latency_samples)
            .max()
            .unwrap_or(0);

        let mut fingerprint = fnv1a_init();
        fnv1a_u64(&mut fingerprint, u64::from(config.sample_rate_hz));
        fnv1a_byte(&mut fingerprint, config.alignment_mode.tag());
        fnv1a_bool(&mut fingerprint, config.allow_negative_key_advance);
        for node_id in &order {
            fnv1a_str(&mut fingerprint, node_id.as_str());
            if let Some(lat) = node_latencies.get(node_id) {
                fnv1a_u64(&mut fingerprint, lat.upstream_arrival_samples);
                fnv1a_u64(&mut fingerprint, lat.own_total_latency_samples);
                fnv1a_u64(&mut fingerprint, lat.output_latency_samples);
            }
        }
        for (edge_id, plan) in &sidechain_plans {
            fnv1a_str(&mut fingerprint, edge_id.as_str());
            fnv1a_byte(&mut fingerprint, plan.tap_point.tag());
            fnv1a_byte(&mut fingerprint, plan.channel_policy.tag());
            fnv1a_byte(&mut fingerprint, plan.status.tag());
            fnv1a_u64(&mut fingerprint, plan.key_path_latency_samples);
            fnv1a_u64(&mut fingerprint, plan.audio_arrival_latency_samples);
            fnv1a_u64(&mut fingerprint, plan.detector_lookahead_samples);
            fnv1a_i64(&mut fingerprint, plan.raw_delta_samples);
            fnv1a_u64(&mut fingerprint, plan.key_delay_samples);
            fnv1a_u64(&mut fingerprint, plan.audio_delay_samples);
            fnv1a_i64(&mut fingerprint, plan.effective_residual_skew_samples);
        }

        let summary = AlignmentSummary {
            total_nodes: self.nodes.len(),
            total_sidechain_edges: self.sidechain_edges.len(),
            active_sidechain_edges: active_count,
            exact_aligned_count: exact_count,
            key_delayed_count,
            audio_delayed_count,
            clamped_count,
            bypassed_count,
            max_key_delay_samples: max_key_delay,
            max_audio_delay_samples: max_audio_delay,
            max_abs_residual_skew_samples: max_abs_skew,
            total_warning_count: total_warnings,
            total_graph_latency_samples: total_graph_latency,
        };

        Ok(AlignmentPlan {
            sample_rate_hz: config.sample_rate_hz,
            topological_order: order,
            node_latencies,
            sidechain_plans,
            summary,
            fingerprint,
        })
    }
}

fn dfs_cycle(
    node: &BusNodeId,
    adj: &BTreeMap<BusNodeId, BTreeSet<BusNodeId>>,
    visiting: &mut BTreeSet<BusNodeId>,
    visited: &mut BTreeSet<BusNodeId>,
    stack: &mut Vec<BusNodeId>,
) -> Option<Vec<String>> {
    visiting.insert(node.clone());
    stack.push(node.clone());
    if let Some(neighbors) = adj.get(node) {
        for next in neighbors {
            if visiting.contains(next) {
                let start_idx = stack.iter().position(|item| item == next).unwrap_or(0);
                let mut cycle: Vec<String> =
                    stack[start_idx..].iter().map(ToString::to_string).collect();
                cycle.push(next.to_string());
                return Some(cycle);
            }
            if !visited.contains(next)
                && let Some(cycle) = dfs_cycle(next, adj, visiting, visited, stack)
            {
                return Some(cycle);
            }
        }
    }
    stack.pop();
    visiting.remove(node);
    visited.insert(node.clone());
    None
}

#[derive(Clone, Debug)]
pub struct SampleDelayLine {
    buffer: Vec<f32>,
    write_pos: usize,
    delay_samples: usize,
    sanitized_count: u64,
}

impl SampleDelayLine {
    pub fn new(capacity_samples: usize) -> Self {
        let alloc_len = capacity_samples.max(1);
        Self {
            buffer: vec![0.0; alloc_len],
            write_pos: 0,
            delay_samples: 0,
            sanitized_count: 0,
        }
    }

    pub fn capacity_samples(&self) -> usize {
        self.buffer.len()
    }

    pub fn delay_samples(&self) -> usize {
        self.delay_samples
    }

    pub fn sanitized_count(&self) -> u64 {
        self.sanitized_count
    }

    pub fn set_delay(&mut self, delay_samples: usize) -> Result<(), SidechainAlignError> {
        if delay_samples >= self.buffer.len() {
            return Err(SidechainAlignError::DelayExceedsCapacity {
                delay_samples,
                capacity_samples: self.buffer.len().saturating_sub(1),
            });
        }
        self.delay_samples = delay_samples;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write_pos = 0;
        self.sanitized_count = 0;
    }

    pub fn process_sample(&mut self, input: f32) -> f32 {
        let clean = if input.is_finite() {
            input
        } else {
            self.sanitized_count = self.sanitized_count.saturating_add(1);
            0.0
        };
        let len = self.buffer.len();
        self.buffer[self.write_pos] = clean;
        let read_pos = (self.write_pos + len - self.delay_samples) % len;
        let out = self.buffer[read_pos];
        self.write_pos = (self.write_pos + 1) % len;
        out
    }

    pub fn process_block(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<(), SidechainAlignError> {
        if input.len() != output.len() {
            return Err(SidechainAlignError::BufferLengthMismatch {
                expected: input.len(),
                actual: output.len(),
                context: "延迟线块处理".to_string(),
            });
        }
        for (src, dst) in input.iter().zip(output.iter_mut()) {
            *dst = self.process_sample(*src);
        }
        Ok(())
    }
}

#[derive(Clone, Debug)]
pub struct SidechainKeyAligner {
    audio_delay_l: SampleDelayLine,
    audio_delay_r: SampleDelayLine,
    key_delay_l: SampleDelayLine,
    key_delay_r: SampleDelayLine,
    channel_policy: SidechainChannelPolicy,
    key_gain_linear: f32,
}

impl SidechainKeyAligner {
    pub fn from_plan(plan: &SidechainEdgePlan) -> Result<Self, SidechainAlignError> {
        let audio_cap = usize::try_from(plan.audio_delay_samples)
            .map_err(|_| SidechainAlignError::LatencyOverflow {
                context: "主音频延迟线容量".to_string(),
            })?
            .checked_add(1)
            .ok_or_else(|| SidechainAlignError::LatencyOverflow {
                context: "主音频延迟线容量".to_string(),
            })?;
        let key_cap = usize::try_from(plan.key_delay_samples)
            .map_err(|_| SidechainAlignError::LatencyOverflow {
                context: "侧链键控延迟线容量".to_string(),
            })?
            .checked_add(1)
            .ok_or_else(|| SidechainAlignError::LatencyOverflow {
                context: "侧链键控延迟线容量".to_string(),
            })?;
        let mut audio_delay_l = SampleDelayLine::new(audio_cap);
        let mut audio_delay_r = SampleDelayLine::new(audio_cap);
        let mut key_delay_l = SampleDelayLine::new(key_cap);
        let mut key_delay_r = SampleDelayLine::new(key_cap);
        audio_delay_l.set_delay(plan.audio_delay_samples as usize)?;
        audio_delay_r.set_delay(plan.audio_delay_samples as usize)?;
        key_delay_l.set_delay(plan.key_delay_samples as usize)?;
        key_delay_r.set_delay(plan.key_delay_samples as usize)?;
        Ok(Self {
            audio_delay_l,
            audio_delay_r,
            key_delay_l,
            key_delay_r,
            channel_policy: plan.channel_policy,
            key_gain_linear: plan.key_gain_linear as f32,
        })
    }

    pub fn sanitized_count(&self) -> u64 {
        self.audio_delay_l.sanitized_count()
            + self.audio_delay_r.sanitized_count()
            + self.key_delay_l.sanitized_count()
            + self.key_delay_r.sanitized_count()
    }

    pub fn reset(&mut self) {
        self.audio_delay_l.reset();
        self.audio_delay_r.reset();
        self.key_delay_l.reset();
        self.key_delay_r.reset();
    }

    pub fn process_stereo_block(
        &mut self,
        audio_in_l: &[f32],
        audio_in_r: &[f32],
        key_in_l: &[f32],
        key_in_r: &[f32],
        audio_out_l: &mut [f32],
        audio_out_r: &mut [f32],
        key_out_l: &mut [f32],
        key_out_r: &mut [f32],
    ) -> Result<(), SidechainAlignError> {
        let len = audio_in_l.len();
        if audio_in_r.len() != len {
            return Err(SidechainAlignError::BufferLengthMismatch {
                expected: len,
                actual: audio_in_r.len(),
                context: "主音频右声道输入".to_string(),
            });
        }
        if key_in_l.len() != len || key_in_r.len() != len {
            return Err(SidechainAlignError::BufferLengthMismatch {
                expected: len,
                actual: key_in_l.len().max(key_in_r.len()),
                context: "侧链键控输入".to_string(),
            });
        }
        if audio_out_l.len() != len
            || audio_out_r.len() != len
            || key_out_l.len() != len
            || key_out_r.len() != len
        {
            return Err(SidechainAlignError::BufferLengthMismatch {
                expected: len,
                actual: audio_out_l
                    .len()
                    .min(audio_out_r.len())
                    .min(key_out_l.len())
                    .min(key_out_r.len()),
                context: "侧链对齐输出".to_string(),
            });
        }
        for i in 0..len {
            audio_out_l[i] = self.audio_delay_l.process_sample(audio_in_l[i]);
            audio_out_r[i] = self.audio_delay_r.process_sample(audio_in_r[i]);
            let (raw_kl, raw_kr) = match self.channel_policy {
                SidechainChannelPolicy::StereoLinked => (key_in_l[i], key_in_r[i]),
                SidechainChannelPolicy::MonoSum => {
                    let mono = 0.5 * (key_in_l[i] + key_in_r[i]);
                    (mono, mono)
                }
                SidechainChannelPolicy::LeftOnly => (key_in_l[i], key_in_l[i]),
                SidechainChannelPolicy::RightOnly => (key_in_r[i], key_in_r[i]),
                SidechainChannelPolicy::MidOnly => {
                    let mid = 0.5 * (key_in_l[i] + key_in_r[i]);
                    (mid, mid)
                }
                SidechainChannelPolicy::SideOnly => {
                    let side = 0.5 * (key_in_l[i] - key_in_r[i]);
                    (side, side)
                }
            };
            key_out_l[i] = self
                .key_delay_l
                .process_sample(raw_kl * self.key_gain_linear);
            key_out_r[i] = self
                .key_delay_r
                .process_sample(raw_kr * self.key_gain_linear);
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImpulseAlignmentReport {
    pub audio_peak_index: usize,
    pub key_peak_index: usize,
    pub measured_delta_samples: i64,
    pub is_exact_aligned: bool,
}

pub fn verify_impulse_alignment(
    plan: &SidechainEdgePlan,
    frame_count: usize,
    impulse_index: usize,
) -> Result<ImpulseAlignmentReport, SidechainAlignError> {
    if impulse_index >= frame_count {
        return Err(SidechainAlignError::InvalidImpulsePosition {
            position: impulse_index,
            length: frame_count,
        });
    }
    let mut audio_in = vec![0.0_f32; frame_count];
    let mut key_in = vec![0.0_f32; frame_count];
    let audio_pos = impulse_index
        .checked_add(plan.audio_arrival_latency_samples as usize)
        .and_then(|v| v.checked_add(plan.detector_lookahead_samples as usize))
        .ok_or_else(|| SidechainAlignError::LatencyOverflow {
            context: "脉冲校验主音频起点".to_string(),
        })?;
    let key_pos = impulse_index
        .checked_add(plan.key_path_latency_samples as usize)
        .ok_or_else(|| SidechainAlignError::LatencyOverflow {
            context: "脉冲校验键控起点".to_string(),
        })?;
    if audio_pos >= frame_count || key_pos >= frame_count {
        return Err(SidechainAlignError::InvalidImpulsePosition {
            position: audio_pos.max(key_pos),
            length: frame_count,
        });
    }
    audio_in[audio_pos] = 1.0;
    key_in[key_pos] = 1.0;

    let mut aligner = SidechainKeyAligner::from_plan(plan)?;
    let mut audio_out_l = vec![0.0_f32; frame_count];
    let mut audio_out_r = vec![0.0_f32; frame_count];
    let mut key_out_l = vec![0.0_f32; frame_count];
    let mut key_out_r = vec![0.0_f32; frame_count];
    aligner.process_stereo_block(
        &audio_in,
        &audio_in,
        &key_in,
        &key_in,
        &mut audio_out_l,
        &mut audio_out_r,
        &mut key_out_l,
        &mut key_out_r,
    )?;

    let audio_peak_index =
        find_peak_index(&audio_out_l).ok_or_else(|| SidechainAlignError::MissingImpulsePeak {
            path: "主音频路径".to_string(),
        })?;
    let key_peak_index =
        find_peak_index(&key_out_l).ok_or_else(|| SidechainAlignError::MissingImpulsePeak {
            path: "侧链键控路径".to_string(),
        })?;
    let measured_delta_samples = audio_peak_index as i64 - key_peak_index as i64;
    Ok(ImpulseAlignmentReport {
        audio_peak_index,
        key_peak_index,
        measured_delta_samples,
        is_exact_aligned: measured_delta_samples == 0,
    })
}

fn find_peak_index(samples: &[f32]) -> Option<usize> {
    let mut best_idx = None;
    let mut best_abs = 0.0_f32;
    for (idx, val) in samples.iter().enumerate() {
        let mag = val.abs();
        if mag > best_abs {
            best_abs = mag;
            best_idx = Some(idx);
        }
    }
    best_idx
}

#[cfg(test)]
mod tests;

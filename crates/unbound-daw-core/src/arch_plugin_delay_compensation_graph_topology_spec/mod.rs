use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const BYTES_PER_F32_SAMPLE: u64 = 4;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 768_000;
const MIN_BLOCK_SIZE: u32 = 16;
const MAX_BLOCK_SIZE: u32 = 16_384;
const DEFAULT_MAX_NODE_LATENCY: u64 = 192_000;
const DEFAULT_MAX_PATH_LATENCY: u64 = 768_000;
const DEFAULT_MAX_DELAY_LINE: u64 = 768_000;
const DEFAULT_LIVE_BUDGET: u64 = 256;
const DEFAULT_XFADE_MIN: u64 = 64;
const DEFAULT_XFADE_MAX: u64 = 2_048;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

pub type PdcResult<T> = Result<T, PdcError>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PdcError {
    InvalidSampleRate(u32),
    InvalidBlockSize(u32),
    InvalidPolicyLimit(&'static str, u64),
    DuplicateNode(NodeId),
    DuplicatePort(PortId),
    DuplicateEdge(EdgeId),
    UnknownNode(NodeId),
    UnknownPort(NodeId, PortId),
    UnknownEdge(EdgeId),
    InvalidPortDirection(NodeId, PortId, PortDirection, PortDirection),
    IncompatiblePortKind(PortId, PortKind, PortId, PortKind),
    EdgeKindMismatch(EdgeId, EdgeKind, PortKind),
    SelfLoopDetected(NodeId, EdgeId),
    CycleDetected(Vec<NodeId>, Vec<EdgeId>),
    NodeLatencyExceeded(NodeId, u64, u64),
    PathLatencyExceeded(NodeId, u64, u64),
    DelayLineLimitExceeded(EdgeId, u64, u64),
    ArithmeticOverflow(String),
    InvalidChannelCount(PortId, u16),
    InvalidOversamplingFactor(NodeId, u32),
    InvalidDryWetMix(NodeId, u16),
    MissingMasterSink,
    InvalidMasterSink(NodeId),
    MultipleSidechainKeys(NodeId, usize),
    SidechainMissingMain(NodeId),
    EmptyGraph,
    InvalidPlanState(String),
    IncompatibleTransitionPlans(String),
}

impl fmt::Display for PdcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate(r) => write!(
                f,
                "采样率 {r} Hz 超出有效范围 ({MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ})"
            ),
            Self::InvalidBlockSize(b) => write!(
                f,
                "缓冲区大小 {b} 超出有效范围 ({MIN_BLOCK_SIZE}..={MAX_BLOCK_SIZE})"
            ),
            Self::InvalidPolicyLimit(k, v) => write!(f, "策略限制字段 {k} 的数值 {v} 无效"),
            Self::DuplicateNode(n) => write!(f, "节点编号 {} 重复定义", n.0),
            Self::DuplicatePort(p) => write!(f, "端口编号 {} 重复定义", p.0),
            Self::DuplicateEdge(e) => write!(f, "连线编号 {} 重复定义", e.0),
            Self::UnknownNode(n) => write!(f, "未找到节点编号 {}", n.0),
            Self::UnknownPort(n, p) => write!(f, "节点 {} 下未找到端口编号 {}", n.0, p.0),
            Self::UnknownEdge(e) => write!(f, "未找到连线编号 {}", e.0),
            Self::InvalidPortDirection(n, p, exp, act) => write!(
                f,
                "节点 {} 端口 {} 方向不匹配，期望 {}，实际为 {}",
                n.0,
                p.0,
                exp.label_zh(),
                act.label_zh()
            ),
            Self::IncompatiblePortKind(fp, fk, tp, tk) => write!(
                f,
                "源端口 {} ({}) 与目标端口 {} ({}) 类型不兼容",
                fp.0,
                fk.label_zh(),
                tp.0,
                tk.label_zh()
            ),
            Self::EdgeKindMismatch(e, ek, pk) => write!(
                f,
                "连线 {} 类型 ({}) 与端口类型 ({}) 不一致",
                e.0,
                ek.label_zh(),
                pk.label_zh()
            ),
            Self::SelfLoopDetected(n, e) => write!(f, "检测到节点 {} 上的自环连线 {}", n.0, e.0),
            Self::CycleDetected(ns, es) => write!(
                f,
                "检测到信号图环路，涉及节点 {:?}，连线 {:?}",
                ns.iter().map(|x| x.0).collect::<Vec<_>>(),
                es.iter().map(|x| x.0).collect::<Vec<_>>()
            ),
            Self::NodeLatencyExceeded(n, l, lim) => {
                write!(f, "节点 {} 延迟 {l} 采样超出上限 {lim}", n.0)
            }
            Self::PathLatencyExceeded(n, l, lim) => {
                write!(f, "到达节点 {} 的路径总延迟 {l} 采样超出上限 {lim}", n.0)
            }
            Self::DelayLineLimitExceeded(e, d, lim) => {
                write!(f, "连线 {} 补偿延迟线长度 {d} 采样超出上限 {lim}", e.0)
            }
            Self::ArithmeticOverflow(ctx) => write!(f, "延迟计算发生整数溢出：{ctx}"),
            Self::InvalidChannelCount(p, c) => write!(f, "端口 {} 的声道数 {c} 无效", p.0),
            Self::InvalidOversamplingFactor(n, k) => {
                write!(f, "节点 {} 的过采样倍率 {k} 无效", n.0)
            }
            Self::InvalidDryWetMix(n, w) => {
                write!(f, "节点 {} 的干湿比万分位值 {w} 超出范围 (0..=10000)", n.0)
            }
            Self::MissingMasterSink => write!(f, "严格模式下缺少主输出汇聚节点"),
            Self::InvalidMasterSink(n) => write!(f, "主输出节点 {} 不能存在外发音频连线", n.0),
            Self::MultipleSidechainKeys(n, c) => {
                write!(f, "侧链处理器节点 {} 存在 {c} 条冲突侧链键输入", n.0)
            }
            Self::SidechainMissingMain(n) => write!(f, "侧链处理器节点 {} 缺少主音频输入连线", n.0),
            Self::EmptyGraph => write!(f, "插件延迟补偿图为空，无法执行拓扑求解"),
            Self::InvalidPlanState(r) => write!(f, "求解方案状态无效：{r}"),
            Self::IncompatibleTransitionPlans(r) => {
                write!(f, "新旧延迟补偿方案不兼容，无法生成过渡计划：{r}")
            }
        }
    }
}

impl Error for PdcError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId(pub u64);
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PortId(pub u64);
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EdgeId(pub u64);
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DomainId(pub u64);
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BusGroupId(pub u64);
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DelayLineId(pub u64);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Samples(pub u64);

impl Samples {
    pub fn zero() -> Self {
        Self(0)
    }
    pub fn checked_add(self, rhs: Self, ctx: &str) -> PdcResult<Self> {
        self.0
            .checked_add(rhs.0)
            .map(Self)
            .ok_or_else(|| PdcError::ArithmeticOverflow(ctx.to_string()))
    }
    pub fn checked_sub(self, rhs: Self, ctx: &str) -> PdcResult<Self> {
        self.0
            .checked_sub(rhs.0)
            .map(Self)
            .ok_or_else(|| PdcError::ArithmeticOverflow(ctx.to_string()))
    }
    pub fn saturating_add(self, rhs: Self) -> Self {
        Self(self.0.saturating_add(rhs.0))
    }
    pub fn saturating_sub(self, rhs: Self) -> Self {
        Self(self.0.saturating_sub(rhs.0))
    }
    pub fn to_ms(self, sr: SampleRateHz) -> f64 {
        if sr.0 == 0 {
            0.0
        } else {
            (self.0 as f64) * 1000.0 / (sr.0 as f64)
        }
    }
    pub fn from_ms_ceil(ms: f64, sr: SampleRateHz) -> PdcResult<Self> {
        sr.validate()?;
        if !ms.is_finite() || ms < 0.0 {
            return Err(PdcError::ArithmeticOverflow(
                "毫秒转换采样值参数无效".to_string(),
            ));
        }
        let raw = (ms * (sr.0 as f64) / 1000.0).ceil();
        if raw > (u64::MAX as f64) {
            return Err(PdcError::ArithmeticOverflow(
                "毫秒转换采样值溢出".to_string(),
            ));
        }
        Ok(Self(raw as u64))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SampleRateHz(pub u32);
impl SampleRateHz {
    pub fn new(hz: u32) -> PdcResult<Self> {
        let r = Self(hz);
        r.validate()?;
        Ok(r)
    }
    pub fn validate(self) -> PdcResult<()> {
        if (MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.0) {
            Ok(())
        } else {
            Err(PdcError::InvalidSampleRate(self.0))
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BlockSize(pub u32);
impl BlockSize {
    pub fn new(bs: u32) -> PdcResult<Self> {
        let b = Self(bs);
        b.validate()?;
        Ok(b)
    }
    pub fn validate(self) -> PdcResult<()> {
        if (MIN_BLOCK_SIZE..=MAX_BLOCK_SIZE).contains(&self.0) {
            Ok(())
        } else {
            Err(PdcError::InvalidBlockSize(self.0))
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PortDirection {
    Input,
    Output,
}
impl PortDirection {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Input => "输入",
            Self::Output => "输出",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PortKind {
    MainAudio,
    SidechainAudio,
    AuxSendAudio,
    MidiEvent,
    ControlRate,
}
impl PortKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MainAudio => "主音频",
            Self::SidechainAudio => "侧链音频",
            Self::AuxSendAudio => "辅助发送音频",
            Self::MidiEvent => "MIDI 事件",
            Self::ControlRate => "控制信号",
        }
    }
    pub fn is_audio(self) -> bool {
        matches!(
            self,
            Self::MainAudio | Self::SidechainAudio | Self::AuxSendAudio
        )
    }
    pub fn is_compatible_with(self, target: Self) -> bool {
        self == target || (self.is_audio() && target.is_audio())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EdgeKind {
    MainSignal,
    SidechainKey,
    ParallelSend,
    MonitorTap,
    FeedbackBreak,
    MidiSchedule,
    ControlAutomation,
}
impl EdgeKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MainSignal => "主信号路径",
            Self::SidechainKey => "侧链键控路径",
            Self::ParallelSend => "并行发送路径",
            Self::MonitorTap => "监听抽头路径",
            Self::FeedbackBreak => "反馈断开路径",
            Self::MidiSchedule => "MIDI 预读调度路径",
            Self::ControlAutomation => "自动化控制路径",
        }
    }
    pub fn is_audio_signal(self) -> bool {
        matches!(
            self,
            Self::MainSignal | Self::SidechainKey | Self::ParallelSend | Self::MonitorTap
        )
    }
    pub fn participates_in_dag(self) -> bool {
        self != Self::FeedbackBreak
    }
    pub fn compatible_with_source(self, kind: PortKind) -> bool {
        match self {
            Self::MidiSchedule => kind == PortKind::MidiEvent,
            Self::ControlAutomation => kind == PortKind::ControlRate,
            _ => kind.is_audio(),
        }
    }
    pub fn compatible_with_target(self, kind: PortKind) -> bool {
        match self {
            Self::SidechainKey => kind == PortKind::SidechainAudio,
            Self::MidiSchedule => kind == PortKind::MidiEvent,
            Self::ControlAutomation => kind == PortKind::ControlRate,
            _ => kind == PortKind::MainAudio || kind == PortKind::AuxSendAudio,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NodeKind {
    TrackSource,
    Instrument,
    InsertPlugin,
    SidechainProcessor,
    BusMixer,
    AuxReturn,
    MasterSink,
    HardwareInsert,
    ExternalOutput,
}
impl NodeKind {
    pub fn is_sink_kind(self) -> bool {
        matches!(self, Self::MasterSink | Self::ExternalOutput)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CompensationMode {
    FullDagAligned,
    LiveLowLatency,
    SidechainStrict,
    Disabled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LiveBypassStrategy {
    StrictAlign,
    SkipHighLatencyInserts,
    ConstrainToBudget,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DelayLineKind {
    EdgeAlignment,
    SidechainKeyAlign,
    OutputMonitorAlign,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SidechainDelayTarget {
    None,
    MainInput,
    SidechainInput,
    BothAdjusted,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LookaheadSpec {
    pub lookahead_samples: Samples,
    pub algorithmic_samples: Samples,
    pub linear_phase_tail_samples: Samples,
    pub oversampling_factor: u32,
}
impl Default for LookaheadSpec {
    fn default() -> Self {
        Self {
            lookahead_samples: Samples::zero(),
            algorithmic_samples: Samples::zero(),
            linear_phase_tail_samples: Samples::zero(),
            oversampling_factor: 1,
        }
    }
}
impl LookaheadSpec {
    pub fn validate(&self, node_id: NodeId) -> PdcResult<()> {
        if self.oversampling_factor == 0
            || self.oversampling_factor > 32
            || !self.oversampling_factor.is_power_of_two()
        {
            return Err(PdcError::InvalidOversamplingFactor(
                node_id,
                self.oversampling_factor,
            ));
        }
        Ok(())
    }
    pub fn total_internal_samples(&self, node_id: NodeId) -> PdcResult<Samples> {
        self.validate(node_id)?;
        let scaled = self
            .algorithmic_samples
            .0
            .checked_mul(u64::from(self.oversampling_factor))
            .ok_or_else(|| {
                PdcError::ArithmeticOverflow(format!("节点 {} 过采样延迟溢出", node_id.0))
            })?;
        Samples(scaled)
            .checked_add(
                self.lookahead_samples,
                &format!("节点 {} 预读延迟溢出", node_id.0),
            )?
            .checked_add(
                self.linear_phase_tail_samples,
                &format!("节点 {} 线性相位尾部溢出", node_id.0),
            )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DryWetMixSpec {
    pub enabled: bool,
    pub wet_ratio_bps: u16,
    pub internal_dry_aligned: bool,
}
impl Default for DryWetMixSpec {
    fn default() -> Self {
        Self {
            enabled: false,
            wet_ratio_bps: 10_000,
            internal_dry_aligned: true,
        }
    }
}
impl DryWetMixSpec {
    pub fn validate(&self, node_id: NodeId) -> PdcResult<()> {
        if self.wet_ratio_bps > 10_000 {
            return Err(PdcError::InvalidDryWetMix(node_id, self.wet_ratio_bps));
        }
        Ok(())
    }
    pub fn needs_internal_dry_delay(&self) -> bool {
        self.enabled && self.wet_ratio_bps < 10_000 && !self.internal_dry_aligned
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NodeLatencySpec {
    pub reported_latency: Samples,
    pub lookahead: LookaheadSpec,
    pub hardware_roundtrip: Samples,
    pub bypassed: bool,
    pub bypass_preserves_latency: bool,
    pub dry_wet: DryWetMixSpec,
    pub live_exempt: bool,
}
impl Default for NodeLatencySpec {
    fn default() -> Self {
        Self {
            reported_latency: Samples::zero(),
            lookahead: LookaheadSpec::default(),
            hardware_roundtrip: Samples::zero(),
            bypassed: false,
            bypass_preserves_latency: true,
            dry_wet: DryWetMixSpec::default(),
            live_exempt: false,
        }
    }
}
impl NodeLatencySpec {
    pub fn with_reported(samples: u64) -> Self {
        Self {
            reported_latency: Samples(samples),
            ..Self::default()
        }
    }
    pub fn compute_raw_latency(&self, node_id: NodeId) -> PdcResult<Samples> {
        self.lookahead.validate(node_id)?;
        self.dry_wet.validate(node_id)?;
        let internal = self.lookahead.total_internal_samples(node_id)?;
        self.reported_latency.max(internal).checked_add(
            self.hardware_roundtrip,
            &format!("节点 {} 硬件往返延迟溢出", node_id.0),
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PortSpec {
    pub id: PortId,
    pub owner_node: NodeId,
    pub direction: PortDirection,
    pub kind: PortKind,
    pub channels: u16,
    pub name: String,
}
impl PortSpec {
    pub fn new(
        id: PortId,
        owner_node: NodeId,
        direction: PortDirection,
        kind: PortKind,
        channels: u16,
        name: &str,
    ) -> Self {
        Self {
            id,
            owner_node,
            direction,
            kind,
            channels,
            name: name.to_string(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NodeSpec {
    pub id: NodeId,
    pub name: String,
    pub kind: NodeKind,
    pub domain_id: DomainId,
    pub bus_group_id: Option<BusGroupId>,
    pub latency: NodeLatencySpec,
    pub ports: BTreeMap<PortId, PortSpec>,
    pub enabled: bool,
}
impl NodeSpec {
    pub fn new(id: NodeId, name: &str, kind: NodeKind, domain_id: DomainId) -> Self {
        Self {
            id,
            name: name.to_string(),
            kind,
            domain_id,
            bus_group_id: None,
            latency: NodeLatencySpec::default(),
            ports: BTreeMap::new(),
            enabled: true,
        }
    }
    pub fn add_port(&mut self, mut port: PortSpec) -> PdcResult<()> {
        if port.channels == 0 || port.channels > 64 {
            return Err(PdcError::InvalidChannelCount(port.id, port.channels));
        }
        if self.ports.contains_key(&port.id) {
            return Err(PdcError::DuplicatePort(port.id));
        }
        port.owner_node = self.id;
        self.ports.insert(port.id, port);
        Ok(())
    }
    pub fn with_latency(mut self, latency: NodeLatencySpec) -> Self {
        self.latency = latency;
        self
    }
    pub fn with_bus_group(mut self, group_id: BusGroupId) -> Self {
        self.bus_group_id = Some(group_id);
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EdgeSpec {
    pub id: EdgeId,
    pub from_node: NodeId,
    pub from_port: PortId,
    pub to_node: NodeId,
    pub to_port: PortId,
    pub kind: EdgeKind,
    pub compensation_enabled: bool,
    pub manual_trim_samples: Samples,
}
impl EdgeSpec {
    pub fn new(
        id: EdgeId,
        from_node: NodeId,
        from_port: PortId,
        to_node: NodeId,
        to_port: PortId,
        kind: EdgeKind,
    ) -> Self {
        Self {
            id,
            from_node,
            from_port,
            to_node,
            to_port,
            kind,
            compensation_enabled: true,
            manual_trim_samples: Samples::zero(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PdcPolicy {
    pub mode: CompensationMode,
    pub live_strategy: LiveBypassStrategy,
    pub max_node_latency_samples: Samples,
    pub max_total_path_latency_samples: Samples,
    pub max_delay_line_samples: Samples,
    pub live_budget_samples: Samples,
    pub auto_align_sidechain_keys: bool,
    pub auto_align_parallel_sends: bool,
    pub auto_align_dry_wet_internal_paths: bool,
    pub require_master_sink: bool,
    pub crossfade_min_samples: Samples,
    pub crossfade_max_samples: Samples,
    pub allow_feedback_break_edges: bool,
}
impl Default for PdcPolicy {
    fn default() -> Self {
        Self {
            mode: CompensationMode::FullDagAligned,
            live_strategy: LiveBypassStrategy::SkipHighLatencyInserts,
            max_node_latency_samples: Samples(DEFAULT_MAX_NODE_LATENCY),
            max_total_path_latency_samples: Samples(DEFAULT_MAX_PATH_LATENCY),
            max_delay_line_samples: Samples(DEFAULT_MAX_DELAY_LINE),
            live_budget_samples: Samples(DEFAULT_LIVE_BUDGET),
            auto_align_sidechain_keys: true,
            auto_align_parallel_sends: true,
            auto_align_dry_wet_internal_paths: true,
            require_master_sink: false,
            crossfade_min_samples: Samples(DEFAULT_XFADE_MIN),
            crossfade_max_samples: Samples(DEFAULT_XFADE_MAX),
            allow_feedback_break_edges: true,
        }
    }
}
impl PdcPolicy {
    pub fn validate(&self) -> PdcResult<()> {
        if self.max_node_latency_samples.0 == 0 {
            return Err(PdcError::InvalidPolicyLimit("max_node_latency_samples", 0));
        }
        if self.max_total_path_latency_samples.0 < self.max_node_latency_samples.0 {
            return Err(PdcError::InvalidPolicyLimit(
                "max_total_path_latency_samples",
                self.max_total_path_latency_samples.0,
            ));
        }
        if self.max_delay_line_samples.0 == 0 {
            return Err(PdcError::InvalidPolicyLimit("max_delay_line_samples", 0));
        }
        if self.crossfade_max_samples.0 < self.crossfade_min_samples.0 {
            return Err(PdcError::InvalidPolicyLimit(
                "crossfade_max_samples",
                self.crossfade_max_samples.0,
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PdcWarning {
    FeedbackBreakSkipped(EdgeId, NodeId, NodeId),
    LiveInsertSkipped(NodeId, Samples),
    DryWetInternalAlignmentRecommended(NodeId, Samples),
    SidechainCompensationDisabled(NodeId, EdgeId, i64),
    IsolatedNode(NodeId),
    CompensationDisabledGlobal,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TopologyOrder {
    pub ordered_nodes: Vec<NodeId>,
    pub depth_by_node: BTreeMap<NodeId, usize>,
    pub max_depth: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GraphMetrics {
    pub node_count: usize,
    pub active_node_count: usize,
    pub edge_count: usize,
    pub dag_edge_count: usize,
    pub feedback_break_count: usize,
    pub source_count: usize,
    pub sink_count: usize,
    pub sidechain_edge_count: usize,
    pub parallel_send_count: usize,
    pub midi_edge_count: usize,
    pub control_edge_count: usize,
    pub max_fan_out: usize,
    pub max_fan_in: usize,
    pub max_depth: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NodeTiming {
    pub node_id: NodeId,
    pub effective_node_latency: Samples,
    pub earliest_arrival_samples: Samples,
    pub output_departure_samples: Samples,
    pub main_arrival_samples: Option<Samples>,
    pub sidechain_arrival_samples: Option<Samples>,
    pub sidechain_skew_before: i64,
    pub parallel_skew_before: Samples,
    pub depth: usize,
    pub live_skipped: bool,
    pub dry_wet_internal_delay: Samples,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EdgeCompensation {
    pub edge_id: EdgeId,
    pub edge_kind: EdgeKind,
    pub from_node: NodeId,
    pub to_node: NodeId,
    pub upstream_departure: Samples,
    pub target_arrival: Samples,
    pub manual_trim_samples: Samples,
    pub required_delay_samples: Samples,
    pub delay_line_id: Option<DelayLineId>,
    pub compensation_applied: bool,
    pub skew_residual_samples: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SidechainAlignmentRecord {
    pub processor_node: NodeId,
    pub main_edge_id: EdgeId,
    pub sidechain_edge_id: EdgeId,
    pub main_arrival_before: Samples,
    pub sidechain_arrival_before: Samples,
    pub delta_samples: i64,
    pub delayed_side: SidechainDelayTarget,
    pub compensated_samples: Samples,
    pub residual_after: i64,
    pub is_aligned: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DelayLineAllocation {
    pub id: DelayLineId,
    pub edge_id: EdgeId,
    pub kind: DelayLineKind,
    pub length_samples: Samples,
    pub channel_count: u16,
    pub estimated_bytes: u64,
    pub owner_node: NodeId,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MidiControlAlignment {
    pub edge_id: EdgeId,
    pub node_id: NodeId,
    pub edge_kind: EdgeKind,
    pub advance_samples: Samples,
    pub audio_target_arrival: Samples,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BusGroupAlignment {
    pub bus_group_id: BusGroupId,
    pub member_nodes: Vec<NodeId>,
    pub max_group_departure: Samples,
    pub member_pads: BTreeMap<NodeId, Samples>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MasterAlignmentReport {
    pub master_node: NodeId,
    pub total_graph_latency: Samples,
    pub total_graph_latency_ms: f64,
    pub critical_path_nodes: Vec<NodeId>,
    pub critical_path_edges: Vec<EdgeId>,
    pub all_inputs_aligned: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PdcSolvePlan {
    pub sample_rate: SampleRateHz,
    pub block_size: BlockSize,
    pub mode: CompensationMode,
    pub topology: TopologyOrder,
    pub metrics: GraphMetrics,
    pub node_timings: BTreeMap<NodeId, NodeTiming>,
    pub edge_compensations: BTreeMap<EdgeId, EdgeCompensation>,
    pub sidechain_alignments: Vec<SidechainAlignmentRecord>,
    pub delay_lines: BTreeMap<DelayLineId, DelayLineAllocation>,
    pub midi_alignments: Vec<MidiControlAlignment>,
    pub bus_alignments: BTreeMap<BusGroupId, BusGroupAlignment>,
    pub master_reports: Vec<MasterAlignmentReport>,
    pub total_memory_bytes: u64,
    pub total_delay_samples: u64,
    pub max_graph_latency: Samples,
    pub warnings: Vec<PdcWarning>,
    pub plan_fingerprint: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanVerificationReport {
    pub is_valid: bool,
    pub checked_nodes: usize,
    pub checked_edges: usize,
    pub checked_sidechain_pairs: usize,
    pub checked_delay_lines: usize,
    pub violations: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DelayLineDiffKind {
    Added,
    Removed,
    Resized,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DelayLineDiffEntry {
    pub edge_id: EdgeId,
    pub kind: DelayLineDiffKind,
    pub old_samples: Samples,
    pub new_samples: Samples,
    pub delta_signed: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TransitionPlan {
    pub old_fingerprint: u64,
    pub new_fingerprint: u64,
    pub changed_edges: Vec<DelayLineDiffEntry>,
    pub shifted_nodes: BTreeMap<NodeId, (Samples, Samples)>,
    pub max_delay_jump_samples: Samples,
    pub max_delay_jump_ms: f64,
    pub recommended_crossfade_samples: Samples,
    pub requires_crossfade_epoch: bool,
    pub atomic_swap_safe: bool,
}

#[derive(Clone, Debug)]
pub struct PdcGraph {
    sample_rate: SampleRateHz,
    block_size: BlockSize,
    policy: PdcPolicy,
    nodes: BTreeMap<NodeId, NodeSpec>,
    edges: BTreeMap<EdgeId, EdgeSpec>,
    port_owner: BTreeMap<PortId, NodeId>,
    incoming: BTreeMap<NodeId, Vec<EdgeId>>,
    outgoing: BTreeMap<NodeId, Vec<EdgeId>>,
}

impl PdcGraph {
    pub fn new(
        sample_rate: SampleRateHz,
        block_size: BlockSize,
        policy: PdcPolicy,
    ) -> PdcResult<Self> {
        sample_rate.validate()?;
        block_size.validate()?;
        policy.validate()?;
        Ok(Self {
            sample_rate,
            block_size,
            policy,
            nodes: BTreeMap::new(),
            edges: BTreeMap::new(),
            port_owner: BTreeMap::new(),
            incoming: BTreeMap::new(),
            outgoing: BTreeMap::new(),
        })
    }

    pub fn policy(&self) -> &PdcPolicy {
        &self.policy
    }

    pub fn set_policy(&mut self, policy: PdcPolicy) -> PdcResult<()> {
        policy.validate()?;
        self.policy = policy;
        Ok(())
    }

    pub fn add_node(&mut self, node: NodeSpec) -> PdcResult<()> {
        if self.nodes.contains_key(&node.id) {
            return Err(PdcError::DuplicateNode(node.id));
        }
        node.latency.lookahead.validate(node.id)?;
        node.latency.dry_wet.validate(node.id)?;
        for (pid, port) in &node.ports {
            if port.channels == 0 || port.channels > 64 {
                return Err(PdcError::InvalidChannelCount(*pid, port.channels));
            }
            if self.port_owner.contains_key(pid) {
                return Err(PdcError::DuplicatePort(*pid));
            }
        }
        for pid in node.ports.keys() {
            self.port_owner.insert(*pid, node.id);
        }
        self.incoming.entry(node.id).or_default();
        self.outgoing.entry(node.id).or_default();
        self.nodes.insert(node.id, node);
        Ok(())
    }

    pub fn add_port_to_node(&mut self, node_id: NodeId, port: PortSpec) -> PdcResult<()> {
        if self.port_owner.contains_key(&port.id) {
            return Err(PdcError::DuplicatePort(port.id));
        }
        let node = self
            .nodes
            .get_mut(&node_id)
            .ok_or(PdcError::UnknownNode(node_id))?;
        let pid = port.id;
        node.add_port(port)?;
        self.port_owner.insert(pid, node_id);
        Ok(())
    }

    pub fn add_edge(&mut self, edge: EdgeSpec) -> PdcResult<()> {
        if self.edges.contains_key(&edge.id) {
            return Err(PdcError::DuplicateEdge(edge.id));
        }
        if edge.from_node == edge.to_node {
            return Err(PdcError::SelfLoopDetected(edge.from_node, edge.id));
        }
        let from_node = self
            .nodes
            .get(&edge.from_node)
            .ok_or(PdcError::UnknownNode(edge.from_node))?;
        let to_node = self
            .nodes
            .get(&edge.to_node)
            .ok_or(PdcError::UnknownNode(edge.to_node))?;
        let fp = from_node
            .ports
            .get(&edge.from_port)
            .ok_or(PdcError::UnknownPort(edge.from_node, edge.from_port))?;
        let tp = to_node
            .ports
            .get(&edge.to_port)
            .ok_or(PdcError::UnknownPort(edge.to_node, edge.to_port))?;
        if fp.direction != PortDirection::Output {
            return Err(PdcError::InvalidPortDirection(
                edge.from_node,
                edge.from_port,
                PortDirection::Output,
                fp.direction,
            ));
        }
        if tp.direction != PortDirection::Input {
            return Err(PdcError::InvalidPortDirection(
                edge.to_node,
                edge.to_port,
                PortDirection::Input,
                tp.direction,
            ));
        }
        if !fp.kind.is_compatible_with(tp.kind) {
            return Err(PdcError::IncompatiblePortKind(
                fp.id, fp.kind, tp.id, tp.kind,
            ));
        }
        if !edge.kind.compatible_with_source(fp.kind) {
            return Err(PdcError::EdgeKindMismatch(edge.id, edge.kind, fp.kind));
        }
        if !edge.kind.compatible_with_target(tp.kind) {
            return Err(PdcError::EdgeKindMismatch(edge.id, edge.kind, tp.kind));
        }
        if edge.kind == EdgeKind::SidechainKey && to_node.kind != NodeKind::SidechainProcessor {
            return Err(PdcError::EdgeKindMismatch(edge.id, edge.kind, tp.kind));
        }
        let (id, from_id, to_id) = (edge.id, edge.from_node, edge.to_node);
        self.edges.insert(id, edge);
        self.outgoing.entry(from_id).or_default().push(id);
        self.incoming.entry(to_id).or_default().push(id);
        Ok(())
    }

    pub fn remove_edge(&mut self, edge_id: EdgeId) -> PdcResult<EdgeSpec> {
        let edge = self
            .edges
            .remove(&edge_id)
            .ok_or(PdcError::UnknownEdge(edge_id))?;
        if let Some(list) = self.outgoing.get_mut(&edge.from_node) {
            list.retain(|e| *e != edge_id);
        }
        if let Some(list) = self.incoming.get_mut(&edge.to_node) {
            list.retain(|e| *e != edge_id);
        }
        Ok(edge)
    }

    pub fn validate_structure(&self) -> PdcResult<()> {
        self.sample_rate.validate()?;
        self.block_size.validate()?;
        self.policy.validate()?;
        if self.nodes.is_empty() {
            return Err(PdcError::EmptyGraph);
        }
        let mut master_count = 0usize;
        for (nid, node) in &self.nodes {
            node.latency.lookahead.validate(*nid)?;
            node.latency.dry_wet.validate(*nid)?;
            if node.kind == NodeKind::MasterSink {
                master_count += 1;
                if self
                    .outgoing
                    .get(nid)
                    .map(|outs| {
                        outs.iter().any(|eid| {
                            self.edges
                                .get(eid)
                                .map(|e| e.kind.is_audio_signal() && e.kind != EdgeKind::MonitorTap)
                                .unwrap_or(false)
                        })
                    })
                    .unwrap_or(false)
                {
                    return Err(PdcError::InvalidMasterSink(*nid));
                }
            }
            if node.kind == NodeKind::SidechainProcessor && self.policy.auto_align_sidechain_keys {
                let (mut sc, mut main) = (0usize, 0usize);
                if let Some(ins) = self.incoming.get(nid) {
                    for eid in ins {
                        if let Some(e) = self.edges.get(eid) {
                            match e.kind {
                                EdgeKind::SidechainKey => sc += 1,
                                EdgeKind::MainSignal | EdgeKind::ParallelSend => main += 1,
                                _ => {}
                            }
                        }
                    }
                }
                if sc > 0 && main == 0 {
                    return Err(PdcError::SidechainMissingMain(*nid));
                }
                if sc > 1 {
                    return Err(PdcError::MultipleSidechainKeys(*nid, sc));
                }
            }
        }
        if self.policy.require_master_sink && master_count == 0 {
            return Err(PdcError::MissingMasterSink);
        }
        let _ = self.topological_sort()?;
        Ok(())
    }

    pub fn topological_sort(&self) -> PdcResult<TopologyOrder> {
        let mut indegree: BTreeMap<NodeId, usize> = self.nodes.keys().map(|k| (*k, 0)).collect();
        for e in self.edges.values().filter(|e| e.kind.participates_in_dag()) {
            if let Some(c) = indegree.get_mut(&e.to_node) {
                *c += 1;
            }
        }
        let mut ready: BTreeSet<NodeId> = indegree
            .iter()
            .filter(|(_, d)| **d == 0)
            .map(|(k, _)| *k)
            .collect();
        let mut ordered_nodes = Vec::with_capacity(self.nodes.len());
        let mut depth_by_node: BTreeMap<NodeId, usize> = BTreeMap::new();
        let mut max_depth = 0usize;

        while let Some(cur) = ready.pop_first() {
            ordered_nodes.push(cur);
            let cd = depth_by_node.get(&cur).copied().unwrap_or(0);
            max_depth = max_depth.max(cd);
            if let Some(outs) = self.outgoing.get(&cur) {
                let mut sorted = outs.clone();
                sorted.sort();
                for eid in sorted {
                    if let Some(e) = self
                        .edges
                        .get(&eid)
                        .filter(|e| e.kind.participates_in_dag())
                    {
                        let slot = depth_by_node.entry(e.to_node).or_insert(0);
                        *slot = (*slot).max(cd + 1);
                        if let Some(deg) = indegree.get_mut(&e.to_node) {
                            *deg = deg.saturating_sub(1);
                            if *deg == 0 {
                                ready.insert(e.to_node);
                            }
                        }
                    }
                }
            }
        }

        if ordered_nodes.len() != self.nodes.len() {
            let cycle_nodes: Vec<NodeId> = self
                .nodes
                .keys()
                .copied()
                .filter(|n| !ordered_nodes.contains(n))
                .collect();
            let set: BTreeSet<NodeId> = cycle_nodes.iter().copied().collect();
            let cycle_edges: Vec<EdgeId> = self
                .edges
                .values()
                .filter(|e| {
                    e.kind.participates_in_dag()
                        && set.contains(&e.from_node)
                        && set.contains(&e.to_node)
                })
                .map(|e| e.id)
                .collect();
            return Err(PdcError::CycleDetected(cycle_nodes, cycle_edges));
        }
        for nid in &ordered_nodes {
            depth_by_node.entry(*nid).or_insert(0);
        }
        Ok(TopologyOrder {
            ordered_nodes,
            depth_by_node,
            max_depth,
        })
    }

    pub fn collect_metrics(&self, topology: &TopologyOrder) -> GraphMetrics {
        let mut m = GraphMetrics {
            node_count: self.nodes.len(),
            active_node_count: 0,
            edge_count: self.edges.len(),
            dag_edge_count: 0,
            feedback_break_count: 0,
            source_count: 0,
            sink_count: 0,
            sidechain_edge_count: 0,
            parallel_send_count: 0,
            midi_edge_count: 0,
            control_edge_count: 0,
            max_fan_out: 0,
            max_fan_in: 0,
            max_depth: topology.max_depth,
        };
        for (nid, node) in &self.nodes {
            if node.enabled {
                m.active_node_count += 1;
            }
            let il = self.incoming.get(nid).map(|v| v.len()).unwrap_or(0);
            let ol = self.outgoing.get(nid).map(|v| v.len()).unwrap_or(0);
            if il == 0 {
                m.source_count += 1;
            }
            if ol == 0 || node.kind.is_sink_kind() {
                m.sink_count += 1;
            }
            m.max_fan_in = m.max_fan_in.max(il);
            m.max_fan_out = m.max_fan_out.max(ol);
        }
        for e in self.edges.values() {
            if e.kind.participates_in_dag() {
                m.dag_edge_count += 1;
            } else {
                m.feedback_break_count += 1;
            }
            match e.kind {
                EdgeKind::SidechainKey => m.sidechain_edge_count += 1,
                EdgeKind::ParallelSend => m.parallel_send_count += 1,
                EdgeKind::MidiSchedule => m.midi_edge_count += 1,
                EdgeKind::ControlAutomation => m.control_edge_count += 1,
                _ => {}
            }
        }
        m
    }

    pub fn solve(&self) -> PdcResult<PdcSolvePlan> {
        self.validate_structure()?;
        let topology = self.topological_sort()?;
        let metrics = self.collect_metrics(&topology);
        let mut warnings = Vec::new();
        if self.policy.mode == CompensationMode::Disabled {
            warnings.push(PdcWarning::CompensationDisabledGlobal);
        }
        for e in self.edges.values() {
            if e.kind == EdgeKind::FeedbackBreak && self.policy.allow_feedback_break_edges {
                warnings.push(PdcWarning::FeedbackBreakSkipped(
                    e.id,
                    e.from_node,
                    e.to_node,
                ));
            }
        }

        let mut node_timings: BTreeMap<NodeId, NodeTiming> = BTreeMap::new();
        let mut edge_compensations: BTreeMap<EdgeId, EdgeCompensation> = BTreeMap::new();
        let mut sidechain_alignments = Vec::new();
        let mut delay_lines: BTreeMap<DelayLineId, DelayLineAllocation> = BTreeMap::new();
        let mut midi_alignments = Vec::new();
        let (
            mut next_dl_id,
            mut total_memory_bytes,
            mut total_delay_samples,
            mut max_graph_latency,
        ) = (1u64, 0u64, 0u64, Samples::zero());

        for nid in &topology.ordered_nodes {
            let node = self.nodes.get(nid).ok_or(PdcError::UnknownNode(*nid))?;
            let il = self.incoming.get(nid).map(|v| v.len()).unwrap_or(0);
            let ol = self.outgoing.get(nid).map(|v| v.len()).unwrap_or(0);
            if il == 0 && ol == 0 {
                warnings.push(PdcWarning::IsolatedNode(*nid));
            }
            let raw = node.latency.compute_raw_latency(*nid)?;
            if raw > self.policy.max_node_latency_samples {
                return Err(PdcError::NodeLatencyExceeded(
                    *nid,
                    raw.0,
                    self.policy.max_node_latency_samples.0,
                ));
            }
            let mut live_skipped = false;
            let eff = if !node.enabled || self.policy.mode == CompensationMode::Disabled {
                Samples::zero()
            } else if node.latency.bypassed {
                if node.latency.bypass_preserves_latency {
                    raw
                } else {
                    Samples::zero()
                }
            } else if self.policy.mode == CompensationMode::LiveLowLatency
                && !node.latency.live_exempt
                && self.policy.live_strategy == LiveBypassStrategy::SkipHighLatencyInserts
                && raw > self.policy.live_budget_samples
            {
                live_skipped = true;
                warnings.push(PdcWarning::LiveInsertSkipped(*nid, raw));
                Samples::zero()
            } else {
                raw
            };
            let dry_wet_internal_delay =
                if node.latency.dry_wet.needs_internal_dry_delay() && eff.0 > 0 {
                    if self.policy.auto_align_dry_wet_internal_paths {
                        eff
                    } else {
                        warnings.push(PdcWarning::DryWetInternalAlignmentRecommended(*nid, eff));
                        Samples::zero()
                    }
                } else {
                    Samples::zero()
                };

            let mut ins = self.incoming.get(nid).cloned().unwrap_or_default();
            ins.sort();
            let (mut target_arr, mut min_arr) = (Samples::zero(), None::<Samples>);
            let (mut main_arr, mut sc_arr, mut main_eid, mut sc_eid) = (None, None, None, None);

            for eid in &ins {
                let e = self.edges.get(eid).ok_or(PdcError::UnknownEdge(*eid))?;
                if !e.kind.participates_in_dag() || !e.kind.is_audio_signal() {
                    continue;
                }
                let up = node_timings.get(&e.from_node).ok_or_else(|| {
                    PdcError::InvalidPlanState(format!("上游节点 {} 未求解", e.from_node.0))
                })?;
                let arr = up
                    .output_departure_samples
                    .checked_add(e.manual_trim_samples, "抵达延迟溢出")?;
                target_arr = target_arr.max(arr);
                min_arr = Some(min_arr.map(|p| p.min(arr)).unwrap_or(arr));
                match e.kind {
                    EdgeKind::MainSignal | EdgeKind::ParallelSend
                        if main_arr.map(|p| arr >= p).unwrap_or(true) =>
                    {
                        main_arr = Some(arr);
                        main_eid = Some(e.id);
                    }
                    EdgeKind::SidechainKey => {
                        sc_arr = Some(arr);
                        sc_eid = Some(e.id);
                    }
                    _ => {}
                }
            }
            if target_arr > self.policy.max_total_path_latency_samples {
                return Err(PdcError::PathLatencyExceeded(
                    *nid,
                    target_arr.0,
                    self.policy.max_total_path_latency_samples.0,
                ));
            }
            let parallel_skew_before = min_arr
                .map(|m| target_arr.saturating_sub(m))
                .unwrap_or_else(Samples::zero);
            let sidechain_skew_before = match (main_arr, sc_arr) {
                (Some(m), Some(s)) => (m.0 as i128 - s.0 as i128) as i64,
                _ => 0,
            };

            for eid in &ins {
                let e = self.edges.get(eid).ok_or(PdcError::UnknownEdge(*eid))?;
                if !e.kind.participates_in_dag() {
                    continue;
                }
                let up = node_timings.get(&e.from_node).ok_or_else(|| {
                    PdcError::InvalidPlanState(format!("上游节点 {} 缺失", e.from_node.0))
                })?;
                if !e.kind.is_audio_signal() {
                    midi_alignments.push(MidiControlAlignment {
                        edge_id: e.id,
                        node_id: *nid,
                        edge_kind: e.kind,
                        advance_samples: target_arr,
                        audio_target_arrival: target_arr,
                    });
                    continue;
                }
                let arr = up
                    .output_departure_samples
                    .checked_add(e.manual_trim_samples, "连线抵达溢出")?;
                let should_comp = self.policy.mode != CompensationMode::Disabled
                    && e.compensation_enabled
                    && match e.kind {
                        EdgeKind::SidechainKey => self.policy.auto_align_sidechain_keys,
                        EdgeKind::ParallelSend => self.policy.auto_align_parallel_sends,
                        _ => true,
                    };
                let req = if should_comp {
                    target_arr.saturating_sub(arr)
                } else {
                    Samples::zero()
                };
                if req > self.policy.max_delay_line_samples {
                    return Err(PdcError::DelayLineLimitExceeded(
                        e.id,
                        req.0,
                        self.policy.max_delay_line_samples.0,
                    ));
                }
                let residual = (target_arr.0 as i128 - (arr.0 + req.0) as i128) as i64;
                if e.kind == EdgeKind::SidechainKey && !should_comp && residual != 0 {
                    warnings.push(PdcWarning::SidechainCompensationDisabled(
                        *nid, e.id, residual,
                    ));
                }
                let mut dl_id = None;
                if req.0 > 0 {
                    let id = DelayLineId(next_dl_id);
                    next_dl_id += 1;
                    let ch = node.ports.get(&e.to_port).map(|p| p.channels).unwrap_or(2);
                    let bytes = req
                        .0
                        .checked_mul(u64::from(ch))
                        .and_then(|v| v.checked_mul(BYTES_PER_F32_SAMPLE))
                        .ok_or_else(|| {
                            PdcError::ArithmeticOverflow("延迟线内存溢出".to_string())
                        })?;
                    let kind = match e.kind {
                        EdgeKind::SidechainKey => DelayLineKind::SidechainKeyAlign,
                        EdgeKind::MonitorTap => DelayLineKind::OutputMonitorAlign,
                        _ => DelayLineKind::EdgeAlignment,
                    };
                    delay_lines.insert(
                        id,
                        DelayLineAllocation {
                            id,
                            edge_id: e.id,
                            kind,
                            length_samples: req,
                            channel_count: ch,
                            estimated_bytes: bytes,
                            owner_node: *nid,
                        },
                    );
                    total_memory_bytes =
                        total_memory_bytes.checked_add(bytes).ok_or_else(|| {
                            PdcError::ArithmeticOverflow("总内存统计溢出".to_string())
                        })?;
                    total_delay_samples =
                        total_delay_samples.checked_add(req.0).ok_or_else(|| {
                            PdcError::ArithmeticOverflow("总补偿采样溢出".to_string())
                        })?;
                    dl_id = Some(id);
                }
                edge_compensations.insert(
                    e.id,
                    EdgeCompensation {
                        edge_id: e.id,
                        edge_kind: e.kind,
                        from_node: e.from_node,
                        to_node: e.to_node,
                        upstream_departure: up.output_departure_samples,
                        target_arrival: target_arr,
                        manual_trim_samples: e.manual_trim_samples,
                        required_delay_samples: req,
                        delay_line_id: dl_id,
                        compensation_applied: should_comp && req.0 > 0,
                        skew_residual_samples: residual,
                    },
                );
            }

            if let (Some(me), Some(se), Some(ma), Some(sa)) = (main_eid, sc_eid, main_arr, sc_arr) {
                let mc = edge_compensations
                    .get(&me)
                    .map(|c| c.required_delay_samples)
                    .unwrap_or_else(Samples::zero);
                let sc = edge_compensations
                    .get(&se)
                    .map(|c| c.required_delay_samples)
                    .unwrap_or_else(Samples::zero);
                let res =
                    (ma.saturating_add(mc).0 as i128 - sa.saturating_add(sc).0 as i128) as i64;
                let delayed_side = match (mc.0 > 0, sc.0 > 0) {
                    (false, false) => SidechainDelayTarget::None,
                    (true, false) => SidechainDelayTarget::MainInput,
                    (false, true) => SidechainDelayTarget::SidechainInput,
                    (true, true) => SidechainDelayTarget::BothAdjusted,
                };
                sidechain_alignments.push(SidechainAlignmentRecord {
                    processor_node: *nid,
                    main_edge_id: me,
                    sidechain_edge_id: se,
                    main_arrival_before: ma,
                    sidechain_arrival_before: sa,
                    delta_samples: sidechain_skew_before,
                    delayed_side,
                    compensated_samples: mc.max(sc),
                    residual_after: res,
                    is_aligned: res == 0,
                });
            }

            let dep = target_arr.checked_add(eff, "节点输出延迟溢出")?;
            if dep > self.policy.max_total_path_latency_samples {
                return Err(PdcError::PathLatencyExceeded(
                    *nid,
                    dep.0,
                    self.policy.max_total_path_latency_samples.0,
                ));
            }
            max_graph_latency = max_graph_latency.max(dep);
            node_timings.insert(
                *nid,
                NodeTiming {
                    node_id: *nid,
                    effective_node_latency: eff,
                    earliest_arrival_samples: target_arr,
                    output_departure_samples: dep,
                    main_arrival_samples: main_arr,
                    sidechain_arrival_samples: sc_arr,
                    sidechain_skew_before,
                    parallel_skew_before,
                    depth: topology.depth_by_node.get(nid).copied().unwrap_or(0),
                    live_skipped,
                    dry_wet_internal_delay,
                },
            );
        }

        let bus_alignments = self.compute_bus_group_alignments(&node_timings);
        let master_reports = self.compute_master_reports(&node_timings, &edge_compensations);
        let plan_fingerprint = compute_plan_fingerprint(
            self.sample_rate,
            self.block_size,
            self.policy.mode,
            &node_timings,
            &edge_compensations,
        );

        Ok(PdcSolvePlan {
            sample_rate: self.sample_rate,
            block_size: self.block_size,
            mode: self.policy.mode,
            topology,
            metrics,
            node_timings,
            edge_compensations,
            sidechain_alignments,
            delay_lines,
            midi_alignments,
            bus_alignments,
            master_reports,
            total_memory_bytes,
            total_delay_samples,
            max_graph_latency,
            warnings,
            plan_fingerprint,
        })
    }

    fn compute_bus_group_alignments(
        &self,
        node_timings: &BTreeMap<NodeId, NodeTiming>,
    ) -> BTreeMap<BusGroupId, BusGroupAlignment> {
        let mut grouped: BTreeMap<BusGroupId, Vec<NodeId>> = BTreeMap::new();
        for (nid, node) in &self.nodes {
            if let Some(gid) = node.bus_group_id {
                grouped.entry(gid).or_default().push(*nid);
            }
        }
        let mut out = BTreeMap::new();
        for (gid, mut members) in grouped {
            members.sort();
            let max_dep = members
                .iter()
                .filter_map(|n| node_timings.get(n).map(|t| t.output_departure_samples))
                .max()
                .unwrap_or_else(Samples::zero);
            let pads = members
                .iter()
                .map(|n| {
                    (
                        *n,
                        max_dep.saturating_sub(
                            node_timings
                                .get(n)
                                .map(|t| t.output_departure_samples)
                                .unwrap_or_else(Samples::zero),
                        ),
                    )
                })
                .collect();
            out.insert(
                gid,
                BusGroupAlignment {
                    bus_group_id: gid,
                    member_nodes: members,
                    max_group_departure: max_dep,
                    member_pads: pads,
                },
            );
        }
        out
    }

    fn compute_master_reports(
        &self,
        node_timings: &BTreeMap<NodeId, NodeTiming>,
        edge_comps: &BTreeMap<EdgeId, EdgeCompensation>,
    ) -> Vec<MasterAlignmentReport> {
        let mut reports = Vec::new();
        for (nid, node) in &self.nodes {
            if !node.kind.is_sink_kind() {
                continue;
            }
            let Some(timing) = node_timings.get(nid) else {
                continue;
            };
            let aligned = self
                .incoming
                .get(nid)
                .map(|ins| {
                    ins.iter().all(|e| {
                        edge_comps
                            .get(e)
                            .map(|c| c.skew_residual_samples == 0)
                            .unwrap_or(true)
                    })
                })
                .unwrap_or(true);
            let (critical_path_nodes, critical_path_edges) =
                self.trace_critical_path(*nid, node_timings, edge_comps);
            reports.push(MasterAlignmentReport {
                master_node: *nid,
                total_graph_latency: timing.output_departure_samples,
                total_graph_latency_ms: timing.output_departure_samples.to_ms(self.sample_rate),
                critical_path_nodes,
                critical_path_edges,
                all_inputs_aligned: aligned,
            });
        }
        reports
    }

    fn trace_critical_path(
        &self,
        sink: NodeId,
        node_timings: &BTreeMap<NodeId, NodeTiming>,
        edge_comps: &BTreeMap<EdgeId, EdgeCompensation>,
    ) -> (Vec<NodeId>, Vec<EdgeId>) {
        let (mut pnodes, mut pedges, mut visited, mut cur) =
            (vec![sink], Vec::new(), BTreeSet::new(), sink);
        visited.insert(sink);
        while let Some(ins) = self.incoming.get(&cur) {
            let mut best: Option<(Samples, NodeId, EdgeId)> = None;
            let mut sorted = ins.clone();
            sorted.sort();
            for eid in sorted {
                if let (Some(e), Some(c)) = (self.edges.get(&eid), edge_comps.get(&eid)) {
                    if !e.kind.participates_in_dag() || !e.kind.is_audio_signal() {
                        continue;
                    }
                    let lat = c.upstream_departure.saturating_add(c.manual_trim_samples);
                    if best.map(|(b, _, _)| lat > b).unwrap_or(true) {
                        best = Some((lat, e.from_node, e.id));
                    }
                }
            }
            match best {
                Some((_, prev, eid)) if !visited.contains(&prev) => {
                    visited.insert(prev);
                    pnodes.push(prev);
                    pedges.push(eid);
                    if !node_timings.contains_key(&prev) {
                        break;
                    }
                    cur = prev;
                }
                _ => break,
            }
        }
        pnodes.reverse();
        pedges.reverse();
        (pnodes, pedges)
    }

    pub fn verify_plan(&self, plan: &PdcSolvePlan) -> PlanVerificationReport {
        let mut violations = Vec::new();
        if plan.sample_rate != self.sample_rate {
            violations.push("求解方案采样率与当前拓扑图不一致".to_string());
        }
        if plan.block_size != self.block_size {
            violations.push("求解方案缓冲区大小与当前拓扑图不一致".to_string());
        }
        for nid in self.nodes.keys() {
            if !plan.node_timings.contains_key(nid) {
                violations.push(format!("缺少节点 {} 的时序求解结果", nid.0));
            }
        }
        for (eid, c) in &plan.edge_compensations {
            if !self.edges.contains_key(eid) {
                violations.push(format!("存在无效连线 {} 的补偿记录", eid.0));
                continue;
            }
            if c.required_delay_samples > self.policy.max_delay_line_samples {
                violations.push(format!(
                    "连线 {} 补偿延迟 {} 超出上限 {}",
                    eid.0, c.required_delay_samples.0, self.policy.max_delay_line_samples.0
                ));
            }
            if self.policy.mode != CompensationMode::Disabled && c.compensation_applied {
                let arrived = c
                    .upstream_departure
                    .saturating_add(c.manual_trim_samples)
                    .saturating_add(c.required_delay_samples);
                if arrived != c.target_arrival {
                    violations.push(format!(
                        "连线 {} 对齐验证失败：{} != {}",
                        eid.0, arrived.0, c.target_arrival.0
                    ));
                }
            }
        }
        if self.policy.auto_align_sidechain_keys && self.policy.mode != CompensationMode::Disabled {
            for r in &plan.sidechain_alignments {
                if !r.is_aligned || r.residual_after != 0 {
                    violations.push(format!(
                        "侧链节点 {} 对齐残留不为零：{}",
                        r.processor_node.0, r.residual_after
                    ));
                }
            }
        }
        PlanVerificationReport {
            is_valid: violations.is_empty(),
            checked_nodes: self.nodes.len(),
            checked_edges: plan.edge_compensations.len(),
            checked_sidechain_pairs: plan.sidechain_alignments.len(),
            checked_delay_lines: plan.delay_lines.len(),
            violations,
        }
    }
}

pub fn diff_plans(
    old_plan: &PdcSolvePlan,
    new_plan: &PdcSolvePlan,
    policy: &PdcPolicy,
) -> PdcResult<TransitionPlan> {
    if old_plan.sample_rate != new_plan.sample_rate {
        return Err(PdcError::IncompatibleTransitionPlans(format!(
            "采样率不一致 ({} vs {})",
            old_plan.sample_rate.0, new_plan.sample_rate.0
        )));
    }
    let all_edges: BTreeSet<EdgeId> = old_plan
        .edge_compensations
        .keys()
        .chain(new_plan.edge_compensations.keys())
        .copied()
        .collect();
    let (mut changed_edges, mut max_jump) = (Vec::new(), Samples::zero());
    for eid in all_edges {
        let od = old_plan
            .edge_compensations
            .get(&eid)
            .map(|c| c.required_delay_samples)
            .unwrap_or_else(Samples::zero);
        let nd = new_plan
            .edge_compensations
            .get(&eid)
            .map(|c| c.required_delay_samples)
            .unwrap_or_else(Samples::zero);
        if od != nd {
            let kind = if od.0 == 0 {
                DelayLineDiffKind::Added
            } else if nd.0 == 0 {
                DelayLineDiffKind::Removed
            } else {
                DelayLineDiffKind::Resized
            };
            max_jump = max_jump.max(Samples(nd.0.abs_diff(od.0)));
            changed_edges.push(DelayLineDiffEntry {
                edge_id: eid,
                kind,
                old_samples: od,
                new_samples: nd,
                delta_signed: (nd.0 as i128 - od.0 as i128) as i64,
            });
        }
    }
    let mut shifted_nodes = BTreeMap::new();
    for (nid, nt) in &new_plan.node_timings {
        if let Some(ot) = old_plan.node_timings.get(nid) {
            if ot.earliest_arrival_samples != nt.earliest_arrival_samples {
                shifted_nodes.insert(
                    *nid,
                    (ot.earliest_arrival_samples, nt.earliest_arrival_samples),
                );
            }
        }
    }
    let requires_crossfade_epoch = !changed_edges.is_empty();
    let recommended_crossfade_samples = if requires_crossfade_epoch {
        Samples(
            u64::from(new_plan.block_size.0)
                .max(policy.crossfade_min_samples.0)
                .min(policy.crossfade_max_samples.0),
        )
    } else {
        Samples::zero()
    };
    let atomic_swap_safe = !requires_crossfade_epoch && shifted_nodes.is_empty();
    Ok(TransitionPlan {
        old_fingerprint: old_plan.plan_fingerprint,
        new_fingerprint: new_plan.plan_fingerprint,
        changed_edges,
        shifted_nodes,
        max_delay_jump_samples: max_jump,
        max_delay_jump_ms: max_jump.to_ms(new_plan.sample_rate),
        recommended_crossfade_samples,
        requires_crossfade_epoch,
        atomic_swap_safe,
    })
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for b in bytes {
        *hash ^= u64::from(*b);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

fn compute_plan_fingerprint(
    sr: SampleRateHz,
    bs: BlockSize,
    mode: CompensationMode,
    node_timings: &BTreeMap<NodeId, NodeTiming>,
    edge_comps: &BTreeMap<EdgeId, EdgeCompensation>,
) -> u64 {
    let mut h = FNV_OFFSET_BASIS;
    fnv1a_update(&mut h, &sr.0.to_le_bytes());
    fnv1a_update(&mut h, &bs.0.to_le_bytes());
    let tag: u8 = match mode {
        CompensationMode::FullDagAligned => 1,
        CompensationMode::LiveLowLatency => 2,
        CompensationMode::SidechainStrict => 3,
        CompensationMode::Disabled => 4,
    };
    fnv1a_update(&mut h, &[tag]);
    for (nid, t) in node_timings {
        fnv1a_update(&mut h, &nid.0.to_le_bytes());
        fnv1a_update(&mut h, &t.earliest_arrival_samples.0.to_le_bytes());
        fnv1a_update(&mut h, &t.effective_node_latency.0.to_le_bytes());
    }
    for (eid, c) in edge_comps {
        fnv1a_update(&mut h, &eid.0.to_le_bytes());
        fnv1a_update(&mut h, &c.required_delay_samples.0.to_le_bytes());
    }
    h
}

#[cfg(test)]
mod tests;

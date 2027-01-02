use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::error::Error;
use std::fmt;

const DEFAULT_MAX_NODES: usize = 512;
const DEFAULT_MAX_EDGES: usize = 2048;
const DEFAULT_MAX_FAN_IN: usize = 64;
const DEFAULT_MAX_FAN_OUT: usize = 64;
const DEFAULT_MAX_DEPTH: usize = 64;
const DEFAULT_MAX_CYCLE_REPORTS: usize = 64;
const DEFAULT_MIN_GAIN_DB: f64 = -144.0;
const DEFAULT_MAX_GAIN_DB: f64 = 24.0;
const DEFAULT_MAX_FEEDBACK_GAIN_DB: f64 = 0.0;
const DEFAULT_SAMPLE_RATE_HZ: u32 = 48_000;
const DEFAULT_BLOCK_SIZE_SAMPLES: u32 = 256;
const DEFAULT_MIN_FEEDBACK_DELAY_SAMPLES: u64 = 64;
const DEFAULT_MAX_AUTO_BREAKS: usize = 32;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const GAIN_EPSILON_DB: f64 = 1e-6;
const LATENCY_SKEW_WARN_SAMPLES: u64 = 2048;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId(pub u64);

impl fmt::Display for NodeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "N{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EdgeId(pub u64);

impl fmt::Display for EdgeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "E{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MatrixRevision(pub u64);

impl MatrixRevision {
    pub fn next(self) -> Self {
        Self(self.0.saturating_add(1))
    }
}

impl fmt::Display for MatrixRevision {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "R{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BusGroupId(pub u32);

impl fmt::Display for BusGroupId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "G{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TrackNodeKind {
    AudioTrack,
    InstrumentTrack,
    AuxBus,
    GroupBus,
    VcaController,
    SidechainTap,
    HardwareInput,
    HardwareOutput,
    MasterBus,
    MonitorBus,
    StemBus,
}

impl TrackNodeKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AudioTrack => "音频轨道",
            Self::InstrumentTrack => "乐器轨道",
            Self::AuxBus => "辅助母线",
            Self::GroupBus => "编组母线",
            Self::VcaController => "VCA 控制器",
            Self::SidechainTap => "侧链分接点",
            Self::HardwareInput => "硬件输入",
            Self::HardwareOutput => "硬件输出",
            Self::MasterBus => "主母线",
            Self::MonitorBus => "监听母线",
            Self::StemBus => "分轨母线",
        }
    }

    pub fn is_bus(self) -> bool {
        matches!(
            self,
            Self::AuxBus | Self::GroupBus | Self::MasterBus | Self::MonitorBus | Self::StemBus
        )
    }

    pub fn is_terminal_sink(self) -> bool {
        matches!(self, Self::HardwareOutput | Self::MonitorBus)
    }

    pub fn is_source_only(self) -> bool {
        matches!(self, Self::HardwareInput)
    }

    pub fn is_master_endpoint(self) -> bool {
        matches!(self, Self::MasterBus | Self::HardwareOutput)
    }

    pub fn default_priority(self) -> i32 {
        match self {
            Self::MasterBus => 1000,
            Self::HardwareOutput => 950,
            Self::MonitorBus => 900,
            Self::StemBus => 800,
            Self::GroupBus => 700,
            Self::AuxBus => 600,
            Self::AudioTrack | Self::InstrumentTrack => 500,
            Self::HardwareInput => 450,
            Self::VcaController => 300,
            Self::SidechainTap => 200,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelLayout {
    Mono,
    Stereo,
    Lcr,
    Quad,
    Surround51,
    Surround71,
    AmbisonicsFoa,
    AmbisonicsHoa3,
    Atmos714,
}

impl ChannelLayout {
    pub fn channel_count(self) -> u16 {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
            Self::Lcr => 3,
            Self::Quad | Self::AmbisonicsFoa => 4,
            Self::Surround51 => 6,
            Self::Surround71 => 8,
            Self::Atmos714 => 12,
            Self::AmbisonicsHoa3 => 16,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Mono => "单声道",
            Self::Stereo => "立体声",
            Self::Lcr => "三声道 LCR",
            Self::Quad => "四声道",
            Self::Surround51 => "5.1 环绕声",
            Self::Surround71 => "7.1 环绕声",
            Self::AmbisonicsFoa => "一阶全景声 FOA",
            Self::AmbisonicsHoa3 => "三阶全景声 HOA",
            Self::Atmos714 => "7.1.4 全景声",
        }
    }

    pub fn is_compatible_with(self, target: Self) -> bool {
        if self == target || self == Self::Mono || target == Self::Mono {
            return true;
        }
        match (self, target) {
            (Self::AmbisonicsFoa, Self::AmbisonicsHoa3)
            | (Self::AmbisonicsHoa3, Self::AmbisonicsFoa) => true,
            (Self::AmbisonicsFoa, _)
            | (_, Self::AmbisonicsFoa)
            | (Self::AmbisonicsHoa3, _)
            | (_, Self::AmbisonicsHoa3) => false,
            _ => true,
        }
    }

    pub fn requires_fold_down(self, target: Self) -> bool {
        self.channel_count() > target.channel_count()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChannelMapRule {
    Identity,
    MonoToStereoCenter,
    StereoToMonoSum,
    FoldDown,
    DropExtra,
    ExplicitPairs(BTreeMap<u16, u16>),
}

impl ChannelMapRule {
    pub fn validate(&self, source: ChannelLayout, target: ChannelLayout) -> bool {
        match self {
            Self::Identity => source == target,
            Self::MonoToStereoCenter => {
                source == ChannelLayout::Mono && target == ChannelLayout::Stereo
            }
            Self::StereoToMonoSum => {
                source == ChannelLayout::Stereo && target == ChannelLayout::Mono
            }
            Self::FoldDown | Self::DropExtra => source.is_compatible_with(target),
            Self::ExplicitPairs(pairs) => {
                !pairs.is_empty()
                    && pairs
                        .iter()
                        .all(|(s, t)| *s < source.channel_count() && *t < target.channel_count())
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutMap {
    pub source_layout: ChannelLayout,
    pub target_layout: ChannelLayout,
    pub rule: ChannelMapRule,
}

impl LayoutMap {
    pub fn identity(layout: ChannelLayout) -> Self {
        Self {
            source_layout: layout,
            target_layout: layout,
            rule: ChannelMapRule::Identity,
        }
    }

    pub fn auto(source_layout: ChannelLayout, target_layout: ChannelLayout) -> Self {
        let rule = match (source_layout, target_layout) {
            (a, b) if a == b => ChannelMapRule::Identity,
            (ChannelLayout::Mono, ChannelLayout::Stereo) => ChannelMapRule::MonoToStereoCenter,
            (ChannelLayout::Stereo, ChannelLayout::Mono) => ChannelMapRule::StereoToMonoSum,
            _ => ChannelMapRule::FoldDown,
        };
        Self {
            source_layout,
            target_layout,
            rule,
        }
    }

    pub fn is_valid(&self) -> bool {
        self.rule.validate(self.source_layout, self.target_layout)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RouteKind {
    MainOutput,
    PreFaderSend,
    PostFaderSend,
    PostPanSend,
    SidechainInput,
    CueSend,
    HardwareInsertSend,
    HardwareInsertReturn,
    StemMirror,
    MonitorTap,
}

impl RouteKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MainOutput => "主输出路由",
            Self::PreFaderSend => "推子前发送",
            Self::PostFaderSend => "推子后发送",
            Self::PostPanSend => "声像后发送",
            Self::SidechainInput => "侧链输入",
            Self::CueSend => "返听发送",
            Self::HardwareInsertSend => "硬件插入发送",
            Self::HardwareInsertReturn => "硬件插入返回",
            Self::StemMirror => "分轨镜像",
            Self::MonitorTap => "监听抽头",
        }
    }

    pub fn is_send(self) -> bool {
        matches!(
            self,
            Self::PreFaderSend
                | Self::PostFaderSend
                | Self::PostPanSend
                | Self::CueSend
                | Self::StemMirror
                | Self::MonitorTap
        )
    }

    pub fn is_sidechain(self) -> bool {
        matches!(self, Self::SidechainInput)
    }

    pub fn is_main_output(self) -> bool {
        matches!(self, Self::MainOutput)
    }

    pub fn break_preference_weight(self) -> i32 {
        match self {
            Self::SidechainInput => 900,
            Self::MonitorTap => 850,
            Self::CueSend => 800,
            Self::StemMirror => 750,
            Self::PostPanSend => 700,
            Self::PostFaderSend => 650,
            Self::PreFaderSend => 600,
            Self::HardwareInsertSend => 500,
            Self::HardwareInsertReturn => 450,
            Self::MainOutput => 100,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EdgePhase {
    Active,
    Muted,
    SoloIsolated,
    AutoSuspended,
    GuardBroken,
    PendingRemoval,
}

impl EdgePhase {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Active => "激活",
            Self::Muted => "静音",
            Self::SoloIsolated => "独奏隔离",
            Self::AutoSuspended => "自动挂起",
            Self::GuardBroken => "守卫断环",
            Self::PendingRemoval => "待移除",
        }
    }

    pub fn participates_in_dsp(self) -> bool {
        matches!(self, Self::Active | Self::SoloIsolated)
    }

    pub fn participates_in_topology(self) -> bool {
        !matches!(
            self,
            Self::GuardBroken | Self::PendingRemoval | Self::AutoSuspended
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BreakPolicy {
    DenyCycle,
    BreakLowestPriority,
    BreakNewestEdge,
    BreakSidechainFirst,
    BreakSendBeforeMain,
    PreserveMasterPath,
    InsertExplicitDelay,
}

impl BreakPolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::DenyCycle => "拒绝一切环路",
            Self::BreakLowestPriority => "优先断开最低优先级边",
            Self::BreakNewestEdge => "优先断开最新添加边",
            Self::BreakSidechainFirst => "优先断开侧链反馈边",
            Self::BreakSendBeforeMain => "优先断开辅助发送而非主输出",
            Self::PreserveMasterPath => "保护主母线可达路径",
            Self::InsertExplicitDelay => "插入显式反馈延迟",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DelayFeedbackMode {
    ForbidFeedback,
    AllowWithMinBlockDelay,
    AllowWithFixedSampleDelay,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CycleSeverity {
    MutedDormantLoop,
    SidechainLoop,
    LatencyMisalignedLoop,
    ControllableFeedback,
    FatalHardLoop,
}

impl CycleSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MutedDormantLoop => "静音休眠环路",
            Self::SidechainLoop => "侧链反馈环路",
            Self::LatencyMisalignedLoop => "延迟失配环路",
            Self::ControllableFeedback => "可控延迟反馈环路",
            Self::FatalHardLoop => "致命零延迟硬环路",
        }
    }

    pub fn blocks_dsp(self) -> bool {
        matches!(self, Self::FatalHardLoop | Self::LatencyMisalignedLoop)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortCaps {
    pub max_inputs: usize,
    pub max_outputs: usize,
    pub allowed_layouts: BTreeSet<ChannelLayout>,
    pub accepts_sidechain: bool,
    pub accepts_main_output: bool,
    pub is_terminal_sink: bool,
    pub is_source_only: bool,
}

impl PortCaps {
    pub fn for_kind(kind: TrackNodeKind, default_layout: ChannelLayout) -> Self {
        let mut allowed_layouts = BTreeSet::new();
        allowed_layouts.insert(default_layout);
        allowed_layouts.insert(ChannelLayout::Mono);
        allowed_layouts.insert(ChannelLayout::Stereo);
        if kind.is_bus() || kind == TrackNodeKind::HardwareOutput {
            allowed_layouts.insert(ChannelLayout::Surround51);
            allowed_layouts.insert(ChannelLayout::Surround71);
        }
        Self {
            max_inputs: if kind.is_source_only() { 0 } else { 64 },
            max_outputs: if kind.is_terminal_sink() { 0 } else { 64 },
            allowed_layouts,
            accepts_sidechain: !kind.is_source_only() && !kind.is_terminal_sink(),
            accepts_main_output: !kind.is_source_only(),
            is_terminal_sink: kind.is_terminal_sink(),
            is_source_only: kind.is_source_only(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackNode {
    pub id: NodeId,
    pub name: String,
    pub kind: TrackNodeKind,
    pub layout: ChannelLayout,
    pub group_id: Option<BusGroupId>,
    pub priority: i32,
    pub latency_samples: u64,
    pub caps: PortCaps,
    pub muted: bool,
    pub solo: bool,
    pub is_locked: bool,
    pub allow_feedback: bool,
    pub order_hint: u32,
}

impl TrackNode {
    pub fn new(id: NodeId, name: &str, kind: TrackNodeKind, layout: ChannelLayout) -> Self {
        Self {
            id,
            name: name.to_string(),
            kind,
            layout,
            group_id: None,
            priority: kind.default_priority(),
            latency_samples: 0,
            caps: PortCaps::for_kind(kind, layout),
            muted: false,
            solo: false,
            is_locked: false,
            allow_feedback: false,
            order_hint: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoutingEdge {
    pub id: EdgeId,
    pub source: NodeId,
    pub target: NodeId,
    pub kind: RouteKind,
    pub layout_map: LayoutMap,
    pub gain_db: f64,
    pub pan: f64,
    pub phase: EdgePhase,
    pub priority: i32,
    pub delay_samples: u64,
    pub revision_added: MatrixRevision,
    pub latency_compensated: bool,
    pub break_protected: bool,
    pub tag: String,
}

impl RoutingEdge {
    pub fn new(
        id: EdgeId,
        source: NodeId,
        target: NodeId,
        kind: RouteKind,
        layout_map: LayoutMap,
        revision_added: MatrixRevision,
    ) -> Self {
        Self {
            id,
            source,
            target,
            kind,
            layout_map,
            gain_db: 0.0,
            pan: 0.0,
            phase: EdgePhase::Active,
            priority: 100,
            delay_samples: 0,
            revision_added,
            latency_compensated: true,
            break_protected: false,
            tag: String::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatrixLimits {
    pub max_nodes: usize,
    pub max_edges: usize,
    pub max_fan_in: usize,
    pub max_fan_out: usize,
    pub max_depth: usize,
    pub max_cycle_reports: usize,
    pub min_gain_db: f64,
    pub max_gain_db: f64,
    pub max_feedback_gain_db: f64,
    pub sample_rate_hz: u32,
    pub block_size_samples: u32,
}

impl Default for MatrixLimits {
    fn default() -> Self {
        Self {
            max_nodes: DEFAULT_MAX_NODES,
            max_edges: DEFAULT_MAX_EDGES,
            max_fan_in: DEFAULT_MAX_FAN_IN,
            max_fan_out: DEFAULT_MAX_FAN_OUT,
            max_depth: DEFAULT_MAX_DEPTH,
            max_cycle_reports: DEFAULT_MAX_CYCLE_REPORTS,
            min_gain_db: DEFAULT_MIN_GAIN_DB,
            max_gain_db: DEFAULT_MAX_GAIN_DB,
            max_feedback_gain_db: DEFAULT_MAX_FEEDBACK_GAIN_DB,
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            block_size_samples: DEFAULT_BLOCK_SIZE_SAMPLES,
        }
    }
}

impl MatrixLimits {
    pub fn validate(&self) -> Result<(), RoutingGuardError> {
        if self.max_nodes == 0
            || self.max_edges == 0
            || self.max_fan_in == 0
            || self.max_fan_out == 0
            || self.max_depth == 0
            || self.max_cycle_reports == 0
            || self.sample_rate_hz == 0
            || self.block_size_samples == 0
        {
            return Err(RoutingGuardError::InvalidLimit(
                "数量、深度、报告上限、采样率与块大小必须大于零".to_string(),
            ));
        }
        if !self.min_gain_db.is_finite()
            || !self.max_gain_db.is_finite()
            || !self.max_feedback_gain_db.is_finite()
            || self.min_gain_db >= self.max_gain_db
        {
            return Err(RoutingGuardError::InvalidLimit(
                "增益上下限配置非法或包含非有限数值".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GuardConfig {
    pub policy: BreakPolicy,
    pub feedback_mode: DelayFeedbackMode,
    pub min_feedback_delay_samples: u64,
    pub require_master_reachability: bool,
    pub disallow_orphaned_buses: bool,
    pub disallow_duplicate_main_output: bool,
    pub enforce_channel_compatibility: bool,
    pub enforce_fan_limits: bool,
    pub enforce_depth_limit: bool,
    pub max_auto_breaks_per_commit: usize,
    pub preserve_locked_edges: bool,
    pub limits: MatrixLimits,
}

impl Default for GuardConfig {
    fn default() -> Self {
        Self {
            policy: BreakPolicy::BreakSendBeforeMain,
            feedback_mode: DelayFeedbackMode::ForbidFeedback,
            min_feedback_delay_samples: DEFAULT_MIN_FEEDBACK_DELAY_SAMPLES,
            require_master_reachability: true,
            disallow_orphaned_buses: false,
            disallow_duplicate_main_output: true,
            enforce_channel_compatibility: true,
            enforce_fan_limits: true,
            enforce_depth_limit: true,
            max_auto_breaks_per_commit: DEFAULT_MAX_AUTO_BREAKS,
            preserve_locked_edges: true,
            limits: MatrixLimits::default(),
        }
    }
}

impl GuardConfig {
    pub fn validate(&self) -> Result<(), RoutingGuardError> {
        self.limits.validate()?;
        if self.feedback_mode == DelayFeedbackMode::AllowWithFixedSampleDelay
            && self.min_feedback_delay_samples == 0
        {
            return Err(RoutingGuardError::InvalidConfig(
                "固定样本延迟反馈模式下最小延迟必须大于零".to_string(),
            ));
        }
        Ok(())
    }

    pub fn effective_min_feedback_delay(&self) -> u64 {
        match self.feedback_mode {
            DelayFeedbackMode::ForbidFeedback => u64::MAX,
            DelayFeedbackMode::AllowWithMinBlockDelay => u64::from(self.limits.block_size_samples),
            DelayFeedbackMode::AllowWithFixedSampleDelay => self.min_feedback_delay_samples,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum RoutingGuardError {
    InvalidConfig(String),
    InvalidLimit(String),
    NodeAlreadyExists(NodeId),
    NodeNotFound(NodeId),
    EdgeAlreadyExists(EdgeId),
    EdgeNotFound(EdgeId),
    SelfLoopForbidden(NodeId),
    SourceOnlyTarget(NodeId),
    TerminalSinkSource(NodeId),
    DuplicateMainOutput(NodeId),
    InvalidGainValue(f64),
    InvalidPanValue(f64),
    ChannelLayoutMismatch {
        source: ChannelLayout,
        target: ChannelLayout,
    },
    FanInLimitExceeded {
        node: NodeId,
        current: usize,
        limit: usize,
    },
    FanOutLimitExceeded {
        node: NodeId,
        current: usize,
        limit: usize,
    },
    NodeLimitExceeded {
        current: usize,
        limit: usize,
    },
    EdgeLimitExceeded {
        current: usize,
        limit: usize,
    },
    FeedbackCycleDetected {
        signature: u64,
        nodes: Vec<NodeId>,
    },
    UnbreakableCycle {
        signature: u64,
        reason: String,
    },
    BreakBudgetExceeded {
        required: usize,
        budget: usize,
    },
    SidechainNotAccepted(NodeId),
    MainOutputNotAccepted(NodeId),
    SnapshotCorrupted(String),
}

impl fmt::Display for RoutingGuardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(msg) => write!(f, "守卫配置无效：{}", msg),
            Self::InvalidLimit(msg) => write!(f, "矩阵限额无效：{}", msg),
            Self::NodeAlreadyExists(id) => write!(f, "节点已存在：{}", id),
            Self::NodeNotFound(id) => write!(f, "未找到节点：{}", id),
            Self::EdgeAlreadyExists(id) => write!(f, "路由边已存在：{}", id),
            Self::EdgeNotFound(id) => write!(f, "未找到路由边：{}", id),
            Self::SelfLoopForbidden(id) => write!(f, "禁止节点自环路由：{}", id),
            Self::SourceOnlyTarget(id) => write!(f, "仅输入源节点禁止作为路由目标：{}", id),
            Self::TerminalSinkSource(id) => write!(f, "终端输出节点禁止作为路由源：{}", id),
            Self::DuplicateMainOutput(id) => {
                write!(f, "节点已存在主输出路由，禁止重复连接：{}", id)
            }
            Self::InvalidGainValue(val) => write!(f, "增益值超出允许范围或非有限数：{} dB", val),
            Self::InvalidPanValue(val) => write!(f, "声像值超出 [-1.0, 1.0] 范围：{}", val),
            Self::ChannelLayoutMismatch { source, target } => write!(
                f,
                "声道布局不兼容：{} 无法映射至 {}",
                source.label_zh(),
                target.label_zh()
            ),
            Self::FanInLimitExceeded {
                node,
                current,
                limit,
            } => {
                write!(
                    f,
                    "节点 {} 入度超限：当前 {}，上限 {}",
                    node, current, limit
                )
            }
            Self::FanOutLimitExceeded {
                node,
                current,
                limit,
            } => {
                write!(
                    f,
                    "节点 {} 出度超限：当前 {}，上限 {}",
                    node, current, limit
                )
            }
            Self::NodeLimitExceeded { current, limit } => {
                write!(f, "路由矩阵节点总数超限：当前 {}，上限 {}", current, limit)
            }
            Self::EdgeLimitExceeded { current, limit } => {
                write!(f, "路由矩阵边总数超限：当前 {}，上限 {}", current, limit)
            }
            Self::FeedbackCycleDetected { signature, nodes } => write!(
                f,
                "检测到母线反馈环路（签名 {:#018x}，涉及 {} 个节点）",
                signature,
                nodes.len()
            ),
            Self::UnbreakableCycle { signature, reason } => {
                write!(f, "反馈环路 {:#018x} 无法安全断开：{}", signature, reason)
            }
            Self::BreakBudgetExceeded { required, budget } => write!(
                f,
                "安全断环预算不足：至少需要断开 {} 条边，预算上限 {}",
                required, budget
            ),
            Self::SidechainNotAccepted(id) => write!(f, "目标节点 {} 不接受侧链输入", id),
            Self::MainOutputNotAccepted(id) => write!(f, "目标节点 {} 不接受主输出路由", id),
            Self::SnapshotCorrupted(msg) => write!(f, "矩阵快照校验失败：{}", msg),
        }
    }
}

impl Error for RoutingGuardError {}

#[derive(Debug, Clone, PartialEq)]
pub struct CyclePath {
    pub edges: Vec<EdgeId>,
    pub nodes: Vec<NodeId>,
    pub severity: CycleSeverity,
    pub total_gain_db: f64,
    pub total_delay_samples: u64,
    pub is_delayed_safe: bool,
    pub has_sidechain: bool,
    pub has_main_output: bool,
    pub signature: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SccComponent {
    pub nodes: Vec<NodeId>,
    pub internal_edges: Vec<EdgeId>,
    pub has_self_loop: bool,
    pub severity: CycleSeverity,
}

impl SccComponent {
    pub fn is_cyclic(&self) -> bool {
        self.nodes.len() > 1 || self.has_self_loop
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BreakReasonCode {
    PolicyDeny,
    LowestPriorityEdge,
    NewestEdge,
    SidechainPreferred,
    SendBeforeMain,
    PreserveMaster,
    InsertedDelayFallback,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrokenEdgeRecord {
    pub edge_id: EdgeId,
    pub source: NodeId,
    pub target: NodeId,
    pub kind: RouteKind,
    pub reason_code: BreakReasonCode,
    pub reason_zh: String,
    pub cycle_signature: u64,
    pub score: i64,
    pub previous_phase: EdgePhase,
    pub new_phase: EdgePhase,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TopologyIssueSeverity {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TopologyIssueCode {
    OrphanedBus,
    DeadEndSend,
    MasterUnreachable,
    ChannelFoldDownLoss,
    FeedbackCycle,
    LatencySkewHigh,
    ExcessiveFeedbackGain,
    UncompensatedBranch,
    NearFanLimit,
    DuplicateSendPath,
    DepthExceeded,
    NoMasterEndpoint,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TopologyIssue {
    pub code: TopologyIssueCode,
    pub severity: TopologyIssueSeverity,
    pub node_id: Option<NodeId>,
    pub edge_id: Option<EdgeId>,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TopologyMetrics {
    pub node_count: usize,
    pub edge_count: usize,
    pub active_edge_count: usize,
    pub broken_edge_count: usize,
    pub suspended_edge_count: usize,
    pub scc_count: usize,
    pub cyclic_scc_count: usize,
    pub cycle_count: usize,
    pub max_depth: usize,
    pub max_fan_in: usize,
    pub max_fan_out: usize,
    pub max_path_latency_samples: u64,
    pub master_reachable_count: usize,
    pub master_reachability_ratio: f64,
    pub feedback_risk_score: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionPlan {
    pub revision: MatrixRevision,
    pub waves: Vec<Vec<NodeId>>,
    pub node_depths: BTreeMap<NodeId, usize>,
    pub pdc_delays_samples: BTreeMap<NodeId, u64>,
    pub edge_compensation_samples: BTreeMap<EdgeId, u64>,
    pub active_edge_order: Vec<EdgeId>,
    pub skipped_edges: Vec<EdgeId>,
    pub is_complete_dag: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BreakPlan {
    pub policy: BreakPolicy,
    pub selected_breaks: Vec<BrokenEdgeRecord>,
    pub remaining_cycles: Vec<CyclePath>,
    pub all_resolved: bool,
    pub safe_for_dsp: bool,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatrixDiff {
    pub from_revision: MatrixRevision,
    pub to_revision: MatrixRevision,
    pub added_nodes: Vec<NodeId>,
    pub removed_nodes: Vec<NodeId>,
    pub modified_nodes: Vec<NodeId>,
    pub added_edges: Vec<EdgeId>,
    pub removed_edges: Vec<EdgeId>,
    pub phase_changed_edges: Vec<(EdgeId, EdgePhase, EdgePhase)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatrixSnapshot {
    pub revision: MatrixRevision,
    pub nodes: BTreeMap<NodeId, TrackNode>,
    pub edges: BTreeMap<EdgeId, RoutingEdge>,
    pub next_node_seq: u64,
    pub next_edge_seq: u64,
    pub checksum: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AuditAction {
    AddNode,
    UpdateNode,
    RemoveNode,
    AddEdge,
    RemoveEdge,
    SetEdgePhase,
    SetEdgeGain,
    SetEdgeDelay,
    AutoBreakCycle,
    RestoreSnapshot,
    ReconcileBreaks,
    InsertFeedbackDelay,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditEntry {
    pub revision: MatrixRevision,
    pub action: AuditAction,
    pub node_id: Option<NodeId>,
    pub edge_id: Option<EdgeId>,
    pub detail_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TopologyValidationReport {
    pub revision: MatrixRevision,
    pub is_valid: bool,
    pub is_dsp_safe: bool,
    pub cycles: Vec<CyclePath>,
    pub sccs: Vec<SccComponent>,
    pub issues: Vec<TopologyIssue>,
    pub metrics: TopologyMetrics,
    pub execution_plan: ExecutionPlan,
    pub suggested_breaks: Option<BreakPlan>,
}

#[derive(Debug, Clone)]
pub struct RoutingMatrixGuard {
    config: GuardConfig,
    revision: MatrixRevision,
    nodes: BTreeMap<NodeId, TrackNode>,
    edges: BTreeMap<EdgeId, RoutingEdge>,
    outgoing: BTreeMap<NodeId, BTreeSet<EdgeId>>,
    incoming: BTreeMap<NodeId, BTreeSet<EdgeId>>,
    next_node_seq: u64,
    next_edge_seq: u64,
    audit_log: Vec<AuditEntry>,
}

impl RoutingMatrixGuard {
    pub fn new(config: GuardConfig) -> Result<Self, RoutingGuardError> {
        config.validate()?;
        Ok(Self {
            config,
            revision: MatrixRevision(0),
            nodes: BTreeMap::new(),
            edges: BTreeMap::new(),
            outgoing: BTreeMap::new(),
            incoming: BTreeMap::new(),
            next_node_seq: 1,
            next_edge_seq: 1,
            audit_log: Vec::new(),
        })
    }

    pub fn with_default_config() -> Self {
        Self {
            config: GuardConfig::default(),
            revision: MatrixRevision(0),
            nodes: BTreeMap::new(),
            edges: BTreeMap::new(),
            outgoing: BTreeMap::new(),
            incoming: BTreeMap::new(),
            next_node_seq: 1,
            next_edge_seq: 1,
            audit_log: Vec::new(),
        }
    }

    pub fn config(&self) -> &GuardConfig {
        &self.config
    }
    pub fn revision(&self) -> MatrixRevision {
        self.revision
    }
    pub fn audit_log(&self) -> &[AuditEntry] {
        &self.audit_log
    }
    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }
    pub fn edge_count(&self) -> usize {
        self.edges.len()
    }
    pub fn get_node(&self, id: NodeId) -> Option<&TrackNode> {
        self.nodes.get(&id)
    }
    pub fn get_edge(&self, id: EdgeId) -> Option<&RoutingEdge> {
        self.edges.get(&id)
    }

    pub fn set_config(&mut self, config: GuardConfig) -> Result<(), RoutingGuardError> {
        config.validate()?;
        self.config = config;
        Ok(())
    }

    pub fn allocate_node_id(&mut self) -> NodeId {
        let id = NodeId(self.next_node_seq);
        self.next_node_seq = self.next_node_seq.saturating_add(1);
        id
    }

    pub fn allocate_edge_id(&mut self) -> EdgeId {
        let id = EdgeId(self.next_edge_seq);
        self.next_edge_seq = self.next_edge_seq.saturating_add(1);
        id
    }

    pub fn add_node(&mut self, node: TrackNode) -> Result<NodeId, RoutingGuardError> {
        if self.nodes.len() >= self.config.limits.max_nodes {
            return Err(RoutingGuardError::NodeLimitExceeded {
                current: self.nodes.len() + 1,
                limit: self.config.limits.max_nodes,
            });
        }
        if self.nodes.contains_key(&node.id) {
            return Err(RoutingGuardError::NodeAlreadyExists(node.id));
        }
        let id = node.id;
        let name = node.name.clone();
        self.nodes.insert(id, node);
        self.outgoing.insert(id, BTreeSet::new());
        self.incoming.insert(id, BTreeSet::new());
        if id.0 >= self.next_node_seq {
            self.next_node_seq = id.0.saturating_add(1);
        }
        self.bump_revision(
            AuditAction::AddNode,
            Some(id),
            None,
            format!("新增节点 {} ({})", id, name),
        );
        Ok(id)
    }

    pub fn create_node(
        &mut self,
        name: &str,
        kind: TrackNodeKind,
        layout: ChannelLayout,
    ) -> Result<NodeId, RoutingGuardError> {
        let id = self.allocate_node_id();
        self.add_node(TrackNode::new(id, name, kind, layout))
    }

    pub fn update_node<F: FnOnce(&mut TrackNode)>(
        &mut self,
        id: NodeId,
        mutate: F,
    ) -> Result<(), RoutingGuardError> {
        let node = match self.nodes.get_mut(&id) {
            Some(n) => n,
            None => return Err(RoutingGuardError::NodeNotFound(id)),
        };
        mutate(node);
        self.bump_revision(
            AuditAction::UpdateNode,
            Some(id),
            None,
            format!("更新节点 {} 属性", id),
        );
        Ok(())
    }

    pub fn set_node_muted(&mut self, id: NodeId, muted: bool) -> Result<(), RoutingGuardError> {
        self.update_node(id, |n| n.muted = muted)
    }
    pub fn set_node_solo(&mut self, id: NodeId, solo: bool) -> Result<(), RoutingGuardError> {
        self.update_node(id, |n| n.solo = solo)
    }
    pub fn set_node_locked(&mut self, id: NodeId, locked: bool) -> Result<(), RoutingGuardError> {
        self.update_node(id, |n| n.is_locked = locked)
    }
    pub fn set_node_latency(
        &mut self,
        id: NodeId,
        latency_samples: u64,
    ) -> Result<(), RoutingGuardError> {
        self.update_node(id, |n| n.latency_samples = latency_samples)
    }

    pub fn nodes_by_kind(&self, kind: TrackNodeKind) -> Vec<NodeId> {
        self.nodes
            .iter()
            .filter_map(|(id, n)| if n.kind == kind { Some(*id) } else { None })
            .collect()
    }

    pub fn remove_node(&mut self, id: NodeId) -> Result<Vec<EdgeId>, RoutingGuardError> {
        if !self.nodes.contains_key(&id) {
            return Err(RoutingGuardError::NodeNotFound(id));
        }
        let mut removed_edges = BTreeSet::new();
        if let Some(s) = self.outgoing.remove(&id) {
            removed_edges.extend(s);
        }
        if let Some(s) = self.incoming.remove(&id) {
            removed_edges.extend(s);
        }
        let removed_list: Vec<EdgeId> = removed_edges.into_iter().collect();
        for eid in &removed_list {
            if let Some(edge) = self.edges.remove(eid) {
                if let Some(set) = self.outgoing.get_mut(&edge.source) {
                    set.remove(eid);
                }
                if let Some(set) = self.incoming.get_mut(&edge.target) {
                    set.remove(eid);
                }
            }
        }
        self.nodes.remove(&id);
        self.bump_revision(
            AuditAction::RemoveNode,
            Some(id),
            None,
            format!("移除节点 {} 及 {} 条关联边", id, removed_list.len()),
        );
        Ok(removed_list)
    }

    pub fn edges_from(&self, id: NodeId) -> Vec<EdgeId> {
        match self.outgoing.get(&id) {
            Some(set) => set.iter().copied().collect(),
            None => Vec::new(),
        }
    }

    pub fn edges_to(&self, id: NodeId) -> Vec<EdgeId> {
        match self.incoming.get(&id) {
            Some(set) => set.iter().copied().collect(),
            None => Vec::new(),
        }
    }

    pub fn active_edges_between(&self, source: NodeId, target: NodeId) -> Vec<EdgeId> {
        match self.outgoing.get(&source) {
            Some(set) => set
                .iter()
                .filter_map(|eid| match self.edges.get(eid) {
                    Some(e) if e.target == target && e.phase.participates_in_topology() => {
                        Some(*eid)
                    }
                    _ => None,
                })
                .collect(),
            None => Vec::new(),
        }
    }

    pub fn add_edge(&mut self, mut edge: RoutingEdge) -> Result<EdgeId, RoutingGuardError> {
        edge.revision_added = self.revision.next();
        self.validate_edge_static(&edge, None)?;
        let (id, src, dst) = (edge.id, edge.source, edge.target);
        self.edges.insert(id, edge);
        self.outgoing.entry(src).or_default().insert(id);
        self.incoming.entry(dst).or_default().insert(id);
        if id.0 >= self.next_edge_seq {
            self.next_edge_seq = id.0.saturating_add(1);
        }
        self.bump_revision(
            AuditAction::AddEdge,
            Some(src),
            Some(id),
            format!("新增路由边 {} ({} -> {})", id, src, dst),
        );
        Ok(id)
    }

    pub fn connect(
        &mut self,
        source: NodeId,
        target: NodeId,
        kind: RouteKind,
    ) -> Result<EdgeId, RoutingGuardError> {
        let (src_l, dst_l) = match (self.nodes.get(&source), self.nodes.get(&target)) {
            (Some(s), Some(t)) => (s.layout, t.layout),
            (None, _) => return Err(RoutingGuardError::NodeNotFound(source)),
            (_, None) => return Err(RoutingGuardError::NodeNotFound(target)),
        };
        let id = self.allocate_edge_id();
        self.add_edge(RoutingEdge::new(
            id,
            source,
            target,
            kind,
            LayoutMap::auto(src_l, dst_l),
            self.revision.next(),
        ))
    }

    pub fn simulate_add_edge(
        &self,
        edge: &RoutingEdge,
    ) -> Result<TopologyValidationReport, RoutingGuardError> {
        self.validate_edge_static(edge, None)?;
        let mut cloned = self.clone();
        let mut cand = edge.clone();
        cand.revision_added = cloned.revision.next();
        let (id, src, dst) = (cand.id, cand.source, cand.target);
        cloned.edges.insert(id, cand);
        cloned.outgoing.entry(src).or_default().insert(id);
        cloned.incoming.entry(dst).or_default().insert(id);
        Ok(cloned.validate())
    }

    pub fn try_add_edge_guarded(
        &mut self,
        edge: RoutingEdge,
    ) -> Result<(EdgeId, Option<BreakPlan>), RoutingGuardError> {
        let snapshot = self.snapshot();
        let edge_id = self.add_edge(edge)?;
        let report = self.validate();
        if report.cycles.is_empty() {
            return Ok((edge_id, None));
        }
        if self.config.policy == BreakPolicy::DenyCycle {
            let first = &report.cycles[0];
            let err = RoutingGuardError::FeedbackCycleDetected {
                signature: first.signature,
                nodes: first.nodes.clone(),
            };
            let _ = self.restore_snapshot(&snapshot);
            return Err(err);
        }
        if self.config.policy == BreakPolicy::InsertExplicitDelay {
            let required = match self.config.feedback_mode {
                DelayFeedbackMode::ForbidFeedback => {
                    u64::from(self.config.limits.block_size_samples)
                }
                _ => self.config.effective_min_feedback_delay(),
            };
            let needed = self.missing_delay_for_edge(edge_id, required);
            if needed > 0 {
                let _ = self.set_edge_delay(edge_id, needed);
                self.bump_revision(
                    AuditAction::InsertFeedbackDelay,
                    None,
                    Some(edge_id),
                    format!("为环路边 {} 自动注入 {} 采样反馈延迟", edge_id, needed),
                );
            }
            return Ok((edge_id, None));
        }
        match self.apply_cycle_breaks() {
            Ok(plan) => Ok((edge_id, Some(plan))),
            Err(err) => {
                let _ = self.restore_snapshot(&snapshot);
                Err(err)
            }
        }
    }

    pub fn remove_edge(&mut self, id: EdgeId) -> Result<RoutingEdge, RoutingGuardError> {
        let edge = match self.edges.remove(&id) {
            Some(e) => e,
            None => return Err(RoutingGuardError::EdgeNotFound(id)),
        };
        if let Some(set) = self.outgoing.get_mut(&edge.source) {
            set.remove(&id);
        }
        if let Some(set) = self.incoming.get_mut(&edge.target) {
            set.remove(&id);
        }
        self.bump_revision(
            AuditAction::RemoveEdge,
            Some(edge.source),
            Some(id),
            format!("移除路由边 {} ({} -> {})", id, edge.source, edge.target),
        );
        Ok(edge)
    }

    pub fn set_edge_phase(
        &mut self,
        id: EdgeId,
        phase: EdgePhase,
    ) -> Result<EdgePhase, RoutingGuardError> {
        let prev = match self.edges.get_mut(&id) {
            Some(e) => {
                let old = e.phase;
                e.phase = phase;
                old
            }
            None => return Err(RoutingGuardError::EdgeNotFound(id)),
        };
        if prev != phase {
            self.bump_revision(
                AuditAction::SetEdgePhase,
                None,
                Some(id),
                format!(
                    "边 {} 状态切换：{} -> {}",
                    id,
                    prev.label_zh(),
                    phase.label_zh()
                ),
            );
        }
        Ok(prev)
    }

    pub fn set_edge_gain_db(&mut self, id: EdgeId, gain_db: f64) -> Result<(), RoutingGuardError> {
        if !gain_db.is_finite()
            || gain_db < self.config.limits.min_gain_db
            || gain_db > self.config.limits.max_gain_db
        {
            return Err(RoutingGuardError::InvalidGainValue(gain_db));
        }
        let edge = match self.edges.get_mut(&id) {
            Some(e) => e,
            None => return Err(RoutingGuardError::EdgeNotFound(id)),
        };
        edge.gain_db = gain_db;
        self.bump_revision(
            AuditAction::SetEdgeGain,
            None,
            Some(id),
            format!("边 {} 增益调整为 {:.2} dB", id, gain_db),
        );
        Ok(())
    }

    pub fn set_edge_delay(
        &mut self,
        id: EdgeId,
        delay_samples: u64,
    ) -> Result<(), RoutingGuardError> {
        let edge = match self.edges.get_mut(&id) {
            Some(e) => e,
            None => return Err(RoutingGuardError::EdgeNotFound(id)),
        };
        edge.delay_samples = delay_samples;
        self.bump_revision(
            AuditAction::SetEdgeDelay,
            None,
            Some(id),
            format!("边 {} 延迟调整为 {} 采样", id, delay_samples),
        );
        Ok(())
    }

    pub fn snapshot(&self) -> MatrixSnapshot {
        let checksum = compute_snapshot_checksum(
            self.revision,
            &self.nodes,
            &self.edges,
            self.next_node_seq,
            self.next_edge_seq,
        );
        MatrixSnapshot {
            revision: self.revision,
            nodes: self.nodes.clone(),
            edges: self.edges.clone(),
            next_node_seq: self.next_node_seq,
            next_edge_seq: self.next_edge_seq,
            checksum,
        }
    }

    pub fn restore_snapshot(&mut self, snapshot: &MatrixSnapshot) -> Result<(), RoutingGuardError> {
        let computed = compute_snapshot_checksum(
            snapshot.revision,
            &snapshot.nodes,
            &snapshot.edges,
            snapshot.next_node_seq,
            snapshot.next_edge_seq,
        );
        if computed != snapshot.checksum {
            return Err(RoutingGuardError::SnapshotCorrupted(
                "快照校验和不匹配，可能已被篡改".to_string(),
            ));
        }
        self.nodes = snapshot.nodes.clone();
        self.edges = snapshot.edges.clone();
        self.revision = snapshot.revision;
        self.next_node_seq = snapshot.next_node_seq;
        self.next_edge_seq = snapshot.next_edge_seq;
        self.rebuild_adjacency();
        self.audit_log.push(AuditEntry {
            revision: self.revision,
            action: AuditAction::RestoreSnapshot,
            node_id: None,
            edge_id: None,
            detail_zh: format!("恢复矩阵快照至版本 {}", self.revision),
        });
        Ok(())
    }

    pub fn diff_since(&self, earlier: &MatrixSnapshot) -> MatrixDiff {
        let mut added_nodes = Vec::new();
        let mut removed_nodes = Vec::new();
        let mut modified_nodes = Vec::new();
        for (id, node) in &self.nodes {
            match earlier.nodes.get(id) {
                None => added_nodes.push(*id),
                Some(old) if old != node => modified_nodes.push(*id),
                _ => {}
            }
        }
        for id in earlier.nodes.keys() {
            if !self.nodes.contains_key(id) {
                removed_nodes.push(*id);
            }
        }
        let mut added_edges = Vec::new();
        let mut removed_edges = Vec::new();
        let mut phase_changed_edges = Vec::new();
        for (id, edge) in &self.edges {
            match earlier.edges.get(id) {
                None => added_edges.push(*id),
                Some(old) if old.phase != edge.phase => {
                    phase_changed_edges.push((*id, old.phase, edge.phase))
                }
                _ => {}
            }
        }
        for id in earlier.edges.keys() {
            if !self.edges.contains_key(id) {
                removed_edges.push(*id);
            }
        }
        MatrixDiff {
            from_revision: earlier.revision,
            to_revision: self.revision,
            added_nodes,
            removed_nodes,
            modified_nodes,
            added_edges,
            removed_edges,
            phase_changed_edges,
        }
    }

    pub fn find_sccs(&self) -> Vec<SccComponent> {
        let node_ids: Vec<NodeId> = self.nodes.keys().copied().collect();
        let mut index_counter: usize = 0;
        let mut indices: BTreeMap<NodeId, usize> = BTreeMap::new();
        let mut lowlink: BTreeMap<NodeId, usize> = BTreeMap::new();
        let mut on_stack: BTreeSet<NodeId> = BTreeSet::new();
        let mut stack: Vec<NodeId> = Vec::new();
        let mut raw_sccs: Vec<Vec<NodeId>> = Vec::new();

        for start in node_ids {
            if indices.contains_key(&start) {
                continue;
            }
            let mut call_stack: Vec<(NodeId, Vec<NodeId>, usize)> = Vec::new();
            indices.insert(start, index_counter);
            lowlink.insert(start, index_counter);
            index_counter += 1;
            stack.push(start);
            on_stack.insert(start);
            call_stack.push((start, self.topology_neighbors(start), 0));

            while let Some((v, nbrs, next_idx)) = call_stack.last_mut() {
                let current_v = *v;
                if *next_idx < nbrs.len() {
                    let w = nbrs[*next_idx];
                    *next_idx += 1;
                    if !indices.contains_key(&w) {
                        indices.insert(w, index_counter);
                        lowlink.insert(w, index_counter);
                        index_counter += 1;
                        stack.push(w);
                        on_stack.insert(w);
                        call_stack.push((w, self.topology_neighbors(w), 0));
                    } else if on_stack.contains(&w) {
                        if let Some(w_idx) = indices.get(&w).copied()
                            && let Some(v_low) = lowlink.get_mut(&current_v)
                            && w_idx < *v_low
                        {
                            *v_low = w_idx;
                        }
                    }
                } else {
                    let popped_v = current_v;
                    call_stack.pop();
                    if let Some((parent, _, _)) = call_stack.last()
                        && let Some(v_low_val) = lowlink.get(&popped_v).copied()
                        && let Some(p_low) = lowlink.get_mut(parent)
                        && v_low_val < *p_low
                    {
                        *p_low = v_low_val;
                    }
                    if let (Some(l), Some(i)) = (lowlink.get(&popped_v), indices.get(&popped_v))
                        && *l == *i
                    {
                        let mut comp = Vec::new();
                        while let Some(w) = stack.pop() {
                            on_stack.remove(&w);
                            comp.push(w);
                            if w == popped_v {
                                break;
                            }
                        }
                        comp.sort();
                        raw_sccs.push(comp);
                    }
                }
            }
        }

        let mut components = Vec::new();
        for nodes in raw_sccs {
            let member_set: BTreeSet<NodeId> = nodes.iter().copied().collect();
            let mut internal_edges = Vec::new();
            let mut has_self_loop = false;
            for n in &nodes {
                if let Some(out_set) = self.outgoing.get(n) {
                    for eid in out_set {
                        if let Some(edge) = self.edges.get(eid)
                            && edge.phase.participates_in_topology()
                            && member_set.contains(&edge.target)
                        {
                            if edge.source == edge.target {
                                has_self_loop = true;
                            }
                            internal_edges.push(*eid);
                        }
                    }
                }
            }
            internal_edges.sort();
            let severity =
                self.classify_scc_severity(&internal_edges, has_self_loop || nodes.len() > 1);
            components.push(SccComponent {
                nodes,
                internal_edges,
                has_self_loop,
                severity,
            });
        }
        components.sort_by(|a, b| a.nodes.cmp(&b.nodes));
        components
    }

    pub fn detect_cycles(&self) -> Vec<CyclePath> {
        let sccs = self.find_sccs();
        let mut seen = BTreeSet::new();
        let mut cycles = Vec::new();
        for scc in &sccs {
            if !scc.is_cyclic() {
                continue;
            }
            let members: BTreeSet<NodeId> = scc.nodes.iter().copied().collect();
            for eid in &scc.internal_edges {
                if cycles.len() >= self.config.limits.max_cycle_reports {
                    break;
                }
                let edge = match self.edges.get(eid) {
                    Some(e) => e,
                    None => continue,
                };
                let path_edges = if edge.source == edge.target {
                    vec![*eid]
                } else {
                    match self.find_shortest_path_in_set(
                        edge.target,
                        edge.source,
                        &members,
                        Some(*eid),
                    ) {
                        Some(mut rest) => {
                            let mut p = Vec::with_capacity(rest.len() + 1);
                            p.push(*eid);
                            p.append(&mut rest);
                            p
                        }
                        None => continue,
                    }
                };
                let cp = self.build_cycle_path(path_edges);
                if seen.insert(cp.signature) {
                    cycles.push(cp);
                }
            }
        }
        cycles.sort_by(|a, b| {
            b.severity
                .cmp(&a.severity)
                .then_with(|| a.edges.len().cmp(&b.edges.len()))
                .then_with(|| a.signature.cmp(&b.signature))
        });
        cycles
    }

    pub fn build_execution_plan(&self) -> ExecutionPlan {
        let mut in_degree: BTreeMap<NodeId, usize> = self.nodes.keys().map(|id| (*id, 0)).collect();
        let mut active_edge_order = Vec::new();
        let mut skipped_edges = Vec::new();
        for (eid, edge) in &self.edges {
            if edge.phase.participates_in_topology() {
                if let Some(d) = in_degree.get_mut(&edge.target) {
                    *d += 1;
                }
            } else {
                skipped_edges.push(*eid);
            }
        }
        let mut current_wave: Vec<NodeId> = in_degree
            .iter()
            .filter_map(|(id, d)| if *d == 0 { Some(*id) } else { None })
            .collect();
        current_wave.sort_by(|a, b| self.compare_nodes_for_schedule(*a, *b));
        let mut waves = Vec::new();
        let mut node_depths = BTreeMap::new();
        let mut visited = BTreeSet::new();
        let mut depth = 0usize;

        while !current_wave.is_empty() {
            let mut next_set = BTreeSet::new();
            for nid in &current_wave {
                visited.insert(*nid);
                node_depths.insert(*nid, depth);
            }
            for nid in &current_wave {
                if let Some(out_set) = self.outgoing.get(nid) {
                    for eid in out_set {
                        if let Some(edge) = self.edges.get(eid)
                            && edge.phase.participates_in_topology()
                        {
                            active_edge_order.push(*eid);
                            if let Some(d) = in_degree.get_mut(&edge.target) {
                                *d = d.saturating_sub(1);
                                if *d == 0 && !visited.contains(&edge.target) {
                                    next_set.insert(edge.target);
                                }
                            }
                        }
                    }
                }
            }
            waves.push(current_wave);
            let mut next_wave: Vec<NodeId> = next_set.into_iter().collect();
            next_wave.sort_by(|a, b| self.compare_nodes_for_schedule(*a, *b));
            current_wave = next_wave;
            depth += 1;
        }
        let is_complete_dag = visited.len() == self.nodes.len();
        let (pdc_delays_samples, edge_compensation_samples) =
            self.compute_pdc_delays(&waves, is_complete_dag);
        ExecutionPlan {
            revision: self.revision,
            waves,
            node_depths,
            pdc_delays_samples,
            edge_compensation_samples,
            active_edge_order,
            skipped_edges,
            is_complete_dag,
        }
    }

    pub fn plan_cycle_breaks(&self) -> Result<BreakPlan, RoutingGuardError> {
        let mut sim = self.clone();
        let mut selected_breaks = Vec::new();
        let mut warnings = Vec::new();
        let budget = self.config.max_auto_breaks_per_commit;
        loop {
            let cycles = sim.detect_cycles();
            let blocking: Vec<&CyclePath> = cycles.iter().filter(|c| !c.is_delayed_safe).collect();
            if blocking.is_empty() {
                if !cycles.is_empty() {
                    warnings.push(format!(
                        "保留 {} 条满足延迟阈值的可控反馈环路",
                        cycles.len()
                    ));
                }
                return Ok(BreakPlan {
                    policy: self.config.policy,
                    selected_breaks,
                    remaining_cycles: cycles,
                    all_resolved: true,
                    safe_for_dsp: true,
                    warnings,
                });
            }
            if self.config.policy == BreakPolicy::DenyCycle {
                return Err(RoutingGuardError::UnbreakableCycle {
                    signature: blocking[0].signature,
                    reason: "当前策略设置为拒绝一切环路".to_string(),
                });
            }
            if selected_breaks.len() >= budget {
                return Err(RoutingGuardError::BreakBudgetExceeded {
                    required: selected_breaks.len() + 1,
                    budget,
                });
            }
            let target_cycle = blocking[0];
            let cand = sim.pick_break_candidate(target_cycle)?;
            let prev_phase = sim.set_edge_phase(cand.edge_id, EdgePhase::GuardBroken)?;
            selected_breaks.push(BrokenEdgeRecord {
                edge_id: cand.edge_id,
                source: cand.source,
                target: cand.target,
                kind: cand.kind,
                reason_code: cand.reason_code,
                reason_zh: cand.reason_zh,
                cycle_signature: target_cycle.signature,
                score: cand.score,
                previous_phase: prev_phase,
                new_phase: EdgePhase::GuardBroken,
            });
        }
    }

    pub fn apply_cycle_breaks(&mut self) -> Result<BreakPlan, RoutingGuardError> {
        let plan = self.plan_cycle_breaks()?;
        for rec in &plan.selected_breaks {
            let _ = self.set_edge_phase(rec.edge_id, EdgePhase::GuardBroken)?;
            self.audit_log.push(AuditEntry {
                revision: self.revision,
                action: AuditAction::AutoBreakCycle,
                node_id: Some(rec.source),
                edge_id: Some(rec.edge_id),
                detail_zh: format!(
                    "安全断环：边 {} ({} -> {})，原因：{}",
                    rec.edge_id, rec.source, rec.target, rec.reason_zh
                ),
            });
        }
        Ok(plan)
    }

    pub fn reconcile_auto_breaks(&mut self) -> Vec<EdgeId> {
        let broken_ids: Vec<EdgeId> = self
            .edges
            .iter()
            .filter_map(|(id, e)| {
                if e.phase == EdgePhase::GuardBroken {
                    Some(*id)
                } else {
                    None
                }
            })
            .collect();
        let mut restored = Vec::new();
        for eid in broken_ids {
            if let Some(edge) = self.edges.get_mut(&eid) {
                edge.phase = EdgePhase::Active;
            }
            if self.detect_cycles().iter().any(|c| !c.is_delayed_safe) {
                if let Some(edge) = self.edges.get_mut(&eid) {
                    edge.phase = EdgePhase::GuardBroken;
                }
            } else {
                restored.push(eid);
                self.bump_revision(
                    AuditAction::ReconcileBreaks,
                    None,
                    Some(eid),
                    format!("拓扑已无环路，自动恢复守卫断环边 {}", eid),
                );
            }
        }
        restored
    }

    pub fn master_reachable_nodes(&self) -> BTreeSet<NodeId> {
        let mut queue = VecDeque::new();
        let mut reachable = BTreeSet::new();
        for (id, node) in &self.nodes {
            if node.kind.is_master_endpoint() {
                reachable.insert(*id);
                queue.push_back(*id);
            }
        }
        while let Some(curr) = queue.pop_front() {
            if let Some(in_set) = self.incoming.get(&curr) {
                for eid in in_set {
                    if let Some(edge) = self.edges.get(eid)
                        && edge.phase.participates_in_topology()
                        && reachable.insert(edge.source)
                    {
                        queue.push_back(edge.source);
                    }
                }
            }
        }
        reachable
    }

    pub fn solo_in_place_mask(&self) -> BTreeMap<NodeId, bool> {
        let any_solo = self.nodes.values().any(|n| n.solo);
        if !any_solo {
            return self.nodes.iter().map(|(id, n)| (*id, !n.muted)).collect();
        }
        let mut solo_active = BTreeSet::new();
        let mut queue = VecDeque::new();
        for (id, node) in &self.nodes {
            if node.solo && !node.muted {
                solo_active.insert(*id);
                queue.push_back(*id);
            }
        }
        while let Some(curr) = queue.pop_front() {
            if let Some(out_set) = self.outgoing.get(&curr) {
                for eid in out_set {
                    if let Some(edge) = self.edges.get(eid)
                        && edge.phase.participates_in_dsp()
                        && solo_active.insert(edge.target)
                    {
                        queue.push_back(edge.target);
                    }
                }
            }
        }
        self.nodes
            .iter()
            .map(|(id, n)| {
                (
                    *id,
                    !n.muted && (solo_active.contains(id) || n.kind == TrackNodeKind::MasterBus),
                )
            })
            .collect()
    }

    pub fn validate(&self) -> TopologyValidationReport {
        let sccs = self.find_sccs();
        let cycles = self.detect_cycles();
        let execution_plan = self.build_execution_plan();
        let reachable = self.master_reachable_nodes();
        let has_master = self.nodes.values().any(|n| n.kind.is_master_endpoint());
        let mut issues = Vec::new();
        if !has_master && !self.nodes.is_empty() && self.config.require_master_reachability {
            issues.push(TopologyIssue {
                code: TopologyIssueCode::NoMasterEndpoint,
                severity: TopologyIssueSeverity::Error,
                node_id: None,
                edge_id: None,
                message_zh: "当前路由矩阵缺少主母线或硬件输出端点".to_string(),
            });
        }
        let (mut max_fan_in, mut max_fan_out) = (0usize, 0usize);
        for (id, node) in &self.nodes {
            let fin = self.topology_in_degree(*id);
            let fout = self.topology_out_degree(*id);
            max_fan_in = max_fan_in.max(fin);
            max_fan_out = max_fan_out.max(fout);
            if self.config.enforce_fan_limits && fin * 10 >= self.config.limits.max_fan_in * 8 {
                issues.push(TopologyIssue {
                    code: TopologyIssueCode::NearFanLimit,
                    severity: TopologyIssueSeverity::Warning,
                    node_id: Some(*id),
                    edge_id: None,
                    message_zh: format!(
                        "节点 {} 入度 {} 接近上限 {}",
                        id, fin, self.config.limits.max_fan_in
                    ),
                });
            }
            if self.config.disallow_orphaned_buses && node.kind.is_bus() && fin == 0 && fout == 0 {
                issues.push(TopologyIssue {
                    code: TopologyIssueCode::OrphanedBus,
                    severity: TopologyIssueSeverity::Warning,
                    node_id: Some(*id),
                    edge_id: None,
                    message_zh: format!("母线 {} ({}) 为孤立空母线", id, node.name),
                });
            }
            if self.config.require_master_reachability
                && has_master
                && !node.kind.is_master_endpoint()
                && !reachable.contains(id)
            {
                issues.push(TopologyIssue {
                    code: TopologyIssueCode::MasterUnreachable,
                    severity: TopologyIssueSeverity::Warning,
                    node_id: Some(*id),
                    edge_id: None,
                    message_zh: format!("节点 {} ({}) 无法抵达主母线", id, node.name),
                });
            }
        }
        let mut seen_sends: BTreeSet<(NodeId, NodeId, RouteKind)> = BTreeSet::new();
        for (eid, edge) in &self.edges {
            if !edge.phase.participates_in_topology() {
                continue;
            }
            if edge
                .layout_map
                .source_layout
                .requires_fold_down(edge.layout_map.target_layout)
            {
                issues.push(TopologyIssue {
                    code: TopologyIssueCode::ChannelFoldDownLoss,
                    severity: TopologyIssueSeverity::Info,
                    node_id: Some(edge.source),
                    edge_id: Some(*eid),
                    message_zh: format!(
                        "边 {} 存在声道折叠：{} -> {}",
                        eid,
                        edge.layout_map.source_layout.label_zh(),
                        edge.layout_map.target_layout.label_zh()
                    ),
                });
            }
            if edge.kind.is_send() && !seen_sends.insert((edge.source, edge.target, edge.kind)) {
                issues.push(TopologyIssue {
                    code: TopologyIssueCode::DuplicateSendPath,
                    severity: TopologyIssueSeverity::Warning,
                    node_id: Some(edge.source),
                    edge_id: Some(*eid),
                    message_zh: format!(
                        "存在重复发送路由：{} -> {} ({})",
                        edge.source,
                        edge.target,
                        edge.kind.label_zh()
                    ),
                });
            }
            if let Some(target_node) = self.nodes.get(&edge.target)
                && edge.kind.is_send()
                && !target_node.kind.is_terminal_sink()
                && self.topology_out_degree(edge.target) == 0
                && !target_node.kind.is_master_endpoint()
            {
                issues.push(TopologyIssue {
                    code: TopologyIssueCode::DeadEndSend,
                    severity: TopologyIssueSeverity::Info,
                    node_id: Some(edge.target),
                    edge_id: Some(*eid),
                    message_zh: format!("发送目标 {} 为无下游出口的死端节点", edge.target),
                });
            }
            if let Some(comp) = execution_plan.edge_compensation_samples.get(eid)
                && *comp >= LATENCY_SKEW_WARN_SAMPLES
            {
                issues.push(TopologyIssue {
                    code: TopologyIssueCode::LatencySkewHigh,
                    severity: TopologyIssueSeverity::Warning,
                    node_id: Some(edge.target),
                    edge_id: Some(*eid),
                    message_zh: format!("边 {} 并行延迟补偿高达 {} 采样", eid, comp),
                });
            }
            if !edge.latency_compensated {
                issues.push(TopologyIssue {
                    code: TopologyIssueCode::UncompensatedBranch,
                    severity: TopologyIssueSeverity::Info,
                    node_id: Some(edge.source),
                    edge_id: Some(*eid),
                    message_zh: format!("边 {} 未启用自动延迟补偿", eid),
                });
            }
        }
        for cycle in &cycles {
            let sev = if cycle.is_delayed_safe {
                TopologyIssueSeverity::Warning
            } else {
                TopologyIssueSeverity::Error
            };
            issues.push(TopologyIssue {
                code: TopologyIssueCode::FeedbackCycle,
                severity: sev,
                node_id: cycle.nodes.first().copied(),
                edge_id: cycle.edges.first().copied(),
                message_zh: format!(
                    "检测到{}（{} 个节点，延迟 {} 采样，总增益 {:.2} dB）",
                    cycle.severity.label_zh(),
                    cycle.nodes.len(),
                    cycle.total_delay_samples,
                    cycle.total_gain_db
                ),
            });
            if cycle.total_gain_db > self.config.limits.max_feedback_gain_db + GAIN_EPSILON_DB {
                issues.push(TopologyIssue {
                    code: TopologyIssueCode::ExcessiveFeedbackGain,
                    severity: TopologyIssueSeverity::Error,
                    node_id: cycle.nodes.first().copied(),
                    edge_id: cycle.edges.first().copied(),
                    message_zh: format!(
                        "环路 {:#018x} 总增益 {:.2} dB 超过安全上限 {:.2} dB，存在爆音风险",
                        cycle.signature,
                        cycle.total_gain_db,
                        self.config.limits.max_feedback_gain_db
                    ),
                });
            }
        }
        let max_depth = execution_plan.waves.len();
        if self.config.enforce_depth_limit && max_depth > self.config.limits.max_depth {
            issues.push(TopologyIssue {
                code: TopologyIssueCode::DepthExceeded,
                severity: TopologyIssueSeverity::Error,
                node_id: None,
                edge_id: None,
                message_zh: format!(
                    "路由拓扑深度 {} 超过上限 {}",
                    max_depth, self.config.limits.max_depth
                ),
            });
        }
        let max_path_latency_samples =
            match execution_plan.pdc_delays_samples.values().copied().max() {
                Some(v) => v,
                None => 0,
            };
        let metrics = TopologyMetrics {
            node_count: self.nodes.len(),
            edge_count: self.edges.len(),
            active_edge_count: self
                .edges
                .values()
                .filter(|e| e.phase.participates_in_dsp())
                .count(),
            broken_edge_count: self
                .edges
                .values()
                .filter(|e| e.phase == EdgePhase::GuardBroken)
                .count(),
            suspended_edge_count: self
                .edges
                .values()
                .filter(|e| e.phase == EdgePhase::AutoSuspended)
                .count(),
            scc_count: sccs.len(),
            cyclic_scc_count: sccs.iter().filter(|s| s.is_cyclic()).count(),
            cycle_count: cycles.len(),
            max_depth,
            max_fan_in,
            max_fan_out,
            max_path_latency_samples,
            master_reachable_count: reachable.len(),
            master_reachability_ratio: if self.nodes.is_empty() {
                1.0
            } else {
                reachable.len() as f64 / self.nodes.len() as f64
            },
            feedback_risk_score: compute_feedback_risk_score(
                &cycles,
                self.config.limits.max_feedback_gain_db,
            ),
        };
        let is_valid = !issues
            .iter()
            .any(|i| i.severity == TopologyIssueSeverity::Error);
        let is_dsp_safe = cycles
            .iter()
            .all(|c| !c.severity.blocks_dsp() || c.is_delayed_safe);
        let suggested_breaks = if cycles.iter().any(|c| !c.is_delayed_safe)
            && self.config.policy != BreakPolicy::DenyCycle
        {
            self.plan_cycle_breaks().ok()
        } else {
            None
        };
        TopologyValidationReport {
            revision: self.revision,
            is_valid,
            is_dsp_safe,
            cycles,
            sccs,
            issues,
            metrics,
            execution_plan,
            suggested_breaks,
        }
    }

    fn validate_edge_static(
        &self,
        edge: &RoutingEdge,
        ignore_edge: Option<EdgeId>,
    ) -> Result<(), RoutingGuardError> {
        if self.edges.len() >= self.config.limits.max_edges && ignore_edge.is_none() {
            return Err(RoutingGuardError::EdgeLimitExceeded {
                current: self.edges.len() + 1,
                limit: self.config.limits.max_edges,
            });
        }
        if self.edges.contains_key(&edge.id) && ignore_edge != Some(edge.id) {
            return Err(RoutingGuardError::EdgeAlreadyExists(edge.id));
        }
        if edge.source == edge.target {
            return Err(RoutingGuardError::SelfLoopForbidden(edge.source));
        }
        let src_node = match self.nodes.get(&edge.source) {
            Some(n) => n,
            None => return Err(RoutingGuardError::NodeNotFound(edge.source)),
        };
        let dst_node = match self.nodes.get(&edge.target) {
            Some(n) => n,
            None => return Err(RoutingGuardError::NodeNotFound(edge.target)),
        };
        if src_node.caps.is_terminal_sink {
            return Err(RoutingGuardError::TerminalSinkSource(edge.source));
        }
        if dst_node.caps.is_source_only {
            return Err(RoutingGuardError::SourceOnlyTarget(edge.target));
        }
        if edge.kind.is_sidechain() && !dst_node.caps.accepts_sidechain {
            return Err(RoutingGuardError::SidechainNotAccepted(edge.target));
        }
        if edge.kind.is_main_output() && !dst_node.caps.accepts_main_output {
            return Err(RoutingGuardError::MainOutputNotAccepted(edge.target));
        }
        if !edge.gain_db.is_finite()
            || edge.gain_db < self.config.limits.min_gain_db
            || edge.gain_db > self.config.limits.max_gain_db
        {
            return Err(RoutingGuardError::InvalidGainValue(edge.gain_db));
        }
        if !edge.pan.is_finite() || edge.pan < -1.0 || edge.pan > 1.0 {
            return Err(RoutingGuardError::InvalidPanValue(edge.pan));
        }
        if self.config.enforce_channel_compatibility && !edge.layout_map.is_valid() {
            return Err(RoutingGuardError::ChannelLayoutMismatch {
                source: edge.layout_map.source_layout,
                target: edge.layout_map.target_layout,
            });
        }
        if self.config.disallow_duplicate_main_output && edge.kind.is_main_output() {
            let has_main = self.outgoing.get(&edge.source).is_some_and(|set| {
                set.iter().any(|eid| {
                    ignore_edge != Some(*eid)
                        && self.edges.get(eid).is_some_and(|e| {
                            e.kind.is_main_output() && e.phase.participates_in_topology()
                        })
                })
            });
            if has_main {
                return Err(RoutingGuardError::DuplicateMainOutput(edge.source));
            }
        }
        if self.config.enforce_fan_limits {
            let out_deg = self.topology_out_degree(edge.source);
            if out_deg >= self.config.limits.max_fan_out || out_deg >= src_node.caps.max_outputs {
                return Err(RoutingGuardError::FanOutLimitExceeded {
                    node: edge.source,
                    current: out_deg + 1,
                    limit: self
                        .config
                        .limits
                        .max_fan_out
                        .min(src_node.caps.max_outputs),
                });
            }
            let in_deg = self.topology_in_degree(edge.target);
            if in_deg >= self.config.limits.max_fan_in || in_deg >= dst_node.caps.max_inputs {
                return Err(RoutingGuardError::FanInLimitExceeded {
                    node: edge.target,
                    current: in_deg + 1,
                    limit: self.config.limits.max_fan_in.min(dst_node.caps.max_inputs),
                });
            }
        }
        Ok(())
    }

    fn pick_break_candidate(&self, cycle: &CyclePath) -> Result<BreakCandidate, RoutingGuardError> {
        let reachable = self.master_reachable_nodes();
        let mut candidates = Vec::new();
        for eid in &cycle.edges {
            let edge = match self.edges.get(eid) {
                Some(e) => e,
                None => continue,
            };
            if edge.break_protected {
                continue;
            }
            if self.config.preserve_locked_edges {
                let s_lock = self.nodes.get(&edge.source).is_some_and(|n| n.is_locked);
                let d_lock = self.nodes.get(&edge.target).is_some_and(|n| n.is_locked);
                if s_lock && d_lock {
                    continue;
                }
            }
            let (score, reason_code, reason_zh) = self.score_break_candidate(edge, &reachable);
            candidates.push(BreakCandidate {
                edge_id: edge.id,
                source: edge.source,
                target: edge.target,
                kind: edge.kind,
                reason_code,
                reason_zh,
                score,
            });
        }
        if candidates.is_empty() {
            return Err(RoutingGuardError::UnbreakableCycle {
                signature: cycle.signature,
                reason: "环路中所有边均受保护或两端节点已锁定".to_string(),
            });
        }
        candidates.sort_by(|a, b| {
            b.score
                .cmp(&a.score)
                .then_with(|| b.edge_id.cmp(&a.edge_id))
        });
        Ok(candidates.remove(0))
    }

    fn score_break_candidate(
        &self,
        edge: &RoutingEdge,
        reachable: &BTreeSet<NodeId>,
    ) -> (i64, BreakReasonCode, String) {
        let kind_w = i64::from(edge.kind.break_preference_weight());
        let prio_p = i64::from(edge.priority);
        let rev_b = edge.revision_added.0 as i64;
        match self.config.policy {
            BreakPolicy::BreakLowestPriority => (
                100_000 - prio_p * 10 + kind_w,
                BreakReasonCode::LowestPriorityEdge,
                format!(
                    "按最低优先级策略断开边 {}（优先级 {}）",
                    edge.id, edge.priority
                ),
            ),
            BreakPolicy::BreakNewestEdge => (
                rev_b * 1000 + kind_w,
                BreakReasonCode::NewestEdge,
                format!(
                    "按最新添加策略断开边 {}（版本 {}）",
                    edge.id, edge.revision_added
                ),
            ),
            BreakPolicy::BreakSidechainFirst => (
                if edge.kind.is_sidechain() { 50_000 } else { 0 } + kind_w * 10 - prio_p,
                BreakReasonCode::SidechainPreferred,
                format!(
                    "按侧链优先策略断开边 {}（{}）",
                    edge.id,
                    edge.kind.label_zh()
                ),
            ),
            BreakPolicy::BreakSendBeforeMain => (
                if edge.kind.is_main_output() {
                    0
                } else {
                    40_000
                } + kind_w * 10
                    - prio_p,
                BreakReasonCode::SendBeforeMain,
                format!(
                    "按优先断发送策略断开边 {}（{}）",
                    edge.id,
                    edge.kind.label_zh()
                ),
            ),
            BreakPolicy::PreserveMasterPath => (
                if reachable.contains(&edge.target) && edge.kind.is_main_output() {
                    -50_000
                } else {
                    20_000
                } + kind_w * 10
                    - prio_p,
                BreakReasonCode::PreserveMaster,
                format!("按保护主母线路径策略断开边 {}", edge.id),
            ),
            BreakPolicy::InsertExplicitDelay => (
                kind_w - prio_p,
                BreakReasonCode::InsertedDelayFallback,
                format!("显式延迟回退断开边 {}", edge.id),
            ),
            BreakPolicy::DenyCycle => (0, BreakReasonCode::PolicyDeny, "策略禁止环路".to_string()),
        }
    }

    fn compute_pdc_delays(
        &self,
        waves: &[Vec<NodeId>],
        is_complete_dag: bool,
    ) -> (BTreeMap<NodeId, u64>, BTreeMap<EdgeId, u64>) {
        let mut node_arrival = BTreeMap::new();
        let mut edge_comp = BTreeMap::new();
        if !is_complete_dag {
            for (id, n) in &self.nodes {
                node_arrival.insert(*id, n.latency_samples);
            }
            return (node_arrival, edge_comp);
        }
        for wave in waves {
            for nid in wave {
                let own = match self.nodes.get(nid) {
                    Some(n) => n.latency_samples,
                    None => 0,
                };
                let mut max_in = 0u64;
                let mut in_lat = Vec::new();
                if let Some(in_set) = self.incoming.get(nid) {
                    for eid in in_set {
                        if let Some(edge) = self.edges.get(eid)
                            && edge.phase.participates_in_topology()
                        {
                            let src_arr = match node_arrival.get(&edge.source) {
                                Some(v) => *v,
                                None => 0,
                            };
                            let total = src_arr.saturating_add(edge.delay_samples);
                            max_in = max_in.max(total);
                            in_lat.push((*eid, total, edge.latency_compensated));
                        }
                    }
                }
                for (eid, total, comp) in in_lat {
                    edge_comp.insert(
                        eid,
                        if comp {
                            max_in.saturating_sub(total)
                        } else {
                            0
                        },
                    );
                }
                node_arrival.insert(*nid, max_in.saturating_add(own));
            }
        }
        (node_arrival, edge_comp)
    }

    fn build_cycle_path(&self, edges: Vec<EdgeId>) -> CyclePath {
        let mut nodes = Vec::with_capacity(edges.len());
        let (mut total_gain_db, mut total_delay_samples) = (0.0, 0u64);
        let (mut has_sidechain, mut has_main_output, mut all_muted) = (false, false, true);
        for eid in &edges {
            if let Some(edge) = self.edges.get(eid) {
                nodes.push(edge.source);
                total_gain_db += edge.gain_db;
                total_delay_samples = total_delay_samples.saturating_add(edge.delay_samples);
                has_sidechain |= edge.kind.is_sidechain();
                has_main_output |= edge.kind.is_main_output();
                if edge.phase != EdgePhase::Muted {
                    all_muted = false;
                }
            }
        }
        let min_req = self.config.effective_min_feedback_delay();
        let is_delayed_safe = self.config.feedback_mode != DelayFeedbackMode::ForbidFeedback
            && total_delay_samples >= min_req
            && total_gain_db <= self.config.limits.max_feedback_gain_db + GAIN_EPSILON_DB;
        let severity = if all_muted {
            CycleSeverity::MutedDormantLoop
        } else if is_delayed_safe {
            CycleSeverity::ControllableFeedback
        } else if has_sidechain && !has_main_output {
            CycleSeverity::SidechainLoop
        } else if total_delay_samples > 0 && total_delay_samples < min_req {
            CycleSeverity::LatencyMisalignedLoop
        } else {
            CycleSeverity::FatalHardLoop
        };
        CyclePath {
            signature: compute_cycle_signature(&edges),
            edges,
            nodes,
            severity,
            total_gain_db,
            total_delay_samples,
            is_delayed_safe,
            has_sidechain,
            has_main_output,
        }
    }

    fn classify_scc_severity(&self, internal_edges: &[EdgeId], cyclic: bool) -> CycleSeverity {
        if !cyclic {
            return CycleSeverity::MutedDormantLoop;
        }
        let (mut all_muted, mut only_sc, mut total_delay) = (true, true, 0u64);
        for eid in internal_edges {
            if let Some(edge) = self.edges.get(eid) {
                if edge.phase != EdgePhase::Muted {
                    all_muted = false;
                }
                if !edge.kind.is_sidechain() {
                    only_sc = false;
                }
                total_delay = total_delay.saturating_add(edge.delay_samples);
            }
        }
        if all_muted {
            CycleSeverity::MutedDormantLoop
        } else if only_sc {
            CycleSeverity::SidechainLoop
        } else if self.config.feedback_mode != DelayFeedbackMode::ForbidFeedback
            && total_delay >= self.config.effective_min_feedback_delay()
        {
            CycleSeverity::ControllableFeedback
        } else {
            CycleSeverity::FatalHardLoop
        }
    }

    fn find_shortest_path_in_set(
        &self,
        start: NodeId,
        goal: NodeId,
        allowed: &BTreeSet<NodeId>,
        skip_edge: Option<EdgeId>,
    ) -> Option<Vec<EdgeId>> {
        let mut queue = VecDeque::new();
        let mut prev: BTreeMap<NodeId, (NodeId, EdgeId)> = BTreeMap::new();
        let mut visited = BTreeSet::new();
        visited.insert(start);
        queue.push_back(start);
        while let Some(curr) = queue.pop_front() {
            if let Some(out_set) = self.outgoing.get(&curr) {
                for eid in out_set {
                    if skip_edge == Some(*eid) {
                        continue;
                    }
                    let edge = match self.edges.get(eid) {
                        Some(e) if e.phase.participates_in_topology() => e,
                        _ => continue,
                    };
                    if !allowed.contains(&edge.target) {
                        continue;
                    }
                    if edge.target == goal {
                        let mut path = vec![*eid];
                        let mut cursor = curr;
                        while cursor != start {
                            match prev.get(&cursor) {
                                Some((p_node, p_edge)) => {
                                    path.push(*p_edge);
                                    cursor = *p_node;
                                }
                                None => break,
                            }
                        }
                        path.reverse();
                        return Some(path);
                    }
                    if visited.insert(edge.target) {
                        prev.insert(edge.target, (curr, *eid));
                        queue.push_back(edge.target);
                    }
                }
            }
        }
        None
    }

    fn missing_delay_for_edge(&self, edge_id: EdgeId, required_samples: u64) -> u64 {
        let mut max_missing = 0u64;
        for cycle in self.detect_cycles() {
            if cycle.edges.contains(&edge_id) && cycle.total_delay_samples < required_samples {
                max_missing =
                    max_missing.max(required_samples.saturating_sub(cycle.total_delay_samples));
            }
        }
        max_missing
    }

    fn topology_neighbors(&self, node_id: NodeId) -> Vec<NodeId> {
        let mut set = BTreeSet::new();
        if let Some(out_set) = self.outgoing.get(&node_id) {
            for eid in out_set {
                if let Some(edge) = self.edges.get(eid)
                    && edge.phase.participates_in_topology()
                {
                    set.insert(edge.target);
                }
            }
        }
        set.into_iter().collect()
    }

    fn topology_in_degree(&self, node_id: NodeId) -> usize {
        match self.incoming.get(&node_id) {
            Some(set) => set
                .iter()
                .filter(|eid| {
                    self.edges
                        .get(eid)
                        .is_some_and(|e| e.phase.participates_in_topology())
                })
                .count(),
            None => 0,
        }
    }

    fn topology_out_degree(&self, node_id: NodeId) -> usize {
        match self.outgoing.get(&node_id) {
            Some(set) => set
                .iter()
                .filter(|eid| {
                    self.edges
                        .get(eid)
                        .is_some_and(|e| e.phase.participates_in_topology())
                })
                .count(),
            None => 0,
        }
    }

    fn compare_nodes_for_schedule(&self, a: NodeId, b: NodeId) -> std::cmp::Ordering {
        match (self.nodes.get(&a), self.nodes.get(&b)) {
            (Some(x), Some(y)) => x
                .order_hint
                .cmp(&y.order_hint)
                .then_with(|| y.priority.cmp(&x.priority))
                .then_with(|| a.cmp(&b)),
            _ => a.cmp(&b),
        }
    }

    fn rebuild_adjacency(&mut self) {
        self.outgoing.clear();
        self.incoming.clear();
        for id in self.nodes.keys() {
            self.outgoing.insert(*id, BTreeSet::new());
            self.incoming.insert(*id, BTreeSet::new());
        }
        for (eid, edge) in &self.edges {
            self.outgoing.entry(edge.source).or_default().insert(*eid);
            self.incoming.entry(edge.target).or_default().insert(*eid);
        }
    }

    fn bump_revision(
        &mut self,
        action: AuditAction,
        node_id: Option<NodeId>,
        edge_id: Option<EdgeId>,
        detail_zh: String,
    ) {
        self.revision = self.revision.next();
        self.audit_log.push(AuditEntry {
            revision: self.revision,
            action,
            node_id,
            edge_id,
            detail_zh,
        });
    }
}

struct BreakCandidate {
    edge_id: EdgeId,
    source: NodeId,
    target: NodeId,
    kind: RouteKind,
    reason_code: BreakReasonCode,
    reason_zh: String,
    score: i64,
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for b in bytes {
        hash ^= u64::from(*b);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn compute_cycle_signature(edges: &[EdgeId]) -> u64 {
    if edges.is_empty() {
        return 0;
    }
    let mut min_pos = 0usize;
    for (idx, eid) in edges.iter().enumerate() {
        if *eid < edges[min_pos] {
            min_pos = idx;
        }
    }
    let mut hash = FNV_OFFSET_BASIS;
    for offset in 0..edges.len() {
        hash = fnv1a_update(
            hash,
            &edges[(min_pos + offset) % edges.len()].0.to_le_bytes(),
        );
    }
    hash
}

fn compute_snapshot_checksum(
    revision: MatrixRevision,
    nodes: &BTreeMap<NodeId, TrackNode>,
    edges: &BTreeMap<EdgeId, RoutingEdge>,
    next_node_seq: u64,
    next_edge_seq: u64,
) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    hash = fnv1a_update(hash, &revision.0.to_le_bytes());
    hash = fnv1a_update(hash, &next_node_seq.to_le_bytes());
    hash = fnv1a_update(hash, &next_edge_seq.to_le_bytes());
    hash = fnv1a_update(hash, &(nodes.len() as u64).to_le_bytes());
    for (id, node) in nodes {
        hash = fnv1a_update(hash, &id.0.to_le_bytes());
        hash = fnv1a_update(hash, node.name.as_bytes());
        hash = fnv1a_update(hash, &node.priority.to_le_bytes());
        hash = fnv1a_update(hash, &node.latency_samples.to_le_bytes());
        hash = fnv1a_update(
            hash,
            &[
                u8::from(node.muted),
                u8::from(node.solo),
                u8::from(node.is_locked),
            ],
        );
    }
    hash = fnv1a_update(hash, &(edges.len() as u64).to_le_bytes());
    for (id, edge) in edges {
        hash = fnv1a_update(hash, &id.0.to_le_bytes());
        hash = fnv1a_update(hash, &edge.source.0.to_le_bytes());
        hash = fnv1a_update(hash, &edge.target.0.to_le_bytes());
        hash = fnv1a_update(hash, &edge.gain_db.to_bits().to_le_bytes());
        hash = fnv1a_update(hash, &edge.delay_samples.to_le_bytes());
        hash = fnv1a_update(
            hash,
            &[
                edge.phase as u8,
                edge.kind as u8,
                u8::from(edge.break_protected),
            ],
        );
    }
    hash
}

fn compute_feedback_risk_score(cycles: &[CyclePath], max_feedback_gain_db: f64) -> u32 {
    let mut score: u32 = 0;
    for cycle in cycles {
        let base = match cycle.severity {
            CycleSeverity::MutedDormantLoop => 5,
            CycleSeverity::ControllableFeedback => 15,
            CycleSeverity::SidechainLoop => 35,
            CycleSeverity::LatencyMisalignedLoop => 60,
            CycleSeverity::FatalHardLoop => 80,
        };
        let penalty = if cycle.total_gain_db > max_feedback_gain_db + GAIN_EPSILON_DB {
            20
        } else {
            0
        };
        score = score.saturating_add(base + penalty);
    }
    score.min(100)
}

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::error::Error;
use std::fmt;

const DEFAULT_MAX_FOLDER_DEPTH: usize = 8;
const MAX_ALLOWED_FOLDER_DEPTH: usize = 32;
const DEFAULT_MAX_SENDS_PER_NODE: usize = 16;
const MAX_ALLOWED_SENDS_PER_NODE: usize = 64;
const DEFAULT_MAX_SIDECHAIN_HOPS: usize = 8;
const MAX_ALLOWED_SIDECHAIN_HOPS: usize = 32;
const DEFAULT_MAX_ROUTING_DEPTH: usize = 32;
const MAX_ALLOWED_ROUTING_DEPTH: usize = 128;
const DEFAULT_MAX_PDC_CHAIN_SAMPLES: u32 = 96_000;
const MIN_GAIN_DB: f64 = -144.0;
const MAX_GAIN_DB: f64 = 24.0;
const MAX_AUDIT_LOG_ENTRIES: usize = 256;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RouteId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TrackNodeKind {
    AudioTrack,
    InstrumentTrack,
    MidiTrack,
    FolderTrack,
    FolderBusTrack,
    GroupBus,
    AuxFxBus,
    VcaControlTrack,
    MasterBus,
    MonitorControlBus,
}

impl TrackNodeKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AudioTrack => "音频轨",
            Self::InstrumentTrack => "乐器轨",
            Self::MidiTrack => "MIDI 轨",
            Self::FolderTrack => "普通文件夹轨",
            Self::FolderBusTrack => "文件夹总线轨",
            Self::GroupBus => "编组总线",
            Self::AuxFxBus => "辅助效果总线",
            Self::VcaControlTrack => "VCA 控制轨",
            Self::MasterBus => "主输出总线",
            Self::MonitorControlBus => "监听控制总线",
        }
    }

    pub fn can_host_children(self) -> bool {
        matches!(self, Self::FolderTrack | Self::FolderBusTrack)
    }

    pub fn is_folder_summing_bus(self) -> bool {
        matches!(self, Self::FolderBusTrack)
    }

    pub fn carries_audio(self) -> bool {
        matches!(
            self,
            Self::AudioTrack
                | Self::InstrumentTrack
                | Self::FolderBusTrack
                | Self::GroupBus
                | Self::AuxFxBus
                | Self::MasterBus
                | Self::MonitorControlBus
        )
    }

    pub fn can_emit_audio(self) -> bool {
        matches!(
            self,
            Self::AudioTrack
                | Self::InstrumentTrack
                | Self::FolderBusTrack
                | Self::GroupBus
                | Self::AuxFxBus
                | Self::MasterBus
        )
    }

    pub fn can_receive_mix_bus_input(self) -> bool {
        matches!(
            self,
            Self::FolderBusTrack
                | Self::GroupBus
                | Self::AuxFxBus
                | Self::MasterBus
                | Self::MonitorControlBus
        )
    }

    pub fn can_receive_sidechain(self) -> bool {
        matches!(
            self,
            Self::AudioTrack
                | Self::InstrumentTrack
                | Self::FolderBusTrack
                | Self::GroupBus
                | Self::AuxFxBus
                | Self::MasterBus
        )
    }

    pub fn is_terminal_sink(self) -> bool {
        matches!(self, Self::MasterBus | Self::MonitorControlBus)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelLayout {
    Mono,
    Stereo,
    Surround51,
    Surround71,
    AmbisonicsFirstOrder,
}

impl ChannelLayout {
    pub fn channel_count(self) -> u8 {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
            Self::Surround51 => 6,
            Self::Surround71 => 8,
            Self::AmbisonicsFirstOrder => 4,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Mono => "单声道",
            Self::Stereo => "立体声",
            Self::Surround51 => "5.1 环绕声",
            Self::Surround71 => "7.1 环绕声",
            Self::AmbisonicsFirstOrder => "一阶全景声",
        }
    }

    pub fn is_compatible_with(self, target: Self) -> bool {
        if self == target {
            return true;
        }
        matches!(
            (self, target),
            (Self::Mono, Self::Stereo)
                | (Self::Mono, Self::Surround51)
                | (Self::Mono, Self::Surround71)
                | (Self::Stereo, Self::Surround51)
                | (Self::Stereo, Self::Surround71)
                | (Self::Surround51, Self::Surround71)
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RouteKind {
    MainOutput,
    PreFaderSend,
    PostFaderSend,
    SidechainKey,
    FolderImplicitSum,
    CueMonitorFeed,
}

impl RouteKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MainOutput => "主输出直连",
            Self::PreFaderSend => "推子前发送",
            Self::PostFaderSend => "推子后发送",
            Self::SidechainKey => "侧链键控输入",
            Self::FolderImplicitSum => "文件夹隐式汇流",
            Self::CueMonitorFeed => "监听返送馈送",
        }
    }

    pub fn is_send(self) -> bool {
        matches!(self, Self::PreFaderSend | Self::PostFaderSend)
    }

    pub fn is_explicit_user_creatable(self) -> bool {
        !matches!(self, Self::FolderImplicitSum)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TrackNode {
    pub id: NodeId,
    pub name: String,
    pub kind: TrackNodeKind,
    pub channel_layout: ChannelLayout,
    pub parent_folder: Option<NodeId>,
    pub latency_samples: u32,
    pub bypass_pdc: bool,
    pub frozen: bool,
    pub solo_safe: bool,
    pub muted: bool,
}

impl TrackNode {
    pub fn new(id: NodeId, name: impl Into<String>, kind: TrackNodeKind) -> Self {
        Self {
            id,
            name: name.into(),
            kind,
            channel_layout: ChannelLayout::Stereo,
            parent_folder: None,
            latency_samples: 0,
            bypass_pdc: false,
            frozen: false,
            solo_safe: false,
            muted: false,
        }
    }

    pub fn with_layout(mut self, layout: ChannelLayout) -> Self {
        self.channel_layout = layout;
        self
    }

    pub fn with_parent(mut self, parent_folder: NodeId) -> Self {
        self.parent_folder = Some(parent_folder);
        self
    }

    pub fn with_latency_samples(mut self, latency_samples: u32) -> Self {
        self.latency_samples = latency_samples;
        self
    }

    pub fn effective_pdc_samples(&self) -> u32 {
        if self.bypass_pdc {
            0
        } else {
            self.latency_samples
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct RoutingEdge {
    pub id: RouteId,
    pub source: NodeId,
    pub target: NodeId,
    pub kind: RouteKind,
    pub gain_db: f64,
    pub enabled: bool,
    pub delay_compensation_samples: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EffectiveEdge {
    pub route_id: Option<RouteId>,
    pub source: NodeId,
    pub target: NodeId,
    pub kind: RouteKind,
    pub enabled: bool,
    pub is_implicit: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoutingGuardPolicy {
    pub max_folder_depth: usize,
    pub max_sends_per_node: usize,
    pub max_sidechain_hops: usize,
    pub max_total_routing_depth: usize,
    pub max_pdc_chain_samples: u32,
    pub allow_cross_folder_sends: bool,
    pub require_folder_bus_implicit_sum: bool,
    pub enforce_channel_layout_compatibility: bool,
    pub allow_disabled_edge_cycles: bool,
}

impl Default for RoutingGuardPolicy {
    fn default() -> Self {
        Self::strict_studio()
    }
}

impl RoutingGuardPolicy {
    pub fn strict_studio() -> Self {
        Self {
            max_folder_depth: DEFAULT_MAX_FOLDER_DEPTH,
            max_sends_per_node: DEFAULT_MAX_SENDS_PER_NODE,
            max_sidechain_hops: DEFAULT_MAX_SIDECHAIN_HOPS,
            max_total_routing_depth: DEFAULT_MAX_ROUTING_DEPTH,
            max_pdc_chain_samples: DEFAULT_MAX_PDC_CHAIN_SAMPLES,
            allow_cross_folder_sends: true,
            require_folder_bus_implicit_sum: true,
            enforce_channel_layout_compatibility: false,
            allow_disabled_edge_cycles: false,
        }
    }

    pub fn live_low_latency() -> Self {
        Self {
            max_folder_depth: 4,
            max_sends_per_node: 8,
            max_sidechain_hops: 4,
            max_total_routing_depth: 16,
            max_pdc_chain_samples: 4_096,
            allow_cross_folder_sends: false,
            require_folder_bus_implicit_sum: true,
            enforce_channel_layout_compatibility: true,
            allow_disabled_edge_cycles: false,
        }
    }

    pub fn flexible_sound_design() -> Self {
        Self {
            max_folder_depth: 16,
            max_sends_per_node: 32,
            max_sidechain_hops: 16,
            max_total_routing_depth: 64,
            max_pdc_chain_samples: 240_000,
            allow_cross_folder_sends: true,
            require_folder_bus_implicit_sum: true,
            enforce_channel_layout_compatibility: false,
            allow_disabled_edge_cycles: false,
        }
    }

    pub fn validate(&self) -> Result<(), RoutingGuardError> {
        if self.max_folder_depth == 0 || self.max_folder_depth > MAX_ALLOWED_FOLDER_DEPTH {
            return Err(RoutingGuardError::InvalidPolicy(format!(
                "最大文件夹嵌套深度必须在 1..={} 范围内，当前为 {}",
                MAX_ALLOWED_FOLDER_DEPTH, self.max_folder_depth
            )));
        }
        if self.max_sends_per_node == 0 || self.max_sends_per_node > MAX_ALLOWED_SENDS_PER_NODE {
            return Err(RoutingGuardError::InvalidPolicy(format!(
                "单轨最大发送数量必须在 1..={} 范围内，当前为 {}",
                MAX_ALLOWED_SENDS_PER_NODE, self.max_sends_per_node
            )));
        }
        if self.max_sidechain_hops == 0 || self.max_sidechain_hops > MAX_ALLOWED_SIDECHAIN_HOPS {
            return Err(RoutingGuardError::InvalidPolicy(format!(
                "最大侧链跳数必须在 1..={} 范围内，当前为 {}",
                MAX_ALLOWED_SIDECHAIN_HOPS, self.max_sidechain_hops
            )));
        }
        if self.max_total_routing_depth < 2
            || self.max_total_routing_depth > MAX_ALLOWED_ROUTING_DEPTH
        {
            return Err(RoutingGuardError::InvalidPolicy(format!(
                "最大总线路由链路深度必须在 2..={} 范围内，当前为 {}",
                MAX_ALLOWED_ROUTING_DEPTH, self.max_total_routing_depth
            )));
        }
        if self.max_pdc_chain_samples == 0 {
            return Err(RoutingGuardError::InvalidPolicy(
                "最大延迟补偿链路预算必须大于 0 采样点".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnregisterFolderMode {
    RejectIfHasChildren,
    PromoteChildrenToGrandparent,
    DissolveSubtree,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnregisterReport {
    pub removed_nodes: Vec<NodeId>,
    pub promoted_children: Vec<NodeId>,
    pub removed_routes: Vec<RouteId>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReparentOutcome {
    pub node: NodeId,
    pub previous_parent: Option<NodeId>,
    pub new_parent: Option<NodeId>,
    pub new_depth: usize,
    pub enclosing_folder_bus: Option<NodeId>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum RoutingMutationOp {
    RegisterNode(TrackNode),
    ReparentNode {
        node_id: NodeId,
        new_parent: Option<NodeId>,
    },
    AddRoute {
        source: NodeId,
        target: NodeId,
        kind: RouteKind,
        gain_db: f64,
        enabled: bool,
    },
    RemoveRoute(RouteId),
    SetRouteEnabled {
        route_id: RouteId,
        enabled: bool,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuardCheckVerdict {
    pub allowed: bool,
    pub message_zh: String,
    pub cycle_path: Vec<NodeId>,
    pub involves_implicit_folder_sum: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BatchOpOutcome {
    pub op_index: usize,
    pub succeeded: bool,
    pub detail_zh: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BatchValidationReport {
    pub all_valid: bool,
    pub outcomes: Vec<BatchOpOutcome>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BatchApplyReport {
    pub applied_count: usize,
    pub created_routes: Vec<RouteId>,
    pub revision: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TopologicalSchedule {
    pub ordered_nodes: Vec<NodeId>,
    pub parallel_tiers: Vec<Vec<NodeId>>,
    pub max_chain_depth: usize,
    pub max_pdc_samples: u32,
    pub node_pdc_totals: BTreeMap<NodeId, u32>,
    pub critical_path: Vec<NodeId>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReachabilityReport {
    pub reachable: bool,
    pub shortest_path: Vec<NodeId>,
    pub hop_count: usize,
    pub uses_implicit_folder_sum: bool,
    pub uses_sidechain: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuardAuditRecord {
    pub revision: u64,
    pub accepted: bool,
    pub action_zh: String,
    pub detail_zh: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GraphIntegrityReport {
    pub valid: bool,
    pub node_count: usize,
    pub explicit_route_count: usize,
    pub implicit_folder_sum_count: usize,
    pub max_folder_depth_observed: usize,
    pub max_routing_depth_observed: usize,
    pub max_pdc_samples_observed: u32,
    pub orphaned_audio_sources: Vec<NodeId>,
    pub violations_zh: Vec<String>,
    pub checksum_fnv1a64: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TopologySummary {
    pub revision: u64,
    pub total_nodes: usize,
    pub folder_count: usize,
    pub folder_bus_count: usize,
    pub bus_count: usize,
    pub explicit_route_count: usize,
    pub implicit_route_count: usize,
    pub checksum_fnv1a64: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum RoutingGuardError {
    InvalidPolicy(String),
    DuplicateNodeId(NodeId),
    NodeNotFound(NodeId),
    RouteNotFound(RouteId),
    EmptyNodeName(NodeId),
    NonFolderParent {
        child: NodeId,
        parent: NodeId,
        parent_kind: TrackNodeKind,
    },
    MasterOrMonitorCannotBeNested {
        node: NodeId,
        kind: TrackNodeKind,
    },
    FolderSelfParent(NodeId),
    FolderHierarchyCycle {
        node: NodeId,
        target_parent: NodeId,
        cycle_path: Vec<NodeId>,
    },
    FolderDepthExceeded {
        node: NodeId,
        depth: usize,
        limit: usize,
    },
    FolderHasChildren {
        folder: NodeId,
        child_count: usize,
    },
    SelfRoutingForbidden(NodeId),
    ImplicitRouteNotDirectlyCreatable,
    InvalidSourceRole {
        source: NodeId,
        source_kind: TrackNodeKind,
        route_kind: RouteKind,
    },
    InvalidTargetRole {
        target: NodeId,
        target_kind: TrackNodeKind,
        route_kind: RouteKind,
    },
    DuplicateRoute {
        source: NodeId,
        target: NodeId,
        kind: RouteKind,
    },
    MainOutputAlreadyExists {
        source: NodeId,
        existing_route: RouteId,
    },
    SendLimitExceeded {
        source: NodeId,
        count: usize,
        limit: usize,
    },
    InvalidGainDb {
        gain_db: f64,
    },
    CrossFolderSendForbidden {
        source: NodeId,
        target: NodeId,
    },
    ChannelLayoutMismatch {
        source: NodeId,
        source_layout: ChannelLayout,
        target: NodeId,
        target_layout: ChannelLayout,
    },
    RoutingCycleDetected {
        source: NodeId,
        target: NodeId,
        kind: RouteKind,
        cycle_path: Vec<NodeId>,
        involves_implicit_folder_sum: bool,
    },
    ReparentCreatesRoutingCycle {
        node: NodeId,
        new_parent: NodeId,
        cycle_path: Vec<NodeId>,
    },
    RoutingDepthExceeded {
        depth: usize,
        limit: usize,
    },
    SidechainHopsExceeded {
        hops: usize,
        limit: usize,
    },
    PdcLatencyBudgetExceeded {
        node: NodeId,
        total_samples: u32,
        limit_samples: u32,
    },
    BatchOperationFailed {
        op_index: usize,
        reason_zh: String,
    },
}

impl RoutingGuardError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidPolicy(detail) => format!("路由防护策略参数无效：{}", detail),
            Self::DuplicateNodeId(id) => format!("轨道或总线节点编号重复：节点 {}", id.0),
            Self::NodeNotFound(id) => format!("未找到指定的轨道或总线节点：节点 {}", id.0),
            Self::RouteNotFound(id) => format!("未找到指定的路由连接：路由 {}", id.0),
            Self::EmptyNodeName(id) => format!("节点名称不能为空：节点 {}", id.0),
            Self::NonFolderParent {
                child,
                parent,
                parent_kind,
            } => format!(
                "节点 {} 无法挂载到非文件夹父节点 {}（类型为{}）",
                child.0,
                parent.0,
                parent_kind.label_zh()
            ),
            Self::MasterOrMonitorCannotBeNested { node, kind } => format!(
                "终端总线节点 {}（{}）禁止放入任何轨道文件夹中",
                node.0,
                kind.label_zh()
            ),
            Self::FolderSelfParent(id) => {
                format!("文件夹节点 {} 禁止将自身设为父文件夹", id.0)
            }
            Self::FolderHierarchyCycle {
                node,
                target_parent,
                cycle_path,
            } => format!(
                "将节点 {} 移动到文件夹 {} 会导致文件夹层级环路：{}",
                node.0,
                target_parent.0,
                format_node_path(cycle_path)
            ),
            Self::FolderDepthExceeded { node, depth, limit } => format!(
                "节点 {} 所在文件夹嵌套深度为 {}，超出上限 {}",
                node.0, depth, limit
            ),
            Self::FolderHasChildren {
                folder,
                child_count,
            } => format!(
                "文件夹节点 {} 仍包含 {} 个子节点，当前删除模式禁止直接移除",
                folder.0, child_count
            ),
            Self::SelfRoutingForbidden(id) => {
                format!("禁止节点 {} 建立指向自身的音频或侧链自环路由", id.0)
            }
            Self::ImplicitRouteNotDirectlyCreatable => {
                "文件夹隐式汇流边由文件夹层级自动推导，禁止手动直接创建".to_string()
            }
            Self::InvalidSourceRole {
                source,
                source_kind,
                route_kind,
            } => format!(
                "源节点 {}（{}）不支持发起{}路由",
                source.0,
                source_kind.label_zh(),
                route_kind.label_zh()
            ),
            Self::InvalidTargetRole {
                target,
                target_kind,
                route_kind,
            } => format!(
                "目标节点 {}（{}）不支持接收{}路由",
                target.0,
                target_kind.label_zh(),
                route_kind.label_zh()
            ),
            Self::DuplicateRoute {
                source,
                target,
                kind,
            } => format!(
                "节点 {} 到节点 {} 已存在同类型的{}路由，禁止重复创建",
                source.0,
                target.0,
                kind.label_zh()
            ),
            Self::MainOutputAlreadyExists {
                source,
                existing_route,
            } => format!(
                "节点 {} 已存在主输出直连路由（路由 {}），每个节点仅允许一条主输出",
                source.0, existing_route.0
            ),
            Self::SendLimitExceeded {
                source,
                count,
                limit,
            } => format!(
                "节点 {} 当前发送路由数量为 {}，已达到上限 {}",
                source.0, count, limit
            ),
            Self::InvalidGainDb { gain_db } => format!(
                "路由增益值无效：{} dB，必须为有限值且位于 {}..={} dB 区间",
                gain_db, MIN_GAIN_DB, MAX_GAIN_DB
            ),
            Self::CrossFolderSendForbidden { source, target } => format!(
                "当前策略禁止跨文件夹直接发送：节点 {} 无法发送至不同文件夹内的节点 {}",
                source.0, target.0
            ),
            Self::ChannelLayoutMismatch {
                source,
                source_layout,
                target,
                target_layout,
            } => format!(
                "声道布局不兼容：源节点 {}（{}）无法直连至目标节点 {}（{}）",
                source.0,
                source_layout.label_zh(),
                target.0,
                target_layout.label_zh()
            ),
            Self::RoutingCycleDetected {
                source,
                target,
                kind,
                cycle_path,
                involves_implicit_folder_sum,
            } => {
                if *involves_implicit_folder_sum {
                    format!(
                        "检测到包含文件夹隐式汇流的反馈环路：新增节点 {} 到节点 {} 的{}会形成闭环 {}",
                        source.0,
                        target.0,
                        kind.label_zh(),
                        format_node_path(cycle_path)
                    )
                } else {
                    format!(
                        "检测到总线路由反馈环路：新增节点 {} 到节点 {} 的{}会形成闭环 {}",
                        source.0,
                        target.0,
                        kind.label_zh(),
                        format_node_path(cycle_path)
                    )
                }
            }
            Self::ReparentCreatesRoutingCycle {
                node,
                new_parent,
                cycle_path,
            } => format!(
                "将节点 {} 移入文件夹总线 {} 会通过隐式汇流触发音频反馈环路：{}",
                node.0,
                new_parent.0,
                format_node_path(cycle_path)
            ),
            Self::RoutingDepthExceeded { depth, limit } => {
                format!("音频路由链路深度达到 {}，超出最大允许深度 {}", depth, limit)
            }
            Self::SidechainHopsExceeded { hops, limit } => {
                format!("连续侧链级联跳数达到 {}，超出最大允许跳数 {}", hops, limit)
            }
            Self::PdcLatencyBudgetExceeded {
                node,
                total_samples,
                limit_samples,
            } => format!(
                "节点 {} 所在路径累计延迟补偿为 {} 采样点，超出预算上限 {} 采样点",
                node.0, total_samples, limit_samples
            ),
            Self::BatchOperationFailed {
                op_index,
                reason_zh,
            } => format!(
                "批量路由事务在第 {} 步失败并已完整回滚：{}",
                op_index + 1,
                reason_zh
            ),
        }
    }
}

impl fmt::Display for RoutingGuardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for RoutingGuardError {}

fn format_node_path(path: &[NodeId]) -> String {
    let mut out = String::new();
    for (idx, node) in path.iter().enumerate() {
        if idx > 0 {
            out.push_str(" -> ");
        }
        out.push_str(&format!("#{}", node.0));
    }
    out
}

#[derive(Clone, Debug)]
pub struct FolderBusRoutingGuard {
    policy: RoutingGuardPolicy,
    nodes: BTreeMap<NodeId, TrackNode>,
    routes: BTreeMap<RouteId, RoutingEdge>,
    next_route_id: u64,
    revision: u64,
    audit_log: Vec<GuardAuditRecord>,
}

impl FolderBusRoutingGuard {
    pub fn new(policy: RoutingGuardPolicy) -> Result<Self, RoutingGuardError> {
        policy.validate()?;
        Ok(Self {
            policy,
            nodes: BTreeMap::new(),
            routes: BTreeMap::new(),
            next_route_id: 1,
            revision: 0,
            audit_log: Vec::new(),
        })
    }

    pub fn policy(&self) -> &RoutingGuardPolicy {
        &self.policy
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn nodes(&self) -> &BTreeMap<NodeId, TrackNode> {
        &self.nodes
    }

    pub fn routes(&self) -> &BTreeMap<RouteId, RoutingEdge> {
        &self.routes
    }

    pub fn audit_log(&self) -> &[GuardAuditRecord] {
        &self.audit_log
    }

    pub fn get_node(&self, id: NodeId) -> Option<&TrackNode> {
        self.nodes.get(&id)
    }

    pub fn get_route(&self, id: RouteId) -> Option<&RoutingEdge> {
        self.routes.get(&id)
    }

    fn record_audit(&mut self, accepted: bool, action_zh: &str, detail_zh: String) {
        if self.audit_log.len() >= MAX_AUDIT_LOG_ENTRIES {
            let overflow = self.audit_log.len() + 1 - MAX_AUDIT_LOG_ENTRIES;
            self.audit_log.drain(0..overflow);
        }
        self.audit_log.push(GuardAuditRecord {
            revision: self.revision,
            accepted,
            action_zh: action_zh.to_string(),
            detail_zh,
        });
    }

    pub fn register_node(&mut self, node: TrackNode) -> Result<(), RoutingGuardError> {
        if node.name.trim().is_empty() {
            let err = RoutingGuardError::EmptyNodeName(node.id);
            self.record_audit(false, "注册节点", err.message_zh());
            return Err(err);
        }
        if self.nodes.contains_key(&node.id) {
            let err = RoutingGuardError::DuplicateNodeId(node.id);
            self.record_audit(false, "注册节点", err.message_zh());
            return Err(err);
        }
        if let Some(parent_id) = node.parent_folder {
            if let Err(err) = self.validate_parent_assignment(node.id, node.kind, parent_id) {
                self.record_audit(false, "注册节点", err.message_zh());
                return Err(err);
            }
        }
        let mut candidate = self.clone();
        candidate.nodes.insert(node.id, node.clone());
        if let Err(err) = candidate.verify_depth_and_pdc_limits() {
            self.record_audit(false, "注册节点", err.message_zh());
            return Err(err);
        }
        self.nodes.insert(node.id, node.clone());
        self.revision += 1;
        self.record_audit(
            true,
            "注册节点",
            format!("已注册节点 {}（{}）", node.id.0, node.kind.label_zh()),
        );
        Ok(())
    }

    pub fn unregister_node(
        &mut self,
        id: NodeId,
        mode: UnregisterFolderMode,
    ) -> Result<UnregisterReport, RoutingGuardError> {
        let target_node = match self.nodes.get(&id) {
            Some(n) => n.clone(),
            None => {
                let err = RoutingGuardError::NodeNotFound(id);
                self.record_audit(false, "移除节点", err.message_zh());
                return Err(err);
            }
        };

        let direct_children: Vec<NodeId> = self
            .nodes
            .values()
            .filter(|n| n.parent_folder == Some(id))
            .map(|n| n.id)
            .collect();

        let mut removed_nodes = Vec::new();
        let mut promoted_children = Vec::new();

        match mode {
            UnregisterFolderMode::RejectIfHasChildren => {
                if !direct_children.is_empty() {
                    let err = RoutingGuardError::FolderHasChildren {
                        folder: id,
                        child_count: direct_children.len(),
                    };
                    self.record_audit(false, "移除节点", err.message_zh());
                    return Err(err);
                }
                removed_nodes.push(id);
            }
            UnregisterFolderMode::PromoteChildrenToGrandparent => {
                let grandparent = target_node.parent_folder;
                let mut candidate = self.clone();
                for child_id in &direct_children {
                    if let Some(child) = candidate.nodes.get_mut(child_id) {
                        child.parent_folder = grandparent;
                    }
                }
                candidate.nodes.remove(&id);
                candidate
                    .routes
                    .retain(|_, r| r.source != id && r.target != id);
                if let Err(err) = candidate.verify_no_cycles_and_limits() {
                    self.record_audit(false, "移除节点", err.message_zh());
                    return Err(err);
                }
                for child_id in direct_children {
                    if let Some(child) = self.nodes.get_mut(&child_id) {
                        child.parent_folder = grandparent;
                        promoted_children.push(child_id);
                    }
                }
                removed_nodes.push(id);
            }
            UnregisterFolderMode::DissolveSubtree => {
                let subtree = self.find_subtree_members(id)?;
                removed_nodes.push(id);
                for member in subtree {
                    removed_nodes.push(member);
                }
            }
        }

        let remove_set: BTreeSet<NodeId> = removed_nodes.iter().copied().collect();
        for node_id in &removed_nodes {
            self.nodes.remove(node_id);
        }

        let mut removed_routes = Vec::new();
        let route_ids: Vec<RouteId> = self.routes.keys().copied().collect();
        for rid in route_ids {
            let should_remove = match self.routes.get(&rid) {
                Some(r) => remove_set.contains(&r.source) || remove_set.contains(&r.target),
                None => false,
            };
            if should_remove {
                self.routes.remove(&rid);
                removed_routes.push(rid);
            }
        }

        self.revision += 1;
        self.record_audit(
            true,
            "移除节点",
            format!(
                "已移除 {} 个节点，提升 {} 个子节点，清理 {} 条关联路由",
                removed_nodes.len(),
                promoted_children.len(),
                removed_routes.len()
            ),
        );
        Ok(UnregisterReport {
            removed_nodes,
            promoted_children,
            removed_routes,
        })
    }

    pub fn reparent_node(
        &mut self,
        node_id: NodeId,
        new_parent: Option<NodeId>,
    ) -> Result<ReparentOutcome, RoutingGuardError> {
        let existing = match self.nodes.get(&node_id) {
            Some(n) => n.clone(),
            None => {
                let err = RoutingGuardError::NodeNotFound(node_id);
                self.record_audit(false, "调整文件夹层级", err.message_zh());
                return Err(err);
            }
        };

        if let Some(parent_id) = new_parent {
            if let Err(err) = self.validate_parent_assignment(node_id, existing.kind, parent_id) {
                self.record_audit(false, "调整文件夹层级", err.message_zh());
                return Err(err);
            }
            if let Some(cycle_path) = self.detect_folder_cycle_if_reparented(node_id, parent_id) {
                let err = RoutingGuardError::FolderHierarchyCycle {
                    node: node_id,
                    target_parent: parent_id,
                    cycle_path,
                };
                self.record_audit(false, "调整文件夹层级", err.message_zh());
                return Err(err);
            }
        }

        let mut candidate = self.clone();
        if let Some(node_mut) = candidate.nodes.get_mut(&node_id) {
            node_mut.parent_folder = new_parent;
        }

        let new_depth = candidate.compute_folder_depth(node_id)?;
        let subtree = candidate.find_subtree_members(node_id)?;
        for member in &subtree {
            let member_depth = candidate.compute_folder_depth(*member)?;
            if member_depth > candidate.policy.max_folder_depth {
                let err = RoutingGuardError::FolderDepthExceeded {
                    node: *member,
                    depth: member_depth,
                    limit: candidate.policy.max_folder_depth,
                };
                self.record_audit(false, "调整文件夹层级", err.message_zh());
                return Err(err);
            }
        }

        if let Some(cycle_path) = candidate.find_any_routing_cycle() {
            let parent_id = match new_parent {
                Some(pid) => pid,
                None => node_id,
            };
            let err = RoutingGuardError::ReparentCreatesRoutingCycle {
                node: node_id,
                new_parent: parent_id,
                cycle_path,
            };
            self.record_audit(false, "调整文件夹层级", err.message_zh());
            return Err(err);
        }

        if let Err(err) = candidate.verify_depth_and_pdc_limits() {
            self.record_audit(false, "调整文件夹层级", err.message_zh());
            return Err(err);
        }

        if let Some(node_mut) = self.nodes.get_mut(&node_id) {
            node_mut.parent_folder = new_parent;
        }
        let enclosing_folder_bus = self.nearest_enclosing_folder_bus(node_id);
        self.revision += 1;
        self.record_audit(
            true,
            "调整文件夹层级",
            format!("已将节点 {} 调整至新父节点 {:?}", node_id.0, new_parent),
        );

        Ok(ReparentOutcome {
            node: node_id,
            previous_parent: existing.parent_folder,
            new_parent,
            new_depth,
            enclosing_folder_bus,
        })
    }

    pub fn add_route(
        &mut self,
        source: NodeId,
        target: NodeId,
        kind: RouteKind,
        gain_db: f64,
        enabled: bool,
    ) -> Result<RouteId, RoutingGuardError> {
        let edge_id = RouteId(self.next_route_id);
        if let Err(err) = self.validate_new_route(source, target, kind, gain_db, enabled, edge_id) {
            self.record_audit(false, "新增路由", err.message_zh());
            return Err(err);
        }

        let delay_compensation_samples = self
            .nodes
            .get(&source)
            .map_or(0, |n| n.effective_pdc_samples());

        let edge = RoutingEdge {
            id: edge_id,
            source,
            target,
            kind,
            gain_db,
            enabled,
            delay_compensation_samples,
        };
        self.routes.insert(edge_id, edge);
        self.next_route_id += 1;
        self.revision += 1;
        self.record_audit(
            true,
            "新增路由",
            format!(
                "已创建路由 {}：节点 {} -> 节点 {}（{}）",
                edge_id.0,
                source.0,
                target.0,
                kind.label_zh()
            ),
        );
        Ok(edge_id)
    }

    pub fn remove_route(&mut self, route_id: RouteId) -> Result<RoutingEdge, RoutingGuardError> {
        let removed = match self.routes.remove(&route_id) {
            Some(r) => r,
            None => {
                let err = RoutingGuardError::RouteNotFound(route_id);
                self.record_audit(false, "移除路由", err.message_zh());
                return Err(err);
            }
        };
        self.revision += 1;
        self.record_audit(
            true,
            "移除路由",
            format!(
                "已移除路由 {}（节点 {} -> 节点 {}）",
                route_id.0, removed.source.0, removed.target.0
            ),
        );
        Ok(removed)
    }

    pub fn set_route_enabled(
        &mut self,
        route_id: RouteId,
        enabled: bool,
    ) -> Result<(), RoutingGuardError> {
        let existing = match self.routes.get(&route_id) {
            Some(r) => r.clone(),
            None => {
                let err = RoutingGuardError::RouteNotFound(route_id);
                self.record_audit(false, "切换路由状态", err.message_zh());
                return Err(err);
            }
        };

        if enabled && !existing.enabled {
            let mut candidate = self.clone();
            if let Some(edge_mut) = candidate.routes.get_mut(&route_id) {
                edge_mut.enabled = true;
            }
            if let Some((cycle_path, involves_implicit)) =
                candidate.detect_cycle_for_edge(existing.source, existing.target)
            {
                let err = RoutingGuardError::RoutingCycleDetected {
                    source: existing.source,
                    target: existing.target,
                    kind: existing.kind,
                    cycle_path,
                    involves_implicit_folder_sum: involves_implicit,
                };
                self.record_audit(false, "切换路由状态", err.message_zh());
                return Err(err);
            }
            if let Err(err) = candidate.verify_depth_and_pdc_limits() {
                self.record_audit(false, "切换路由状态", err.message_zh());
                return Err(err);
            }
        }

        if let Some(edge_mut) = self.routes.get_mut(&route_id) {
            edge_mut.enabled = enabled;
        }
        self.revision += 1;
        self.record_audit(
            true,
            "切换路由状态",
            format!(
                "路由 {} 已设置为{}",
                route_id.0,
                if enabled { "启用" } else { "禁用" }
            ),
        );
        Ok(())
    }

    pub fn dry_run_add_route(
        &self,
        source: NodeId,
        target: NodeId,
        kind: RouteKind,
        gain_db: f64,
        enabled: bool,
    ) -> GuardCheckVerdict {
        let probe_id = RouteId(self.next_route_id);
        match self.validate_new_route(source, target, kind, gain_db, enabled, probe_id) {
            Ok(()) => GuardCheckVerdict {
                allowed: true,
                message_zh: format!(
                    "预检通过：允许建立节点 {} 到节点 {} 的{}路由",
                    source.0,
                    target.0,
                    kind.label_zh()
                ),
                cycle_path: Vec::new(),
                involves_implicit_folder_sum: false,
            },
            Err(err) => {
                let (cycle_path, involves_implicit_folder_sum) = match &err {
                    RoutingGuardError::RoutingCycleDetected {
                        cycle_path,
                        involves_implicit_folder_sum,
                        ..
                    } => (cycle_path.clone(), *involves_implicit_folder_sum),
                    _ => (Vec::new(), false),
                };
                GuardCheckVerdict {
                    allowed: false,
                    message_zh: err.message_zh(),
                    cycle_path,
                    involves_implicit_folder_sum,
                }
            }
        }
    }

    pub fn dry_run_reparent(
        &self,
        node_id: NodeId,
        new_parent: Option<NodeId>,
    ) -> GuardCheckVerdict {
        let mut probe = self.clone();
        match probe.reparent_node(node_id, new_parent) {
            Ok(outcome) => GuardCheckVerdict {
                allowed: true,
                message_zh: format!(
                    "预检通过：节点 {} 可安全调整至新深度 {}",
                    outcome.node.0, outcome.new_depth
                ),
                cycle_path: Vec::new(),
                involves_implicit_folder_sum: false,
            },
            Err(err) => {
                let (cycle_path, involves_implicit_folder_sum) = match &err {
                    RoutingGuardError::FolderHierarchyCycle { cycle_path, .. } => {
                        (cycle_path.clone(), false)
                    }
                    RoutingGuardError::ReparentCreatesRoutingCycle { cycle_path, .. } => {
                        (cycle_path.clone(), true)
                    }
                    _ => (Vec::new(), false),
                };
                GuardCheckVerdict {
                    allowed: false,
                    message_zh: err.message_zh(),
                    cycle_path,
                    involves_implicit_folder_sum,
                }
            }
        }
    }

    pub fn dry_run_batch_plan(&self, ops: &[RoutingMutationOp]) -> BatchValidationReport {
        let mut probe = self.clone();
        let mut outcomes = Vec::with_capacity(ops.len());
        let mut all_valid = true;

        for (idx, op) in ops.iter().enumerate() {
            let res = probe.apply_single_op(op);
            match res {
                Ok(_) => outcomes.push(BatchOpOutcome {
                    op_index: idx,
                    succeeded: true,
                    detail_zh: format!("第 {} 步预检通过", idx + 1),
                }),
                Err(err) => {
                    all_valid = false;
                    outcomes.push(BatchOpOutcome {
                        op_index: idx,
                        succeeded: false,
                        detail_zh: err.message_zh(),
                    });
                }
            }
        }

        BatchValidationReport {
            all_valid,
            outcomes,
        }
    }

    pub fn apply_batch_atomic(
        &mut self,
        ops: &[RoutingMutationOp],
    ) -> Result<BatchApplyReport, RoutingGuardError> {
        let mut candidate = self.clone();
        let mut created_routes = Vec::new();

        for (idx, op) in ops.iter().enumerate() {
            match candidate.apply_single_op(op) {
                Ok(maybe_route) => {
                    if let Some(rid) = maybe_route {
                        created_routes.push(rid);
                    }
                }
                Err(err) => {
                    let wrapped = RoutingGuardError::BatchOperationFailed {
                        op_index: idx,
                        reason_zh: err.message_zh(),
                    };
                    self.record_audit(false, "批量事务提交", wrapped.message_zh());
                    return Err(wrapped);
                }
            }
        }

        *self = candidate;
        Ok(BatchApplyReport {
            applied_count: ops.len(),
            created_routes,
            revision: self.revision,
        })
    }

    fn apply_single_op(
        &mut self,
        op: &RoutingMutationOp,
    ) -> Result<Option<RouteId>, RoutingGuardError> {
        match op {
            RoutingMutationOp::RegisterNode(node) => {
                self.register_node(node.clone())?;
                Ok(None)
            }
            RoutingMutationOp::ReparentNode {
                node_id,
                new_parent,
            } => {
                self.reparent_node(*node_id, *new_parent)?;
                Ok(None)
            }
            RoutingMutationOp::AddRoute {
                source,
                target,
                kind,
                gain_db,
                enabled,
            } => {
                let rid = self.add_route(*source, *target, *kind, *gain_db, *enabled)?;
                Ok(Some(rid))
            }
            RoutingMutationOp::RemoveRoute(route_id) => {
                self.remove_route(*route_id)?;
                Ok(None)
            }
            RoutingMutationOp::SetRouteEnabled { route_id, enabled } => {
                self.set_route_enabled(*route_id, *enabled)?;
                Ok(None)
            }
        }
    }

    pub fn effective_audio_edges(&self) -> Vec<EffectiveEdge> {
        let mut edges = Vec::new();
        let mut explicit_main_sources = BTreeSet::new();

        for route in self.routes.values() {
            if route.kind == RouteKind::MainOutput {
                explicit_main_sources.insert(route.source);
            }
            edges.push(EffectiveEdge {
                route_id: Some(route.id),
                source: route.source,
                target: route.target,
                kind: route.kind,
                enabled: route.enabled,
                is_implicit: false,
            });
        }

        if self.policy.require_folder_bus_implicit_sum {
            for node in self.nodes.values() {
                if !node.kind.can_emit_audio() || node.kind.is_terminal_sink() {
                    continue;
                }
                if explicit_main_sources.contains(&node.id) {
                    continue;
                }
                if let Some(folder_bus_id) = self.nearest_enclosing_folder_bus(node.id) {
                    edges.push(EffectiveEdge {
                        route_id: None,
                        source: node.id,
                        target: folder_bus_id,
                        kind: RouteKind::FolderImplicitSum,
                        enabled: true,
                        is_implicit: true,
                    });
                }
            }
        }

        edges
    }

    pub fn nearest_enclosing_folder_bus(&self, node_id: NodeId) -> Option<NodeId> {
        let mut cursor = self.nodes.get(&node_id).and_then(|n| n.parent_folder);
        let mut visited = BTreeSet::new();
        while let Some(pid) = cursor {
            if !visited.insert(pid) {
                break;
            }
            let parent_node = match self.nodes.get(&pid) {
                Some(n) => n,
                None => break,
            };
            if parent_node.kind.is_folder_summing_bus() {
                return Some(pid);
            }
            cursor = parent_node.parent_folder;
        }
        None
    }

    pub fn find_all_ancestor_folders(
        &self,
        node_id: NodeId,
    ) -> Result<Vec<NodeId>, RoutingGuardError> {
        if !self.nodes.contains_key(&node_id) {
            return Err(RoutingGuardError::NodeNotFound(node_id));
        }
        let mut ancestors = Vec::new();
        let mut visited = BTreeSet::new();
        visited.insert(node_id);
        let mut cursor = self.nodes.get(&node_id).and_then(|n| n.parent_folder);
        while let Some(pid) = cursor {
            if !visited.insert(pid) {
                return Err(RoutingGuardError::FolderHierarchyCycle {
                    node: node_id,
                    target_parent: pid,
                    cycle_path: ancestors,
                });
            }
            ancestors.push(pid);
            cursor = self.nodes.get(&pid).and_then(|n| n.parent_folder);
        }
        Ok(ancestors)
    }

    pub fn find_subtree_members(
        &self,
        folder_id: NodeId,
    ) -> Result<BTreeSet<NodeId>, RoutingGuardError> {
        if !self.nodes.contains_key(&folder_id) {
            return Err(RoutingGuardError::NodeNotFound(folder_id));
        }
        let mut children_map: BTreeMap<NodeId, Vec<NodeId>> = BTreeMap::new();
        for node in self.nodes.values() {
            if let Some(pid) = node.parent_folder {
                children_map.entry(pid).or_default().push(node.id);
            }
        }
        let mut members = BTreeSet::new();
        let mut queue = VecDeque::new();
        queue.push_back(folder_id);
        while let Some(curr) = queue.pop_front() {
            if let Some(kids) = children_map.get(&curr) {
                for kid in kids {
                    if members.insert(*kid) {
                        queue.push_back(*kid);
                    }
                }
            }
        }
        Ok(members)
    }

    pub fn topological_process_order(&self) -> Result<TopologicalSchedule, RoutingGuardError> {
        let edges = self.active_edges_for_dag();
        let mut indegree: BTreeMap<NodeId, usize> = BTreeMap::new();
        let mut outgoing: BTreeMap<NodeId, Vec<EffectiveEdge>> = BTreeMap::new();
        let mut incoming: BTreeMap<NodeId, Vec<EffectiveEdge>> = BTreeMap::new();

        for node_id in self.nodes.keys() {
            indegree.insert(*node_id, 0);
            outgoing.insert(*node_id, Vec::new());
            incoming.insert(*node_id, Vec::new());
        }

        for edge in &edges {
            if !self.nodes.contains_key(&edge.source) || !self.nodes.contains_key(&edge.target) {
                continue;
            }
            if let Some(deg) = indegree.get_mut(&edge.target) {
                *deg += 1;
            }
            if let Some(list) = outgoing.get_mut(&edge.source) {
                list.push(edge.clone());
            }
            if let Some(list) = incoming.get_mut(&edge.target) {
                list.push(edge.clone());
            }
        }

        let mut ready: BTreeSet<NodeId> = indegree
            .iter()
            .filter(|(_, deg)| **deg == 0)
            .map(|(id, _)| *id)
            .collect();

        let mut ordered_nodes = Vec::with_capacity(self.nodes.len());
        let mut parallel_tiers = Vec::new();

        while !ready.is_empty() {
            let current_tier: Vec<NodeId> = ready.iter().copied().collect();
            let mut next_ready = BTreeSet::new();
            for u in &current_tier {
                ordered_nodes.push(*u);
                if let Some(outs) = outgoing.get(u) {
                    for edge in outs {
                        if let Some(deg) = indegree.get_mut(&edge.target) {
                            *deg = deg.saturating_sub(1);
                            if *deg == 0 {
                                next_ready.insert(edge.target);
                            }
                        }
                    }
                }
            }
            parallel_tiers.push(current_tier);
            ready = next_ready;
        }

        if ordered_nodes.len() != self.nodes.len() {
            let cycle_path = match self.find_any_routing_cycle() {
                Some(c) => c,
                None => Vec::new(),
            };
            let source = match cycle_path.first().copied() {
                Some(id) => id,
                None => NodeId(0),
            };
            let target = match cycle_path.get(1).copied() {
                Some(id) => id,
                None => source,
            };
            return Err(RoutingGuardError::RoutingCycleDetected {
                source,
                target,
                kind: RouteKind::MainOutput,
                cycle_path,
                involves_implicit_folder_sum: false,
            });
        }

        let mut depth_map: BTreeMap<NodeId, usize> = BTreeMap::new();
        let mut pdc_map: BTreeMap<NodeId, u32> = BTreeMap::new();
        let mut pdc_pred: BTreeMap<NodeId, Option<NodeId>> = BTreeMap::new();

        for node_id in &ordered_nodes {
            let own_pdc = self
                .nodes
                .get(node_id)
                .map(|n| n.effective_pdc_samples())
                .map_or(0, |v| v);

            let mut best_depth = 0usize;
            let mut best_in_pdc = 0u32;
            let mut best_parent: Option<NodeId> = None;

            if let Some(ins) = incoming.get(node_id) {
                for edge in ins {
                    let src_depth = depth_map.get(&edge.source).copied().map_or(0, |v| v);
                    let cand_depth = src_depth + 1;
                    if cand_depth > best_depth {
                        best_depth = cand_depth;
                    }
                    let src_pdc = pdc_map.get(&edge.source).copied().map_or(0, |v| v);
                    if src_pdc > best_in_pdc || (best_parent.is_none() && src_pdc == best_in_pdc) {
                        best_in_pdc = src_pdc;
                        best_parent = Some(edge.source);
                    }
                }
            }

            let total_pdc = best_in_pdc.saturating_add(own_pdc);
            depth_map.insert(*node_id, best_depth);
            pdc_map.insert(*node_id, total_pdc);
            pdc_pred.insert(*node_id, best_parent);
        }

        let max_chain_depth = depth_map.values().copied().max().map_or(0, |v| v);
        let mut max_pdc_samples = 0u32;
        let mut critical_end: Option<NodeId> = None;
        for (nid, total) in &pdc_map {
            if *total > max_pdc_samples || (critical_end.is_none() && *total == max_pdc_samples) {
                max_pdc_samples = *total;
                critical_end = Some(*nid);
            }
        }

        let mut critical_path = Vec::new();
        let mut cur = critical_end;
        let mut seen = BTreeSet::new();
        while let Some(nid) = cur {
            if !seen.insert(nid) {
                break;
            }
            critical_path.push(nid);
            cur = pdc_pred.get(&nid).copied().flatten();
        }
        critical_path.reverse();

        Ok(TopologicalSchedule {
            ordered_nodes,
            parallel_tiers,
            max_chain_depth,
            max_pdc_samples,
            node_pdc_totals: pdc_map,
            critical_path,
        })
    }

    pub fn diagnose_node_reachability(
        &self,
        source: NodeId,
        target: NodeId,
    ) -> Result<ReachabilityReport, RoutingGuardError> {
        if !self.nodes.contains_key(&source) {
            return Err(RoutingGuardError::NodeNotFound(source));
        }
        if !self.nodes.contains_key(&target) {
            return Err(RoutingGuardError::NodeNotFound(target));
        }
        if source == target {
            return Ok(ReachabilityReport {
                reachable: true,
                shortest_path: vec![source],
                hop_count: 0,
                uses_implicit_folder_sum: false,
                uses_sidechain: false,
            });
        }

        let edges = self.active_edges_for_dag();
        let mut adj: BTreeMap<NodeId, Vec<EffectiveEdge>> = BTreeMap::new();
        for edge in edges {
            adj.entry(edge.source).or_default().push(edge);
        }

        let mut queue = VecDeque::new();
        let mut visited = BTreeSet::new();
        let mut parent_edge: BTreeMap<NodeId, EffectiveEdge> = BTreeMap::new();

        visited.insert(source);
        queue.push_back(source);

        while let Some(curr) = queue.pop_front() {
            if curr == target {
                break;
            }
            if let Some(outs) = adj.get(&curr) {
                for edge in outs {
                    if visited.insert(edge.target) {
                        parent_edge.insert(edge.target, edge.clone());
                        queue.push_back(edge.target);
                    }
                }
            }
        }

        if !visited.contains(&target) {
            return Ok(ReachabilityReport {
                reachable: false,
                shortest_path: Vec::new(),
                hop_count: 0,
                uses_implicit_folder_sum: false,
                uses_sidechain: false,
            });
        }

        let mut path = vec![target];
        let mut uses_implicit_folder_sum = false;
        let mut uses_sidechain = false;
        let mut cursor = target;
        while cursor != source {
            let edge = match parent_edge.get(&cursor) {
                Some(e) => e,
                None => break,
            };
            if edge.is_implicit {
                uses_implicit_folder_sum = true;
            }
            if edge.kind == RouteKind::SidechainKey {
                uses_sidechain = true;
            }
            path.push(edge.source);
            cursor = edge.source;
        }
        path.reverse();
        let hop_count = path.len().saturating_sub(1);

        Ok(ReachabilityReport {
            reachable: true,
            shortest_path: path,
            hop_count,
            uses_implicit_folder_sum,
            uses_sidechain,
        })
    }

    pub fn suggest_safe_targets(
        &self,
        source: NodeId,
        kind: RouteKind,
    ) -> Result<Vec<NodeId>, RoutingGuardError> {
        if !self.nodes.contains_key(&source) {
            return Err(RoutingGuardError::NodeNotFound(source));
        }
        let mut candidates = Vec::new();
        for target_id in self.nodes.keys() {
            if *target_id == source {
                continue;
            }
            let verdict = self.dry_run_add_route(source, *target_id, kind, 0.0, true);
            if verdict.allowed {
                candidates.push(*target_id);
            }
        }
        Ok(candidates)
    }

    pub fn validate_full_graph(&self) -> GraphIntegrityReport {
        let mut violations_zh = Vec::new();
        let mut max_folder_depth_observed = 0usize;

        for node in self.nodes.values() {
            if let Some(pid) = node.parent_folder {
                if let Err(err) = self.validate_parent_assignment(node.id, node.kind, pid) {
                    violations_zh.push(err.message_zh());
                }
            }
            match self.compute_folder_depth(node.id) {
                Ok(depth) => {
                    if depth > max_folder_depth_observed {
                        max_folder_depth_observed = depth;
                    }
                    if depth > self.policy.max_folder_depth {
                        violations_zh.push(
                            RoutingGuardError::FolderDepthExceeded {
                                node: node.id,
                                depth,
                                limit: self.policy.max_folder_depth,
                            }
                            .message_zh(),
                        );
                    }
                }
                Err(err) => violations_zh.push(err.message_zh()),
            }
        }

        let effective_edges = self.effective_audio_edges();
        let implicit_folder_sum_count = effective_edges.iter().filter(|e| e.is_implicit).count();

        let (max_routing_depth_observed, max_pdc_samples_observed) =
            match self.topological_process_order() {
                Ok(schedule) => {
                    if schedule.max_chain_depth > self.policy.max_total_routing_depth {
                        violations_zh.push(
                            RoutingGuardError::RoutingDepthExceeded {
                                depth: schedule.max_chain_depth,
                                limit: self.policy.max_total_routing_depth,
                            }
                            .message_zh(),
                        );
                    }
                    if schedule.max_pdc_samples > self.policy.max_pdc_chain_samples {
                        let worst_node = match schedule.critical_path.last().copied() {
                            Some(id) => id,
                            None => NodeId(0),
                        };
                        violations_zh.push(
                            RoutingGuardError::PdcLatencyBudgetExceeded {
                                node: worst_node,
                                total_samples: schedule.max_pdc_samples,
                                limit_samples: self.policy.max_pdc_chain_samples,
                            }
                            .message_zh(),
                        );
                    }
                    (schedule.max_chain_depth, schedule.max_pdc_samples)
                }
                Err(err) => {
                    violations_zh.push(err.message_zh());
                    (0, 0)
                }
            };

        let mut sources_with_output = BTreeSet::new();
        for edge in &effective_edges {
            if edge.enabled
                && matches!(
                    edge.kind,
                    RouteKind::MainOutput
                        | RouteKind::FolderImplicitSum
                        | RouteKind::CueMonitorFeed
                )
            {
                sources_with_output.insert(edge.source);
            }
        }

        let mut orphaned_audio_sources = Vec::new();
        for node in self.nodes.values() {
            if node.kind.can_emit_audio()
                && !node.kind.is_terminal_sink()
                && !sources_with_output.contains(&node.id)
            {
                orphaned_audio_sources.push(node.id);
            }
        }

        let checksum_fnv1a64 = self.compute_topology_checksum(&effective_edges);

        GraphIntegrityReport {
            valid: violations_zh.is_empty(),
            node_count: self.nodes.len(),
            explicit_route_count: self.routes.len(),
            implicit_folder_sum_count,
            max_folder_depth_observed,
            max_routing_depth_observed,
            max_pdc_samples_observed,
            orphaned_audio_sources,
            violations_zh,
            checksum_fnv1a64,
        }
    }

    pub fn export_topology_summary(&self) -> TopologySummary {
        let effective_edges = self.effective_audio_edges();
        let implicit_route_count = effective_edges.iter().filter(|e| e.is_implicit).count();
        let folder_count = self
            .nodes
            .values()
            .filter(|n| n.kind == TrackNodeKind::FolderTrack)
            .count();
        let folder_bus_count = self
            .nodes
            .values()
            .filter(|n| n.kind == TrackNodeKind::FolderBusTrack)
            .count();
        let bus_count = self
            .nodes
            .values()
            .filter(|n| {
                matches!(
                    n.kind,
                    TrackNodeKind::GroupBus
                        | TrackNodeKind::AuxFxBus
                        | TrackNodeKind::MasterBus
                        | TrackNodeKind::MonitorControlBus
                )
            })
            .count();

        TopologySummary {
            revision: self.revision,
            total_nodes: self.nodes.len(),
            folder_count,
            folder_bus_count,
            bus_count,
            explicit_route_count: self.routes.len(),
            implicit_route_count,
            checksum_fnv1a64: self.compute_topology_checksum(&effective_edges),
        }
    }

    fn compute_topology_checksum(&self, effective_edges: &[EffectiveEdge]) -> u64 {
        let mut hash = FNV1A_OFFSET_BASIS;
        for node in self.nodes.values() {
            hash = fnv1a_u64(hash, node.id.0);
            hash = fnv1a_u64(hash, node.kind as u64);
            hash = fnv1a_u64(hash, node.channel_layout as u64);
            hash = fnv1a_u64(hash, node.parent_folder.map_or(u64::MAX, |p| p.0));
            hash = fnv1a_u64(hash, u64::from(node.effective_pdc_samples()));
        }
        for edge in effective_edges {
            hash = fnv1a_u64(hash, edge.source.0);
            hash = fnv1a_u64(hash, edge.target.0);
            hash = fnv1a_u64(hash, edge.kind as u64);
            hash = fnv1a_u64(hash, u64::from(edge.enabled));
            hash = fnv1a_u64(hash, u64::from(edge.is_implicit));
        }
        hash
    }

    fn validate_parent_assignment(
        &self,
        child_id: NodeId,
        child_kind: TrackNodeKind,
        parent_id: NodeId,
    ) -> Result<(), RoutingGuardError> {
        if child_id == parent_id {
            return Err(RoutingGuardError::FolderSelfParent(child_id));
        }
        if child_kind.is_terminal_sink() {
            return Err(RoutingGuardError::MasterOrMonitorCannotBeNested {
                node: child_id,
                kind: child_kind,
            });
        }
        let parent_node = match self.nodes.get(&parent_id) {
            Some(p) => p,
            None => return Err(RoutingGuardError::NodeNotFound(parent_id)),
        };
        if !parent_node.kind.can_host_children() {
            return Err(RoutingGuardError::NonFolderParent {
                child: child_id,
                parent: parent_id,
                parent_kind: parent_node.kind,
            });
        }
        let parent_depth = self.compute_folder_depth(parent_id)?;
        let new_depth = parent_depth + 1;
        if new_depth > self.policy.max_folder_depth {
            return Err(RoutingGuardError::FolderDepthExceeded {
                node: child_id,
                depth: new_depth,
                limit: self.policy.max_folder_depth,
            });
        }
        Ok(())
    }

    fn compute_folder_depth(&self, node_id: NodeId) -> Result<usize, RoutingGuardError> {
        let mut depth = 0usize;
        let mut visited = BTreeSet::new();
        visited.insert(node_id);
        let mut cursor = self.nodes.get(&node_id).and_then(|n| n.parent_folder);
        let mut trail = vec![node_id];

        while let Some(pid) = cursor {
            trail.push(pid);
            if !visited.insert(pid) {
                return Err(RoutingGuardError::FolderHierarchyCycle {
                    node: node_id,
                    target_parent: pid,
                    cycle_path: trail,
                });
            }
            depth += 1;
            cursor = self.nodes.get(&pid).and_then(|n| n.parent_folder);
        }
        Ok(depth)
    }

    fn detect_folder_cycle_if_reparented(
        &self,
        node_id: NodeId,
        target_parent: NodeId,
    ) -> Option<Vec<NodeId>> {
        let mut path = vec![node_id, target_parent];
        let mut cursor = self.nodes.get(&target_parent).and_then(|n| n.parent_folder);
        let mut visited = BTreeSet::new();
        visited.insert(target_parent);

        while let Some(pid) = cursor {
            path.push(pid);
            if pid == node_id {
                return Some(path);
            }
            if !visited.insert(pid) {
                return Some(path);
            }
            cursor = self.nodes.get(&pid).and_then(|n| n.parent_folder);
        }
        None
    }

    fn validate_new_route(
        &self,
        source: NodeId,
        target: NodeId,
        kind: RouteKind,
        gain_db: f64,
        enabled: bool,
        probe_id: RouteId,
    ) -> Result<(), RoutingGuardError> {
        if !kind.is_explicit_user_creatable() {
            return Err(RoutingGuardError::ImplicitRouteNotDirectlyCreatable);
        }
        if !gain_db.is_finite() || !(MIN_GAIN_DB..=MAX_GAIN_DB).contains(&gain_db) {
            return Err(RoutingGuardError::InvalidGainDb { gain_db });
        }
        if source == target {
            return Err(RoutingGuardError::SelfRoutingForbidden(source));
        }

        let source_node = match self.nodes.get(&source) {
            Some(n) => n,
            None => return Err(RoutingGuardError::NodeNotFound(source)),
        };
        let target_node = match self.nodes.get(&target) {
            Some(n) => n,
            None => return Err(RoutingGuardError::NodeNotFound(target)),
        };

        validate_role_pair(source_node, target_node, kind)?;

        for existing in self.routes.values() {
            if existing.source == source && existing.target == target && existing.kind == kind {
                return Err(RoutingGuardError::DuplicateRoute {
                    source,
                    target,
                    kind,
                });
            }
            if kind == RouteKind::MainOutput
                && existing.source == source
                && existing.kind == RouteKind::MainOutput
            {
                return Err(RoutingGuardError::MainOutputAlreadyExists {
                    source,
                    existing_route: existing.id,
                });
            }
        }

        if kind.is_send() {
            let current_sends = self
                .routes
                .values()
                .filter(|r| r.source == source && r.kind.is_send())
                .count();
            if current_sends >= self.policy.max_sends_per_node {
                return Err(RoutingGuardError::SendLimitExceeded {
                    source,
                    count: current_sends,
                    limit: self.policy.max_sends_per_node,
                });
            }

            if !self.policy.allow_cross_folder_sends
                && !matches!(
                    target_node.kind,
                    TrackNodeKind::AuxFxBus
                        | TrackNodeKind::GroupBus
                        | TrackNodeKind::MasterBus
                        | TrackNodeKind::MonitorControlBus
                )
                && source_node.parent_folder != target_node.parent_folder
            {
                return Err(RoutingGuardError::CrossFolderSendForbidden { source, target });
            }
        }

        if self.policy.enforce_channel_layout_compatibility
            && kind != RouteKind::SidechainKey
            && !source_node
                .channel_layout
                .is_compatible_with(target_node.channel_layout)
        {
            return Err(RoutingGuardError::ChannelLayoutMismatch {
                source,
                source_layout: source_node.channel_layout,
                target,
                target_layout: target_node.channel_layout,
            });
        }

        let mut candidate = self.clone();
        candidate.routes.insert(
            probe_id,
            RoutingEdge {
                id: probe_id,
                source,
                target,
                kind,
                gain_db,
                enabled,
                delay_compensation_samples: source_node.effective_pdc_samples(),
            },
        );

        let check_cycle = enabled || !self.policy.allow_disabled_edge_cycles;
        if check_cycle {
            if let Some((cycle_path, involves_implicit)) =
                candidate.detect_cycle_for_edge(source, target)
            {
                return Err(RoutingGuardError::RoutingCycleDetected {
                    source,
                    target,
                    kind,
                    cycle_path,
                    involves_implicit_folder_sum: involves_implicit,
                });
            }
        }

        candidate.verify_depth_and_pdc_limits()?;
        Ok(())
    }

    fn active_edges_for_dag(&self) -> Vec<EffectiveEdge> {
        self.effective_audio_edges()
            .into_iter()
            .filter(|e| e.enabled || !self.policy.allow_disabled_edge_cycles)
            .collect()
    }

    fn detect_cycle_for_edge(&self, source: NodeId, target: NodeId) -> Option<(Vec<NodeId>, bool)> {
        let edges = self.active_edges_for_dag();
        let mut adj: BTreeMap<NodeId, Vec<EffectiveEdge>> = BTreeMap::new();
        for edge in edges {
            adj.entry(edge.source).or_default().push(edge);
        }

        let mut queue = VecDeque::new();
        let mut visited = BTreeSet::new();
        let mut parent_edge: BTreeMap<NodeId, EffectiveEdge> = BTreeMap::new();

        visited.insert(target);
        queue.push_back(target);

        while let Some(curr) = queue.pop_front() {
            if curr == source {
                break;
            }
            if let Some(outs) = adj.get(&curr) {
                for edge in outs {
                    if visited.insert(edge.target) {
                        parent_edge.insert(edge.target, edge.clone());
                        queue.push_back(edge.target);
                    }
                }
            }
        }

        if !visited.contains(&source) {
            return None;
        }

        let mut path = vec![source];
        let mut involves_implicit = false;
        let mut cursor = source;
        while cursor != target {
            let edge = match parent_edge.get(&cursor) {
                Some(e) => e,
                None => break,
            };
            if edge.is_implicit {
                involves_implicit = true;
            }
            path.push(edge.source);
            cursor = edge.source;
        }
        path.reverse();
        let mut cycle = vec![source];
        cycle.extend(path);
        Some((cycle, involves_implicit))
    }

    fn find_any_routing_cycle(&self) -> Option<Vec<NodeId>> {
        let edges = self.active_edges_for_dag();
        let mut adj: BTreeMap<NodeId, Vec<NodeId>> = BTreeMap::new();
        for edge in edges {
            adj.entry(edge.source).or_default().push(edge.target);
        }

        let mut state: BTreeMap<NodeId, u8> = BTreeMap::new();
        let mut stack: Vec<NodeId> = Vec::new();

        for node_id in self.nodes.keys() {
            if state.get(node_id).copied().map_or(0, |v| v) != 0 {
                continue;
            }
            if let Some(cycle) = dfs_find_cycle(*node_id, &adj, &mut state, &mut stack) {
                return Some(cycle);
            }
        }
        None
    }

    fn verify_no_cycles_and_limits(&self) -> Result<(), RoutingGuardError> {
        if let Some(cycle_path) = self.find_any_routing_cycle() {
            let source = match cycle_path.first().copied() {
                Some(id) => id,
                None => NodeId(0),
            };
            let target = match cycle_path.get(1).copied() {
                Some(id) => id,
                None => source,
            };
            return Err(RoutingGuardError::RoutingCycleDetected {
                source,
                target,
                kind: RouteKind::FolderImplicitSum,
                cycle_path,
                involves_implicit_folder_sum: true,
            });
        }
        self.verify_depth_and_pdc_limits()
    }

    fn verify_depth_and_pdc_limits(&self) -> Result<(), RoutingGuardError> {
        let schedule = self.topological_process_order()?;
        if schedule.max_chain_depth > self.policy.max_total_routing_depth {
            return Err(RoutingGuardError::RoutingDepthExceeded {
                depth: schedule.max_chain_depth,
                limit: self.policy.max_total_routing_depth,
            });
        }
        if schedule.max_pdc_samples > self.policy.max_pdc_chain_samples {
            let worst_node = match schedule.critical_path.last().copied() {
                Some(id) => id,
                None => NodeId(0),
            };
            return Err(RoutingGuardError::PdcLatencyBudgetExceeded {
                node: worst_node,
                total_samples: schedule.max_pdc_samples,
                limit_samples: self.policy.max_pdc_chain_samples,
            });
        }

        let max_sidechain_hops = self.compute_max_sidechain_hops(&schedule.ordered_nodes);
        if max_sidechain_hops > self.policy.max_sidechain_hops {
            return Err(RoutingGuardError::SidechainHopsExceeded {
                hops: max_sidechain_hops,
                limit: self.policy.max_sidechain_hops,
            });
        }
        Ok(())
    }

    fn compute_max_sidechain_hops(&self, ordered_nodes: &[NodeId]) -> usize {
        let edges = self.active_edges_for_dag();
        let mut sc_incoming: BTreeMap<NodeId, Vec<NodeId>> = BTreeMap::new();
        for edge in edges {
            if edge.kind == RouteKind::SidechainKey {
                sc_incoming
                    .entry(edge.target)
                    .or_default()
                    .push(edge.source);
            }
        }
        let mut dp: BTreeMap<NodeId, usize> = BTreeMap::new();
        let mut max_hops = 0usize;
        for nid in ordered_nodes {
            let mut best = 0usize;
            if let Some(sources) = sc_incoming.get(nid) {
                for src in sources {
                    let cand = dp.get(src).copied().map_or(0, |v| v) + 1;
                    if cand > best {
                        best = cand;
                    }
                }
            }
            dp.insert(*nid, best);
            if best > max_hops {
                max_hops = best;
            }
        }
        max_hops
    }
}

fn validate_role_pair(
    source: &TrackNode,
    target: &TrackNode,
    kind: RouteKind,
) -> Result<(), RoutingGuardError> {
    if !source.kind.can_emit_audio() {
        return Err(RoutingGuardError::InvalidSourceRole {
            source: source.id,
            source_kind: source.kind,
            route_kind: kind,
        });
    }

    match kind {
        RouteKind::MainOutput => {
            if source.kind == TrackNodeKind::MasterBus
                && target.kind != TrackNodeKind::MonitorControlBus
            {
                return Err(RoutingGuardError::InvalidTargetRole {
                    target: target.id,
                    target_kind: target.kind,
                    route_kind: kind,
                });
            }
            if !target.kind.can_receive_mix_bus_input() {
                return Err(RoutingGuardError::InvalidTargetRole {
                    target: target.id,
                    target_kind: target.kind,
                    route_kind: kind,
                });
            }
        }
        RouteKind::PreFaderSend | RouteKind::PostFaderSend => {
            if source.kind == TrackNodeKind::MasterBus {
                return Err(RoutingGuardError::InvalidSourceRole {
                    source: source.id,
                    source_kind: source.kind,
                    route_kind: kind,
                });
            }
            if !target.kind.can_receive_mix_bus_input()
                || target.kind == TrackNodeKind::MonitorControlBus
            {
                return Err(RoutingGuardError::InvalidTargetRole {
                    target: target.id,
                    target_kind: target.kind,
                    route_kind: kind,
                });
            }
        }
        RouteKind::SidechainKey => {
            if source.kind == TrackNodeKind::MasterBus {
                return Err(RoutingGuardError::InvalidSourceRole {
                    source: source.id,
                    source_kind: source.kind,
                    route_kind: kind,
                });
            }
            if !target.kind.can_receive_sidechain() {
                return Err(RoutingGuardError::InvalidTargetRole {
                    target: target.id,
                    target_kind: target.kind,
                    route_kind: kind,
                });
            }
        }
        RouteKind::CueMonitorFeed => {
            if target.kind != TrackNodeKind::MonitorControlBus {
                return Err(RoutingGuardError::InvalidTargetRole {
                    target: target.id,
                    target_kind: target.kind,
                    route_kind: kind,
                });
            }
        }
        RouteKind::FolderImplicitSum => {
            return Err(RoutingGuardError::ImplicitRouteNotDirectlyCreatable);
        }
    }

    Ok(())
}

fn dfs_find_cycle(
    node: NodeId,
    adj: &BTreeMap<NodeId, Vec<NodeId>>,
    state: &mut BTreeMap<NodeId, u8>,
    stack: &mut Vec<NodeId>,
) -> Option<Vec<NodeId>> {
    state.insert(node, 1);
    stack.push(node);

    if let Some(neighbors) = adj.get(&node) {
        for next in neighbors {
            let st = state.get(next).copied().map_or(0, |v| v);
            if st == 1 {
                if let Some(pos) = stack.iter().position(|id| id == next) {
                    let mut cycle = stack[pos..].to_vec();
                    cycle.push(*next);
                    return Some(cycle);
                }
            } else if st == 0 {
                if let Some(cycle) = dfs_find_cycle(*next, adj, state, stack) {
                    return Some(cycle);
                }
            }
        }
    }

    stack.pop();
    state.insert(node, 2);
    None
}

fn fnv1a_u64(mut hash: u64, value: u64) -> u64 {
    for byte in value.to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

#[cfg(test)]
mod tests;

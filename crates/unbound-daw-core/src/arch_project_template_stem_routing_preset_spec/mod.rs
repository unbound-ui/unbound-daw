use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MIN_SEND_GAIN_DB: f64 = -144.0;
const MAX_SEND_GAIN_DB: f64 = 24.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BusId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TemplateNodeId(pub u64);

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct HardwarePortId(pub String);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelLayout {
    Mono,
    Stereo,
    Surround51,
    Surround71,
}

impl ChannelLayout {
    pub fn channel_count(self) -> u8 {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
            Self::Surround51 => 6,
            Self::Surround71 => 8,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Mono => "单声道",
            Self::Stereo => "立体声",
            Self::Surround51 => "5.1环绕声",
            Self::Surround71 => "7.1环绕声",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StemRole {
    Drums,
    Bass,
    Music,
    Vocals,
    Fx,
    Dialogue,
    Ambience,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SidechainTapPoint {
    PreFader,
    PostFader,
    PostFx,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BusNameConflictPolicy {
    ReuseExistingOrSuffix,
    ReuseExistingStrict,
    AlwaysSuffix,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TrackNameConflictPolicy {
    KeepOriginal,
    AutoSuffix,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HardwareFallbackPolicy {
    FallbackToMaster,
    StrictError,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ProjectNodeRef {
    Track(TrackId),
    Bus(BusId),
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ResolvedOutputTarget {
    Bus(BusId),
    MasterBus(BusId),
    HardwarePort(HardwarePortId),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HardwarePortSpec {
    pub id: HardwarePortId,
    pub layout: ChannelLayout,
    pub online: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExistingTrack {
    pub id: TrackId,
    pub name: String,
    pub layout: ChannelLayout,
    pub output: ResolvedOutputTarget,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExistingBus {
    pub id: BusId,
    pub name: String,
    pub layout: ChannelLayout,
    pub is_master: bool,
    pub output: ResolvedOutputTarget,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExistingSendEdge {
    pub edge_id: String,
    pub source: ProjectNodeRef,
    pub target_bus: BusId,
    pub gain_db: f64,
    pub pre_fader: bool,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExistingSidechainEdge {
    pub edge_id: String,
    pub consumer: ProjectNodeRef,
    pub source: ProjectNodeRef,
    pub tap_point: SidechainTapPoint,
    pub bus_slot_index: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProjectRoutingSnapshot {
    pub master_bus_id: BusId,
    pub tracks: BTreeMap<TrackId, ExistingTrack>,
    pub buses: BTreeMap<BusId, ExistingBus>,
    pub hardware_ports: BTreeMap<HardwarePortId, HardwarePortSpec>,
    pub sends: Vec<ExistingSendEdge>,
    pub sidechains: Vec<ExistingSidechainEdge>,
    pub next_track_id_hint: u64,
    pub next_bus_id_hint: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum TemplateOutputTarget {
    TemplateBus(TemplateNodeId),
    ProjectMaster,
    HardwarePort(HardwarePortId),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateTrackSpec {
    pub template_id: TemplateNodeId,
    pub name: String,
    pub layout: ChannelLayout,
    pub output: TemplateOutputTarget,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateStemBusSpec {
    pub template_id: TemplateNodeId,
    pub name: String,
    pub role: StemRole,
    pub layout: ChannelLayout,
    pub output: TemplateOutputTarget,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TemplateSendEdgeSpec {
    pub edge_id: String,
    pub source_template_id: TemplateNodeId,
    pub target_bus_template_id: TemplateNodeId,
    pub gain_db: f64,
    pub pre_fader: bool,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateSidechainEdgeSpec {
    pub edge_id: String,
    pub consumer_template_id: TemplateNodeId,
    pub source_template_id: TemplateNodeId,
    pub tap_point: SidechainTapPoint,
    pub bus_slot_index: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProjectTemplateStemPreset {
    pub preset_id: String,
    pub preset_name: String,
    pub tracks: Vec<TemplateTrackSpec>,
    pub stem_buses: Vec<TemplateStemBusSpec>,
    pub sends: Vec<TemplateSendEdgeSpec>,
    pub sidechains: Vec<TemplateSidechainEdgeSpec>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstantiationOptions {
    pub bus_conflict_policy: BusNameConflictPolicy,
    pub track_conflict_policy: TrackNameConflictPolicy,
    pub hardware_fallback_policy: HardwareFallbackPolicy,
    pub require_channel_match_on_reuse: bool,
    pub allow_send_to_master: bool,
}

impl Default for InstantiationOptions {
    fn default() -> Self {
        Self {
            bus_conflict_policy: BusNameConflictPolicy::ReuseExistingOrSuffix,
            track_conflict_policy: TrackNameConflictPolicy::AutoSuffix,
            hardware_fallback_policy: HardwareFallbackPolicy::FallbackToMaster,
            require_channel_match_on_reuse: true,
            allow_send_to_master: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BusResolution {
    Created {
        template_id: TemplateNodeId,
        assigned_bus_id: BusId,
        bus_name: String,
    },
    CreatedWithSuffix {
        template_id: TemplateNodeId,
        assigned_bus_id: BusId,
        original_name: String,
        resolved_name: String,
        suffix_index: u32,
    },
    ReusedExisting {
        template_id: TemplateNodeId,
        existing_bus_id: BusId,
        bus_name: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrackNameResolution {
    Kept {
        template_id: TemplateNodeId,
        assigned_track_id: TrackId,
        track_name: String,
    },
    Suffixed {
        template_id: TemplateNodeId,
        assigned_track_id: TrackId,
        original_name: String,
        resolved_name: String,
        suffix_index: u32,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HardwareFallbackReason {
    PortNotFound,
    PortOffline,
    ChannelLayoutMismatch,
}

impl HardwareFallbackReason {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::PortNotFound => "外部硬件输出端口不存在",
            Self::PortOffline => "外部硬件输出端口处于离线状态",
            Self::ChannelLayoutMismatch => "外部硬件输出端口声道数不足",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HardwareFallbackRecord {
    pub source_template_id: TemplateNodeId,
    pub assigned_node: ProjectNodeRef,
    pub node_name: String,
    pub requested_port: HardwarePortId,
    pub fallback_master_bus_id: BusId,
    pub reason: HardwareFallbackReason,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RoutingEdgeKind {
    Send,
    Sidechain,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DanglingEdgeReason {
    MissingSourceEndpoint,
    MissingTargetEndpoint,
    TargetIsNotBus,
    TargetIsMasterDisallowed,
    SelfLoopAfterRemap,
    FeedbackCyclePrevented,
    InvalidGainValue,
    DuplicateEdgeCollapsed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DanglingEdgeAuditRecord {
    pub edge_kind: RoutingEdgeKind,
    pub edge_id: String,
    pub source_template_id: TemplateNodeId,
    pub target_template_id: TemplateNodeId,
    pub reason: DanglingEdgeReason,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReusedBusRouteSkipRecord {
    pub template_id: TemplateNodeId,
    pub existing_bus_id: BusId,
    pub bus_name: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstantiatedTrack {
    pub template_id: TemplateNodeId,
    pub id: TrackId,
    pub name: String,
    pub layout: ChannelLayout,
    pub output: ResolvedOutputTarget,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstantiatedBus {
    pub template_id: TemplateNodeId,
    pub id: BusId,
    pub name: String,
    pub role: StemRole,
    pub layout: ChannelLayout,
    pub output: ResolvedOutputTarget,
}

#[derive(Debug, Clone, PartialEq)]
pub struct InstantiatedSendEdge {
    pub edge_id: String,
    pub source: ProjectNodeRef,
    pub target_bus: BusId,
    pub gain_db: f64,
    pub pre_fader: bool,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstantiatedSidechainEdge {
    pub edge_id: String,
    pub consumer: ProjectNodeRef,
    pub source: ProjectNodeRef,
    pub tap_point: SidechainTapPoint,
    pub bus_slot_index: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstantiationAuditSummary {
    pub created_tracks: usize,
    pub suffixed_tracks: usize,
    pub created_buses: usize,
    pub reused_buses: usize,
    pub suffixed_buses: usize,
    pub hardware_fallbacks: usize,
    pub active_sends: usize,
    pub active_sidechains: usize,
    pub cleaned_dangling_sends: usize,
    pub cleaned_dangling_sidechains: usize,
    pub skipped_reused_bus_routes: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct InstantiationPlan {
    pub preset_id: String,
    pub preset_name: String,
    pub track_id_map: BTreeMap<TemplateNodeId, TrackId>,
    pub bus_id_map: BTreeMap<TemplateNodeId, BusId>,
    pub bus_resolutions: BTreeMap<TemplateNodeId, BusResolution>,
    pub track_resolutions: BTreeMap<TemplateNodeId, TrackNameResolution>,
    pub instantiated_tracks: Vec<InstantiatedTrack>,
    pub instantiated_buses: Vec<InstantiatedBus>,
    pub active_sends: Vec<InstantiatedSendEdge>,
    pub active_sidechains: Vec<InstantiatedSidechainEdge>,
    pub hardware_fallbacks: Vec<HardwareFallbackRecord>,
    pub dangling_edge_audits: Vec<DanglingEdgeAuditRecord>,
    pub reused_bus_route_skips: Vec<ReusedBusRouteSkipRecord>,
    pub summary: InstantiationAuditSummary,
}

impl InstantiationPlan {
    pub fn render_zh_summary(&self) -> String {
        format!(
            "模板「{}」（{}）实例化审计：新增轨道 {} 条（后缀消解 {} 条），新增分干总线 {} 条（后缀消解 {} 条），复用已有总线 {} 条（跳过模板出边 {} 条），硬件端口缺失回退主总线 {} 处，保留发送边 {} 条、侧链边 {} 条，清理悬空或非法发送边 {} 条、侧链边 {} 条。",
            self.preset_name,
            self.preset_id,
            self.summary.created_tracks,
            self.summary.suffixed_tracks,
            self.summary.created_buses,
            self.summary.suffixed_buses,
            self.summary.reused_buses,
            self.summary.skipped_reused_bus_routes,
            self.summary.hardware_fallbacks,
            self.summary.active_sends,
            self.summary.active_sidechains,
            self.summary.cleaned_dangling_sends,
            self.summary.cleaned_dangling_sidechains,
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TemplateInstantiationError {
    MissingMasterBus(BusId),
    MasterBusFlagInvalid(BusId),
    DuplicateTemplateNodeId(TemplateNodeId),
    EmptyNodeName(TemplateNodeId),
    UnknownTemplateBusTarget {
        source: TemplateNodeId,
        target: TemplateNodeId,
    },
    TargetNodeIsNotBus {
        source: TemplateNodeId,
        target: TemplateNodeId,
    },
    RoutingCycleDetected {
        cycle_nodes: Vec<TemplateNodeId>,
    },
    BusReuseChannelMismatch {
        template_id: TemplateNodeId,
        bus_name: String,
        existing_layout: ChannelLayout,
        template_layout: ChannelLayout,
    },
    BusReuseConflictsWithMaster {
        template_id: TemplateNodeId,
        bus_name: String,
        master_bus_id: BusId,
    },
    StrictHardwarePortUnavailable {
        template_id: TemplateNodeId,
        port_id: HardwarePortId,
        reason: HardwareFallbackReason,
    },
    ExistingProjectGraphCycle {
        bus_id: BusId,
    },
    ApplyConflictDuplicateTrackId(TrackId),
    ApplyConflictDuplicateBusId(BusId),
}

impl fmt::Display for TemplateInstantiationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingMasterBus(bus_id) => {
                write!(f, "目标工程缺少指定的主总线标识（总线编号 {}）。", bus_id.0)
            }
            Self::MasterBusFlagInvalid(bus_id) => {
                write!(
                    f,
                    "目标工程主总线（总线编号 {}）未标记为主总线属性。",
                    bus_id.0
                )
            }
            Self::DuplicateTemplateNodeId(node_id) => {
                write!(f, "模板中存在重复的节点编号（模板节点 {}）。", node_id.0)
            }
            Self::EmptyNodeName(node_id) => {
                write!(f, "模板节点（编号 {}）名称为空，无法实例化。", node_id.0)
            }
            Self::UnknownTemplateBusTarget { source, target } => {
                write!(
                    f,
                    "模板节点 {} 指向了不存在的目标总线节点 {}。",
                    source.0, target.0
                )
            }
            Self::TargetNodeIsNotBus { source, target } => {
                write!(
                    f,
                    "模板节点 {} 的主输出目标 {} 不是分干总线节点。",
                    source.0, target.0
                )
            }
            Self::RoutingCycleDetected { cycle_nodes } => {
                let ids: Vec<String> = cycle_nodes.iter().map(|n| n.0.to_string()).collect();
                write!(
                    f,
                    "模板分干总线拓扑存在循环路由，涉及模板节点：[{}]。",
                    ids.join(" -> ")
                )
            }
            Self::BusReuseChannelMismatch {
                template_id,
                bus_name,
                existing_layout,
                template_layout,
            } => {
                write!(
                    f,
                    "模板总线「{}」（编号 {}）严格复用失败：已有总线声道布局为{}，模板要求为{}。",
                    bus_name,
                    template_id.0,
                    existing_layout.label_zh(),
                    template_layout.label_zh()
                )
            }
            Self::BusReuseConflictsWithMaster {
                template_id,
                bus_name,
                master_bus_id,
            } => {
                write!(
                    f,
                    "模板分干总线「{}」（编号 {}）与工程主总线（编号 {}）重名，严格复用模式禁止合并到主总线。",
                    bus_name, template_id.0, master_bus_id.0
                )
            }
            Self::StrictHardwarePortUnavailable {
                template_id,
                port_id,
                reason,
            } => {
                write!(
                    f,
                    "模板节点 {} 严格绑定外部硬件输出端口「{}」失败：{}。",
                    template_id.0,
                    port_id.0,
                    reason.label_zh()
                )
            }
            Self::ExistingProjectGraphCycle { bus_id } => {
                write!(
                    f,
                    "目标工程既有总线拓扑存在循环路由（涉及总线编号 {}），请先修复工程路由。",
                    bus_id.0
                )
            }
            Self::ApplyConflictDuplicateTrackId(track_id) => {
                write!(
                    f,
                    "应用实例化计划失败：目标工程已存在冲突的轨道编号 {}。",
                    track_id.0
                )
            }
            Self::ApplyConflictDuplicateBusId(bus_id) => {
                write!(
                    f,
                    "应用实例化计划失败：目标工程已存在冲突的总线编号 {}。",
                    bus_id.0
                )
            }
        }
    }
}

impl std::error::Error for TemplateInstantiationError {}

fn normalize_name(raw: &str) -> String {
    raw.trim().to_ascii_lowercase()
}

fn allocate_suffixed_name(base_trimmed: &str, occupied: &mut BTreeSet<String>) -> (String, u32) {
    let mut index: u32 = 2;
    loop {
        let candidate = format!("{} ({})", base_trimmed, index);
        let key = normalize_name(&candidate);
        if !occupied.contains(&key) {
            occupied.insert(key);
            return (candidate, index);
        }
        index = index.saturating_add(1);
    }
}

fn validate_existing_project_buses(
    snapshot: &ProjectRoutingSnapshot,
) -> Result<(), TemplateInstantiationError> {
    let master = match snapshot.buses.get(&snapshot.master_bus_id) {
        Some(bus) => bus,
        None => {
            return Err(TemplateInstantiationError::MissingMasterBus(
                snapshot.master_bus_id,
            ));
        }
    };
    if !master.is_master {
        return Err(TemplateInstantiationError::MasterBusFlagInvalid(
            snapshot.master_bus_id,
        ));
    }

    let mut visit_state: BTreeMap<BusId, u8> = BTreeMap::new();
    for bus_id in snapshot.buses.keys().copied() {
        let initial_state = match visit_state.get(&bus_id) {
            Some(v) => *v,
            None => 0,
        };
        if initial_state != 0 {
            continue;
        }
        let mut cursor = bus_id;
        let mut stack: Vec<BusId> = Vec::new();
        loop {
            let state = match visit_state.get(&cursor) {
                Some(v) => *v,
                None => 0,
            };
            if state == 1 {
                return Err(TemplateInstantiationError::ExistingProjectGraphCycle {
                    bus_id: cursor,
                });
            }
            if state == 2 {
                break;
            }
            visit_state.insert(cursor, 1);
            stack.push(cursor);
            let next_bus = match snapshot.buses.get(&cursor) {
                Some(bus) => match bus.output {
                    ResolvedOutputTarget::Bus(target) => {
                        if target == cursor {
                            return Err(TemplateInstantiationError::ExistingProjectGraphCycle {
                                bus_id: cursor,
                            });
                        }
                        Some(target)
                    }
                    ResolvedOutputTarget::MasterBus(target) => {
                        if target == cursor {
                            None
                        } else {
                            Some(target)
                        }
                    }
                    ResolvedOutputTarget::HardwarePort(_) => None,
                },
                None => None,
            };
            match next_bus {
                Some(next_id) if snapshot.buses.contains_key(&next_id) => {
                    cursor = next_id;
                }
                _ => break,
            }
        }
        for visited in stack {
            visit_state.insert(visited, 2);
        }
    }
    Ok(())
}

fn detect_template_bus_cycle(
    buses: &BTreeMap<TemplateNodeId, &TemplateStemBusSpec>,
) -> Result<(), TemplateInstantiationError> {
    let mut state: BTreeMap<TemplateNodeId, u8> = BTreeMap::new();
    for start_id in buses.keys().copied() {
        let start_state = match state.get(&start_id) {
            Some(v) => *v,
            None => 0,
        };
        if start_state != 0 {
            continue;
        }
        let mut path: Vec<TemplateNodeId> = Vec::new();
        let mut cursor = start_id;
        loop {
            let cur_state = match state.get(&cursor) {
                Some(v) => *v,
                None => 0,
            };
            if cur_state == 1 {
                let start_pos = match path.iter().position(|n| *n == cursor) {
                    Some(pos) => pos,
                    None => 0,
                };
                let mut cycle: Vec<TemplateNodeId> = path[start_pos..].to_vec();
                cycle.push(cursor);
                return Err(TemplateInstantiationError::RoutingCycleDetected {
                    cycle_nodes: cycle,
                });
            }
            if cur_state == 2 {
                break;
            }
            state.insert(cursor, 1);
            path.push(cursor);
            let next_id = match buses.get(&cursor) {
                Some(spec) => match spec.output {
                    TemplateOutputTarget::TemplateBus(target_id) => Some(target_id),
                    TemplateOutputTarget::ProjectMaster | TemplateOutputTarget::HardwarePort(_) => {
                        None
                    }
                },
                None => None,
            };
            match next_id {
                Some(next) => cursor = next,
                None => break,
            }
        }
        for node in path {
            state.insert(node, 2);
        }
    }
    Ok(())
}

fn resolve_hardware_output(
    snapshot: &ProjectRoutingSnapshot,
    options: &InstantiationOptions,
    template_id: TemplateNodeId,
    assigned_node: ProjectNodeRef,
    node_name: &str,
    node_layout: ChannelLayout,
    port_id: &HardwarePortId,
    fallbacks: &mut Vec<HardwareFallbackRecord>,
) -> Result<ResolvedOutputTarget, TemplateInstantiationError> {
    let reason = match snapshot.hardware_ports.get(port_id) {
        None => Some(HardwareFallbackReason::PortNotFound),
        Some(port) if !port.online => Some(HardwareFallbackReason::PortOffline),
        Some(port) if port.layout.channel_count() < node_layout.channel_count() => {
            Some(HardwareFallbackReason::ChannelLayoutMismatch)
        }
        Some(_) => None,
    };

    match reason {
        None => Ok(ResolvedOutputTarget::HardwarePort(port_id.clone())),
        Some(fallback_reason) => match options.hardware_fallback_policy {
            HardwareFallbackPolicy::StrictError => {
                Err(TemplateInstantiationError::StrictHardwarePortUnavailable {
                    template_id,
                    port_id: port_id.clone(),
                    reason: fallback_reason,
                })
            }
            HardwareFallbackPolicy::FallbackToMaster => {
                let message = format!(
                    "节点「{}」（模板编号 {}）请求的外部硬件端口「{}」不可用（{}），已自动回退绑定至工程主总线（编号 {}）。",
                    node_name,
                    template_id.0,
                    port_id.0,
                    fallback_reason.label_zh(),
                    snapshot.master_bus_id.0
                );
                fallbacks.push(HardwareFallbackRecord {
                    source_template_id: template_id,
                    assigned_node,
                    node_name: node_name.to_string(),
                    requested_port: port_id.clone(),
                    fallback_master_bus_id: snapshot.master_bus_id,
                    reason: fallback_reason,
                    message,
                });
                Ok(ResolvedOutputTarget::MasterBus(snapshot.master_bus_id))
            }
        },
    }
}

fn add_graph_edge(
    adjacency: &mut BTreeMap<ProjectNodeRef, BTreeSet<ProjectNodeRef>>,
    from: ProjectNodeRef,
    to: ProjectNodeRef,
) {
    adjacency.entry(from).or_default().insert(to);
}

fn graph_can_reach(
    adjacency: &BTreeMap<ProjectNodeRef, BTreeSet<ProjectNodeRef>>,
    start: ProjectNodeRef,
    goal: ProjectNodeRef,
) -> bool {
    if start == goal {
        return true;
    }
    let mut visited: BTreeSet<ProjectNodeRef> = BTreeSet::new();
    let mut stack: Vec<ProjectNodeRef> = vec![start];
    while let Some(current) = stack.pop() {
        if !visited.insert(current) {
            continue;
        }
        if let Some(neighbors) = adjacency.get(&current) {
            for next in neighbors {
                if *next == goal {
                    return true;
                }
                if !visited.contains(next) {
                    stack.push(*next);
                }
            }
        }
    }
    false
}

pub fn instantiate_stem_routing_preset(
    snapshot: &ProjectRoutingSnapshot,
    preset: &ProjectTemplateStemPreset,
    options: &InstantiationOptions,
) -> Result<InstantiationPlan, TemplateInstantiationError> {
    validate_existing_project_buses(snapshot)?;

    let mut template_tracks: BTreeMap<TemplateNodeId, &TemplateTrackSpec> = BTreeMap::new();
    let mut template_buses: BTreeMap<TemplateNodeId, &TemplateStemBusSpec> = BTreeMap::new();
    let mut seen_template_ids: BTreeSet<TemplateNodeId> = BTreeSet::new();

    for bus in &preset.stem_buses {
        if !seen_template_ids.insert(bus.template_id) {
            return Err(TemplateInstantiationError::DuplicateTemplateNodeId(
                bus.template_id,
            ));
        }
        if bus.name.trim().is_empty() {
            return Err(TemplateInstantiationError::EmptyNodeName(bus.template_id));
        }
        template_buses.insert(bus.template_id, bus);
    }

    for track in &preset.tracks {
        if !seen_template_ids.insert(track.template_id) {
            return Err(TemplateInstantiationError::DuplicateTemplateNodeId(
                track.template_id,
            ));
        }
        if track.name.trim().is_empty() {
            return Err(TemplateInstantiationError::EmptyNodeName(track.template_id));
        }
        template_tracks.insert(track.template_id, track);
    }

    for (tid, bus) in &template_buses {
        if let TemplateOutputTarget::TemplateBus(target_tid) = bus.output {
            if template_tracks.contains_key(&target_tid) {
                return Err(TemplateInstantiationError::TargetNodeIsNotBus {
                    source: *tid,
                    target: target_tid,
                });
            }
            if !template_buses.contains_key(&target_tid) {
                return Err(TemplateInstantiationError::UnknownTemplateBusTarget {
                    source: *tid,
                    target: target_tid,
                });
            }
        }
    }

    for (tid, track) in &template_tracks {
        if let TemplateOutputTarget::TemplateBus(target_tid) = track.output {
            if template_tracks.contains_key(&target_tid) {
                return Err(TemplateInstantiationError::TargetNodeIsNotBus {
                    source: *tid,
                    target: target_tid,
                });
            }
            if !template_buses.contains_key(&target_tid) {
                return Err(TemplateInstantiationError::UnknownTemplateBusTarget {
                    source: *tid,
                    target: target_tid,
                });
            }
        }
    }

    detect_template_bus_cycle(&template_buses)?;

    let mut existing_bus_by_key: BTreeMap<String, &ExistingBus> = BTreeMap::new();
    let mut occupied_bus_names: BTreeSet<String> = BTreeSet::new();
    for bus in snapshot.buses.values() {
        let key = normalize_name(&bus.name);
        occupied_bus_names.insert(key.clone());
        existing_bus_by_key.entry(key).or_insert(bus);
    }

    let mut occupied_track_names: BTreeSet<String> = BTreeSet::new();
    for track in snapshot.tracks.values() {
        occupied_track_names.insert(normalize_name(&track.name));
    }

    let max_existing_bus_id = match snapshot.buses.keys().next_back() {
        Some(id) => id.0,
        None => 0,
    };
    let mut next_bus_id = snapshot
        .next_bus_id_hint
        .max(max_existing_bus_id.saturating_add(1));

    let max_existing_track_id = match snapshot.tracks.keys().next_back() {
        Some(id) => id.0,
        None => 0,
    };
    let mut next_track_id = snapshot
        .next_track_id_hint
        .max(max_existing_track_id.saturating_add(1));

    let mut bus_id_map: BTreeMap<TemplateNodeId, BusId> = BTreeMap::new();
    let mut bus_resolutions: BTreeMap<TemplateNodeId, BusResolution> = BTreeMap::new();
    let mut bus_final_names: BTreeMap<TemplateNodeId, String> = BTreeMap::new();
    let mut reused_template_buses: BTreeSet<TemplateNodeId> = BTreeSet::new();

    for (tid, spec) in &template_buses {
        let trimmed = spec.name.trim();
        let key = normalize_name(trimmed);
        if let Some(existing_bus) = existing_bus_by_key.get(&key).copied() {
            match options.bus_conflict_policy {
                BusNameConflictPolicy::AlwaysSuffix => {
                    let assigned = BusId(next_bus_id);
                    next_bus_id = next_bus_id.saturating_add(1);
                    let (resolved_name, suffix_index) =
                        allocate_suffixed_name(trimmed, &mut occupied_bus_names);
                    bus_id_map.insert(*tid, assigned);
                    bus_final_names.insert(*tid, resolved_name.clone());
                    bus_resolutions.insert(
                        *tid,
                        BusResolution::CreatedWithSuffix {
                            template_id: *tid,
                            assigned_bus_id: assigned,
                            original_name: trimmed.to_string(),
                            resolved_name,
                            suffix_index,
                        },
                    );
                }
                BusNameConflictPolicy::ReuseExistingStrict => {
                    if existing_bus.is_master {
                        return Err(TemplateInstantiationError::BusReuseConflictsWithMaster {
                            template_id: *tid,
                            bus_name: trimmed.to_string(),
                            master_bus_id: existing_bus.id,
                        });
                    }
                    if options.require_channel_match_on_reuse && existing_bus.layout != spec.layout
                    {
                        return Err(TemplateInstantiationError::BusReuseChannelMismatch {
                            template_id: *tid,
                            bus_name: trimmed.to_string(),
                            existing_layout: existing_bus.layout,
                            template_layout: spec.layout,
                        });
                    }
                    bus_id_map.insert(*tid, existing_bus.id);
                    bus_final_names.insert(*tid, existing_bus.name.clone());
                    reused_template_buses.insert(*tid);
                    bus_resolutions.insert(
                        *tid,
                        BusResolution::ReusedExisting {
                            template_id: *tid,
                            existing_bus_id: existing_bus.id,
                            bus_name: existing_bus.name.clone(),
                        },
                    );
                }
                BusNameConflictPolicy::ReuseExistingOrSuffix => {
                    let can_reuse = !existing_bus.is_master
                        && (!options.require_channel_match_on_reuse
                            || existing_bus.layout == spec.layout);
                    if can_reuse {
                        bus_id_map.insert(*tid, existing_bus.id);
                        bus_final_names.insert(*tid, existing_bus.name.clone());
                        reused_template_buses.insert(*tid);
                        bus_resolutions.insert(
                            *tid,
                            BusResolution::ReusedExisting {
                                template_id: *tid,
                                existing_bus_id: existing_bus.id,
                                bus_name: existing_bus.name.clone(),
                            },
                        );
                    } else {
                        let assigned = BusId(next_bus_id);
                        next_bus_id = next_bus_id.saturating_add(1);
                        let (resolved_name, suffix_index) =
                            allocate_suffixed_name(trimmed, &mut occupied_bus_names);
                        bus_id_map.insert(*tid, assigned);
                        bus_final_names.insert(*tid, resolved_name.clone());
                        bus_resolutions.insert(
                            *tid,
                            BusResolution::CreatedWithSuffix {
                                template_id: *tid,
                                assigned_bus_id: assigned,
                                original_name: trimmed.to_string(),
                                resolved_name,
                                suffix_index,
                            },
                        );
                    }
                }
            }
        } else if occupied_bus_names.contains(&key) {
            let assigned = BusId(next_bus_id);
            next_bus_id = next_bus_id.saturating_add(1);
            let (resolved_name, suffix_index) =
                allocate_suffixed_name(trimmed, &mut occupied_bus_names);
            bus_id_map.insert(*tid, assigned);
            bus_final_names.insert(*tid, resolved_name.clone());
            bus_resolutions.insert(
                *tid,
                BusResolution::CreatedWithSuffix {
                    template_id: *tid,
                    assigned_bus_id: assigned,
                    original_name: trimmed.to_string(),
                    resolved_name,
                    suffix_index,
                },
            );
        } else {
            let assigned = BusId(next_bus_id);
            next_bus_id = next_bus_id.saturating_add(1);
            occupied_bus_names.insert(key);
            bus_id_map.insert(*tid, assigned);
            bus_final_names.insert(*tid, trimmed.to_string());
            bus_resolutions.insert(
                *tid,
                BusResolution::Created {
                    template_id: *tid,
                    assigned_bus_id: assigned,
                    bus_name: trimmed.to_string(),
                },
            );
        }
    }

    let mut track_id_map: BTreeMap<TemplateNodeId, TrackId> = BTreeMap::new();
    let mut track_resolutions: BTreeMap<TemplateNodeId, TrackNameResolution> = BTreeMap::new();
    let mut track_final_names: BTreeMap<TemplateNodeId, String> = BTreeMap::new();

    for (tid, spec) in &template_tracks {
        let assigned = TrackId(next_track_id);
        next_track_id = next_track_id.saturating_add(1);
        let trimmed = spec.name.trim();
        let key = normalize_name(trimmed);
        track_id_map.insert(*tid, assigned);
        if options.track_conflict_policy == TrackNameConflictPolicy::AutoSuffix
            && occupied_track_names.contains(&key)
        {
            let (resolved_name, suffix_index) =
                allocate_suffixed_name(trimmed, &mut occupied_track_names);
            track_final_names.insert(*tid, resolved_name.clone());
            track_resolutions.insert(
                *tid,
                TrackNameResolution::Suffixed {
                    template_id: *tid,
                    assigned_track_id: assigned,
                    original_name: trimmed.to_string(),
                    resolved_name,
                    suffix_index,
                },
            );
        } else {
            occupied_track_names.insert(key);
            track_final_names.insert(*tid, trimmed.to_string());
            track_resolutions.insert(
                *tid,
                TrackNameResolution::Kept {
                    template_id: *tid,
                    assigned_track_id: assigned,
                    track_name: trimmed.to_string(),
                },
            );
        }
    }

    let mut hardware_fallbacks: Vec<HardwareFallbackRecord> = Vec::new();
    let mut reused_bus_route_skips: Vec<ReusedBusRouteSkipRecord> = Vec::new();
    let mut instantiated_buses: Vec<InstantiatedBus> = Vec::new();

    for (tid, spec) in &template_buses {
        let mapped_bus_id = match bus_id_map.get(tid) {
            Some(id) => *id,
            None => continue,
        };
        let resolved_name = match bus_final_names.get(tid) {
            Some(name) => name.clone(),
            None => spec.name.trim().to_string(),
        };
        if reused_template_buses.contains(tid) {
            reused_bus_route_skips.push(ReusedBusRouteSkipRecord {
                template_id: *tid,
                existing_bus_id: mapped_bus_id,
                bus_name: resolved_name.clone(),
                message: format!(
                    "模板分干总线「{}」（编号 {}）已复用工程既有总线（编号 {}），保留既有总线主输出路由并跳过模板出边覆盖。",
                    resolved_name, tid.0, mapped_bus_id.0
                ),
            });
            continue;
        }
        let output = match &spec.output {
            TemplateOutputTarget::TemplateBus(target_tid) => {
                let target_bus = match bus_id_map.get(target_tid) {
                    Some(id) => *id,
                    None => {
                        return Err(TemplateInstantiationError::UnknownTemplateBusTarget {
                            source: *tid,
                            target: *target_tid,
                        });
                    }
                };
                if target_bus == snapshot.master_bus_id {
                    ResolvedOutputTarget::MasterBus(target_bus)
                } else {
                    ResolvedOutputTarget::Bus(target_bus)
                }
            }
            TemplateOutputTarget::ProjectMaster => {
                ResolvedOutputTarget::MasterBus(snapshot.master_bus_id)
            }
            TemplateOutputTarget::HardwarePort(port_id) => resolve_hardware_output(
                snapshot,
                options,
                *tid,
                ProjectNodeRef::Bus(mapped_bus_id),
                &resolved_name,
                spec.layout,
                port_id,
                &mut hardware_fallbacks,
            )?,
        };
        instantiated_buses.push(InstantiatedBus {
            template_id: *tid,
            id: mapped_bus_id,
            name: resolved_name,
            role: spec.role,
            layout: spec.layout,
            output,
        });
    }

    let mut instantiated_tracks: Vec<InstantiatedTrack> = Vec::new();
    for (tid, spec) in &template_tracks {
        let mapped_track_id = match track_id_map.get(tid) {
            Some(id) => *id,
            None => continue,
        };
        let resolved_name = match track_final_names.get(tid) {
            Some(name) => name.clone(),
            None => spec.name.trim().to_string(),
        };
        let output = match &spec.output {
            TemplateOutputTarget::TemplateBus(target_tid) => {
                let target_bus = match bus_id_map.get(target_tid) {
                    Some(id) => *id,
                    None => {
                        return Err(TemplateInstantiationError::UnknownTemplateBusTarget {
                            source: *tid,
                            target: *target_tid,
                        });
                    }
                };
                if target_bus == snapshot.master_bus_id {
                    ResolvedOutputTarget::MasterBus(target_bus)
                } else {
                    ResolvedOutputTarget::Bus(target_bus)
                }
            }
            TemplateOutputTarget::ProjectMaster => {
                ResolvedOutputTarget::MasterBus(snapshot.master_bus_id)
            }
            TemplateOutputTarget::HardwarePort(port_id) => resolve_hardware_output(
                snapshot,
                options,
                *tid,
                ProjectNodeRef::Track(mapped_track_id),
                &resolved_name,
                spec.layout,
                port_id,
                &mut hardware_fallbacks,
            )?,
        };
        instantiated_tracks.push(InstantiatedTrack {
            template_id: *tid,
            id: mapped_track_id,
            name: resolved_name,
            layout: spec.layout,
            output,
        });
    }

    let mut signal_graph: BTreeMap<ProjectNodeRef, BTreeSet<ProjectNodeRef>> = BTreeMap::new();
    for bus in snapshot.buses.values() {
        match bus.output {
            ResolvedOutputTarget::Bus(target) | ResolvedOutputTarget::MasterBus(target) => {
                if target != bus.id {
                    add_graph_edge(
                        &mut signal_graph,
                        ProjectNodeRef::Bus(bus.id),
                        ProjectNodeRef::Bus(target),
                    );
                }
            }
            ResolvedOutputTarget::HardwarePort(_) => {}
        }
    }
    for track in snapshot.tracks.values() {
        match track.output {
            ResolvedOutputTarget::Bus(target) | ResolvedOutputTarget::MasterBus(target) => {
                add_graph_edge(
                    &mut signal_graph,
                    ProjectNodeRef::Track(track.id),
                    ProjectNodeRef::Bus(target),
                );
            }
            ResolvedOutputTarget::HardwarePort(_) => {}
        }
    }
    for send in &snapshot.sends {
        add_graph_edge(
            &mut signal_graph,
            send.source,
            ProjectNodeRef::Bus(send.target_bus),
        );
    }
    for sc in &snapshot.sidechains {
        add_graph_edge(&mut signal_graph, sc.source, sc.consumer);
    }
    for bus in &instantiated_buses {
        match bus.output {
            ResolvedOutputTarget::Bus(target) | ResolvedOutputTarget::MasterBus(target) => {
                add_graph_edge(
                    &mut signal_graph,
                    ProjectNodeRef::Bus(bus.id),
                    ProjectNodeRef::Bus(target),
                );
            }
            ResolvedOutputTarget::HardwarePort(_) => {}
        }
    }
    for track in &instantiated_tracks {
        match track.output {
            ResolvedOutputTarget::Bus(target) | ResolvedOutputTarget::MasterBus(target) => {
                add_graph_edge(
                    &mut signal_graph,
                    ProjectNodeRef::Track(track.id),
                    ProjectNodeRef::Bus(target),
                );
            }
            ResolvedOutputTarget::HardwarePort(_) => {}
        }
    }

    let resolve_template_node = |tid: TemplateNodeId| -> Option<ProjectNodeRef> {
        if let Some(track_id) = track_id_map.get(&tid) {
            Some(ProjectNodeRef::Track(*track_id))
        } else {
            bus_id_map
                .get(&tid)
                .map(|bus_id| ProjectNodeRef::Bus(*bus_id))
        }
    };

    let mut dangling_edge_audits: Vec<DanglingEdgeAuditRecord> = Vec::new();
    let mut active_sends: Vec<InstantiatedSendEdge> = Vec::new();
    let mut seen_sends: BTreeSet<(ProjectNodeRef, BusId, bool)> = snapshot
        .sends
        .iter()
        .map(|s| (s.source, s.target_bus, s.pre_fader))
        .collect();

    let mut sorted_sends: Vec<&TemplateSendEdgeSpec> = preset.sends.iter().collect();
    sorted_sends.sort_by(|a, b| {
        a.edge_id
            .cmp(&b.edge_id)
            .then_with(|| a.source_template_id.cmp(&b.source_template_id))
            .then_with(|| a.target_bus_template_id.cmp(&b.target_bus_template_id))
    });

    for send in sorted_sends {
        if !send.gain_db.is_finite()
            || send.gain_db < MIN_SEND_GAIN_DB
            || send.gain_db > MAX_SEND_GAIN_DB
        {
            dangling_edge_audits.push(DanglingEdgeAuditRecord {
                edge_kind: RoutingEdgeKind::Send,
                edge_id: send.edge_id.clone(),
                source_template_id: send.source_template_id,
                target_template_id: send.target_bus_template_id,
                reason: DanglingEdgeReason::InvalidGainValue,
                message: format!(
                    "发送边「{}」增益值无效（{} dB），已清理并记录审计。",
                    send.edge_id, send.gain_db
                ),
            });
            continue;
        }
        let source_ref = match resolve_template_node(send.source_template_id) {
            Some(node) => node,
            None => {
                dangling_edge_audits.push(DanglingEdgeAuditRecord {
                    edge_kind: RoutingEdgeKind::Send,
                    edge_id: send.edge_id.clone(),
                    source_template_id: send.source_template_id,
                    target_template_id: send.target_bus_template_id,
                    reason: DanglingEdgeReason::MissingSourceEndpoint,
                    message: format!(
                        "发送边「{}」源模板节点 {} 不存在，已作为悬空边清理。",
                        send.edge_id, send.source_template_id.0
                    ),
                });
                continue;
            }
        };
        if template_tracks.contains_key(&send.target_bus_template_id) {
            dangling_edge_audits.push(DanglingEdgeAuditRecord {
                edge_kind: RoutingEdgeKind::Send,
                edge_id: send.edge_id.clone(),
                source_template_id: send.source_template_id,
                target_template_id: send.target_bus_template_id,
                reason: DanglingEdgeReason::TargetIsNotBus,
                message: format!(
                    "发送边「{}」目标模板节点 {} 为普通轨道而非总线，已清理。",
                    send.edge_id, send.target_bus_template_id.0
                ),
            });
            continue;
        }
        let target_bus_id = match bus_id_map.get(&send.target_bus_template_id) {
            Some(id) => *id,
            None => {
                dangling_edge_audits.push(DanglingEdgeAuditRecord {
                    edge_kind: RoutingEdgeKind::Send,
                    edge_id: send.edge_id.clone(),
                    source_template_id: send.source_template_id,
                    target_template_id: send.target_bus_template_id,
                    reason: DanglingEdgeReason::MissingTargetEndpoint,
                    message: format!(
                        "发送边「{}」目标总线模板节点 {} 不存在，已作为悬空边清理。",
                        send.edge_id, send.target_bus_template_id.0
                    ),
                });
                continue;
            }
        };
        if target_bus_id == snapshot.master_bus_id && !options.allow_send_to_master {
            dangling_edge_audits.push(DanglingEdgeAuditRecord {
                edge_kind: RoutingEdgeKind::Send,
                edge_id: send.edge_id.clone(),
                source_template_id: send.source_template_id,
                target_template_id: send.target_bus_template_id,
                reason: DanglingEdgeReason::TargetIsMasterDisallowed,
                message: format!(
                    "发送边「{}」重映射后指向主总线（编号 {}），当前策略禁止直接发送至主总线，已清理。",
                    send.edge_id, target_bus_id.0
                ),
            });
            continue;
        }
        let target_ref = ProjectNodeRef::Bus(target_bus_id);
        if source_ref == target_ref {
            dangling_edge_audits.push(DanglingEdgeAuditRecord {
                edge_kind: RoutingEdgeKind::Send,
                edge_id: send.edge_id.clone(),
                source_template_id: send.source_template_id,
                target_template_id: send.target_bus_template_id,
                reason: DanglingEdgeReason::SelfLoopAfterRemap,
                message: format!(
                    "发送边「{}」在重映射后形成自环（节点指向自身），已清理。",
                    send.edge_id
                ),
            });
            continue;
        }
        if !seen_sends.insert((source_ref, target_bus_id, send.pre_fader)) {
            dangling_edge_audits.push(DanglingEdgeAuditRecord {
                edge_kind: RoutingEdgeKind::Send,
                edge_id: send.edge_id.clone(),
                source_template_id: send.source_template_id,
                target_template_id: send.target_bus_template_id,
                reason: DanglingEdgeReason::DuplicateEdgeCollapsed,
                message: format!(
                    "发送边「{}」与既有或前序发送边重复，已去重清理。",
                    send.edge_id
                ),
            });
            continue;
        }
        if graph_can_reach(&signal_graph, target_ref, source_ref) {
            seen_sends.remove(&(source_ref, target_bus_id, send.pre_fader));
            dangling_edge_audits.push(DanglingEdgeAuditRecord {
                edge_kind: RoutingEdgeKind::Send,
                edge_id: send.edge_id.clone(),
                source_template_id: send.source_template_id,
                target_template_id: send.target_bus_template_id,
                reason: DanglingEdgeReason::FeedbackCyclePrevented,
                message: format!(
                    "发送边「{}」会引入反馈信号环路，已阻断并清理。",
                    send.edge_id
                ),
            });
            continue;
        }
        add_graph_edge(&mut signal_graph, source_ref, target_ref);
        active_sends.push(InstantiatedSendEdge {
            edge_id: send.edge_id.clone(),
            source: source_ref,
            target_bus: target_bus_id,
            gain_db: send.gain_db,
            pre_fader: send.pre_fader,
            enabled: send.enabled,
        });
    }

    let mut active_sidechains: Vec<InstantiatedSidechainEdge> = Vec::new();
    let mut seen_sidechains: BTreeSet<(ProjectNodeRef, ProjectNodeRef, u32)> = snapshot
        .sidechains
        .iter()
        .map(|s| (s.consumer, s.source, s.bus_slot_index))
        .collect();

    let mut sorted_sidechains: Vec<&TemplateSidechainEdgeSpec> = preset.sidechains.iter().collect();
    sorted_sidechains.sort_by(|a, b| {
        a.edge_id
            .cmp(&b.edge_id)
            .then_with(|| a.consumer_template_id.cmp(&b.consumer_template_id))
            .then_with(|| a.source_template_id.cmp(&b.source_template_id))
            .then_with(|| a.bus_slot_index.cmp(&b.bus_slot_index))
    });

    for sc in sorted_sidechains {
        let source_ref = match resolve_template_node(sc.source_template_id) {
            Some(node) => node,
            None => {
                dangling_edge_audits.push(DanglingEdgeAuditRecord {
                    edge_kind: RoutingEdgeKind::Sidechain,
                    edge_id: sc.edge_id.clone(),
                    source_template_id: sc.source_template_id,
                    target_template_id: sc.consumer_template_id,
                    reason: DanglingEdgeReason::MissingSourceEndpoint,
                    message: format!(
                        "侧链边「{}」源模板节点 {} 不存在，已作为悬空边清理。",
                        sc.edge_id, sc.source_template_id.0
                    ),
                });
                continue;
            }
        };
        let consumer_ref = match resolve_template_node(sc.consumer_template_id) {
            Some(node) => node,
            None => {
                dangling_edge_audits.push(DanglingEdgeAuditRecord {
                    edge_kind: RoutingEdgeKind::Sidechain,
                    edge_id: sc.edge_id.clone(),
                    source_template_id: sc.source_template_id,
                    target_template_id: sc.consumer_template_id,
                    reason: DanglingEdgeReason::MissingTargetEndpoint,
                    message: format!(
                        "侧链边「{}」消费端模板节点 {} 不存在，已作为悬空边清理。",
                        sc.edge_id, sc.consumer_template_id.0
                    ),
                });
                continue;
            }
        };
        if source_ref == consumer_ref {
            dangling_edge_audits.push(DanglingEdgeAuditRecord {
                edge_kind: RoutingEdgeKind::Sidechain,
                edge_id: sc.edge_id.clone(),
                source_template_id: sc.source_template_id,
                target_template_id: sc.consumer_template_id,
                reason: DanglingEdgeReason::SelfLoopAfterRemap,
                message: format!(
                    "侧链边「{}」在重映射后形成自环（节点侧链输入指向自身），已清理。",
                    sc.edge_id
                ),
            });
            continue;
        }
        if !seen_sidechains.insert((consumer_ref, source_ref, sc.bus_slot_index)) {
            dangling_edge_audits.push(DanglingEdgeAuditRecord {
                edge_kind: RoutingEdgeKind::Sidechain,
                edge_id: sc.edge_id.clone(),
                source_template_id: sc.source_template_id,
                target_template_id: sc.consumer_template_id,
                reason: DanglingEdgeReason::DuplicateEdgeCollapsed,
                message: format!(
                    "侧链边「{}」与既有或前序侧链槽位（槽位 {}）重复，已去重清理。",
                    sc.edge_id, sc.bus_slot_index
                ),
            });
            continue;
        }
        if graph_can_reach(&signal_graph, consumer_ref, source_ref) {
            seen_sidechains.remove(&(consumer_ref, source_ref, sc.bus_slot_index));
            dangling_edge_audits.push(DanglingEdgeAuditRecord {
                edge_kind: RoutingEdgeKind::Sidechain,
                edge_id: sc.edge_id.clone(),
                source_template_id: sc.source_template_id,
                target_template_id: sc.consumer_template_id,
                reason: DanglingEdgeReason::FeedbackCyclePrevented,
                message: format!("侧链边「{}」会引入侧链反馈环路，已阻断并清理。", sc.edge_id),
            });
            continue;
        }
        add_graph_edge(&mut signal_graph, source_ref, consumer_ref);
        active_sidechains.push(InstantiatedSidechainEdge {
            edge_id: sc.edge_id.clone(),
            consumer: consumer_ref,
            source: source_ref,
            tap_point: sc.tap_point,
            bus_slot_index: sc.bus_slot_index,
        });
    }

    let suffixed_tracks = track_resolutions
        .values()
        .filter(|r| matches!(r, TrackNameResolution::Suffixed { .. }))
        .count();
    let reused_buses = bus_resolutions
        .values()
        .filter(|r| matches!(r, BusResolution::ReusedExisting { .. }))
        .count();
    let suffixed_buses = bus_resolutions
        .values()
        .filter(|r| matches!(r, BusResolution::CreatedWithSuffix { .. }))
        .count();
    let cleaned_dangling_sends = dangling_edge_audits
        .iter()
        .filter(|r| r.edge_kind == RoutingEdgeKind::Send)
        .count();
    let cleaned_dangling_sidechains = dangling_edge_audits
        .iter()
        .filter(|r| r.edge_kind == RoutingEdgeKind::Sidechain)
        .count();

    let summary = InstantiationAuditSummary {
        created_tracks: instantiated_tracks.len(),
        suffixed_tracks,
        created_buses: instantiated_buses.len(),
        reused_buses,
        suffixed_buses,
        hardware_fallbacks: hardware_fallbacks.len(),
        active_sends: active_sends.len(),
        active_sidechains: active_sidechains.len(),
        cleaned_dangling_sends,
        cleaned_dangling_sidechains,
        skipped_reused_bus_routes: reused_bus_route_skips.len(),
    };

    Ok(InstantiationPlan {
        preset_id: preset.preset_id.clone(),
        preset_name: preset.preset_name.clone(),
        track_id_map,
        bus_id_map,
        bus_resolutions,
        track_resolutions,
        instantiated_tracks,
        instantiated_buses,
        active_sends,
        active_sidechains,
        hardware_fallbacks,
        dangling_edge_audits,
        reused_bus_route_skips,
        summary,
    })
}

pub fn apply_instantiation_to_snapshot(
    snapshot: &ProjectRoutingSnapshot,
    plan: &InstantiationPlan,
) -> Result<ProjectRoutingSnapshot, TemplateInstantiationError> {
    validate_existing_project_buses(snapshot)?;

    let mut updated = snapshot.clone();
    for bus in &plan.instantiated_buses {
        if updated.buses.contains_key(&bus.id) {
            return Err(TemplateInstantiationError::ApplyConflictDuplicateBusId(
                bus.id,
            ));
        }
        updated.buses.insert(
            bus.id,
            ExistingBus {
                id: bus.id,
                name: bus.name.clone(),
                layout: bus.layout,
                is_master: false,
                output: bus.output.clone(),
            },
        );
    }

    for track in &plan.instantiated_tracks {
        if updated.tracks.contains_key(&track.id) {
            return Err(TemplateInstantiationError::ApplyConflictDuplicateTrackId(
                track.id,
            ));
        }
        updated.tracks.insert(
            track.id,
            ExistingTrack {
                id: track.id,
                name: track.name.clone(),
                layout: track.layout,
                output: track.output.clone(),
            },
        );
    }

    for send in &plan.active_sends {
        updated.sends.push(ExistingSendEdge {
            edge_id: send.edge_id.clone(),
            source: send.source,
            target_bus: send.target_bus,
            gain_db: send.gain_db,
            pre_fader: send.pre_fader,
            enabled: send.enabled,
        });
    }

    for sc in &plan.active_sidechains {
        updated.sidechains.push(ExistingSidechainEdge {
            edge_id: sc.edge_id.clone(),
            consumer: sc.consumer,
            source: sc.source,
            tap_point: sc.tap_point,
            bus_slot_index: sc.bus_slot_index,
        });
    }

    let max_bus = match updated.buses.keys().next_back() {
        Some(id) => id.0,
        None => 0,
    };
    let max_track = match updated.tracks.keys().next_back() {
        Some(id) => id.0,
        None => 0,
    };
    updated.next_bus_id_hint = updated.next_bus_id_hint.max(max_bus.saturating_add(1));
    updated.next_track_id_hint = updated.next_track_id_hint.max(max_track.saturating_add(1));

    Ok(updated)
}

#[cfg(test)]
mod tests;

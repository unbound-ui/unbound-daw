use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct NodeId(pub u64);

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct RouteId(pub u64);

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct SlotIndex(pub u16);

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum BusKind {
    AudioTrack,
    GroupBus,
    FxBus,
    MasterBus,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum SignalTapPoint {
    PreFader,
    PostFader,
    PostPan,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum RouteKind {
    MainAudio,
    SidechainKey,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BusNodeSpec {
    pub id: NodeId,
    pub label: String,
    pub kind: BusKind,
    pub processing_latency_samples: u32,
    pub max_sidechain_inputs: u16,
    pub allowed_tap_points: BTreeSet<SignalTapPoint>,
    pub enabled: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MainAudioRoute {
    pub id: RouteId,
    pub source: NodeId,
    pub target: NodeId,
    pub enabled: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SidechainKeyRoute {
    pub id: RouteId,
    pub source: NodeId,
    pub tap_point: SignalTapPoint,
    pub target: NodeId,
    pub slot: SlotIndex,
    pub trim_db_milli: i32,
    pub hpf_hz: u32,
    pub invert_polarity: bool,
    pub enabled: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DagBudget {
    pub max_nodes: usize,
    pub max_routes: usize,
    pub max_chain_depth: u32,
    pub max_latency_samples: u32,
    pub max_fan_in_per_target: u16,
    pub max_skew_samples: u32,
    pub sample_rate_hz: u32,
    pub min_trim_db_milli: i32,
    pub max_trim_db_milli: i32,
    pub min_hpf_hz: u32,
    pub max_hpf_hz: u32,
}

impl DagBudget {
    pub fn studio_default() -> Self {
        Self {
            max_nodes: 256,
            max_routes: 512,
            max_chain_depth: 16,
            max_latency_samples: 192_000,
            max_fan_in_per_target: 16,
            max_skew_samples: 96_000,
            sample_rate_hz: 48_000,
            min_trim_db_milli: -60_000,
            max_trim_db_milli: 24_000,
            min_hpf_hz: 0,
            max_hpf_hz: 20_000,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SidechainDagSpec {
    pub budget: DagBudget,
    pub nodes: Vec<BusNodeSpec>,
    pub main_routes: Vec<MainAudioRoute>,
    pub sidechain_routes: Vec<SidechainKeyRoute>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RouteCompensation {
    pub route_id: RouteId,
    pub route_kind: RouteKind,
    pub source: NodeId,
    pub target: NodeId,
    pub raw_arrival_samples: u32,
    pub aligned_arrival_samples: u32,
    pub compensation_samples: u32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConvergenceReport {
    pub target: NodeId,
    pub main_input_count: u16,
    pub sidechain_input_count: u16,
    pub min_arrival_samples: u32,
    pub max_arrival_samples: u32,
    pub skew_samples: u32,
    pub aligned_arrival_samples: u32,
    pub has_polarity_mix: bool,
    pub max_sidechain_trim_db_milli: Option<i32>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SidechainDagPlan {
    pub topo_order: Vec<NodeId>,
    pub node_arrival_latency: BTreeMap<NodeId, u32>,
    pub node_output_latency: BTreeMap<NodeId, u32>,
    pub node_depth: BTreeMap<NodeId, u32>,
    pub route_compensations: BTreeMap<RouteId, RouteCompensation>,
    pub convergence_reports: BTreeMap<NodeId, ConvergenceReport>,
    pub max_depth: u32,
    pub total_system_latency_samples: u32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SidechainDagErrorKind {
    InvalidBudget {
        field: String,
        value: String,
    },
    NodeLimitExceeded {
        actual: usize,
        limit: usize,
    },
    RouteLimitExceeded {
        actual: usize,
        limit: usize,
    },
    DuplicateNodeId {
        node: NodeId,
    },
    DuplicateRouteId {
        route: RouteId,
    },
    UnknownNode {
        route: RouteId,
        node: NodeId,
        is_source: bool,
    },
    DisabledEndpoint {
        route: RouteId,
        node: NodeId,
    },
    SelfLoop {
        route: RouteId,
        node: NodeId,
        route_kind: RouteKind,
    },
    DisallowedMasterSource {
        route: RouteId,
        source: NodeId,
    },
    DisallowedSidechainTarget {
        route: RouteId,
        target: NodeId,
        kind: BusKind,
    },
    DisallowedTapPoint {
        route: RouteId,
        source: NodeId,
        tap_point: SignalTapPoint,
    },
    SlotCollision {
        target: NodeId,
        slot: SlotIndex,
        first_route: RouteId,
        second_route: RouteId,
    },
    SidechainFanInExceeded {
        target: NodeId,
        actual: u16,
        limit: u16,
    },
    TrimOutOfRange {
        route: RouteId,
        trim_db_milli: i32,
        min_db_milli: i32,
        max_db_milli: i32,
    },
    HpfOutOfRange {
        route: RouteId,
        hpf_hz: u32,
        min_hz: u32,
        max_hz: u32,
    },
    CycleDetected {
        path: Vec<NodeId>,
    },
    DepthLimitExceeded {
        node: NodeId,
        depth: u32,
        limit: u32,
    },
    LatencyOverflow {
        node: NodeId,
    },
    LatencyLimitExceeded {
        node: NodeId,
        latency_samples: u32,
        limit_samples: u32,
    },
    SkewLimitExceeded {
        target: NodeId,
        skew_samples: u32,
        limit_samples: u32,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SidechainDagError {
    pub kind: SidechainDagErrorKind,
}

impl SidechainDagError {
    fn new(kind: SidechainDagErrorKind) -> Self {
        Self { kind }
    }
}

impl fmt::Display for SidechainDagError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.kind {
            SidechainDagErrorKind::InvalidBudget { field, value } => {
                write!(f, "预算参数无效：{} = {}", field, value)
            }
            SidechainDagErrorKind::NodeLimitExceeded { actual, limit } => {
                write!(f, "节点数量超出预算上限：实际 {}，上限 {}", actual, limit)
            }
            SidechainDagErrorKind::RouteLimitExceeded { actual, limit } => {
                write!(f, "路由数量超出预算上限：实际 {}，上限 {}", actual, limit)
            }
            SidechainDagErrorKind::DuplicateNodeId { node } => {
                write!(f, "检测到重复节点编号：{}", node.0)
            }
            SidechainDagErrorKind::DuplicateRouteId { route } => {
                write!(f, "检测到重复路由编号：{}", route.0)
            }
            SidechainDagErrorKind::UnknownNode {
                route,
                node,
                is_source,
            } => {
                let role = if *is_source {
                    "源节点"
                } else {
                    "目标节点"
                };
                write!(f, "路由 {} 引用了不存在的{}：{}", route.0, role, node.0)
            }
            SidechainDagErrorKind::DisabledEndpoint { route, node } => {
                write!(f, "启用中的路由 {} 连接到了已禁用节点：{}", route.0, node.0)
            }
            SidechainDagErrorKind::SelfLoop {
                route,
                node,
                route_kind,
            } => {
                let label = match route_kind {
                    RouteKind::MainAudio => "主音频",
                    RouteKind::SidechainKey => "侧链键控",
                };
                write!(
                    f,
                    "检测到{}自环：路由 {} 在节点 {} 上首尾相连",
                    label, route.0, node.0
                )
            }
            SidechainDagErrorKind::DisallowedMasterSource { route, source } => {
                write!(
                    f,
                    "侧链键控路由 {} 不允许从主总线节点 {} 取样",
                    route.0, source.0
                )
            }
            SidechainDagErrorKind::DisallowedSidechainTarget {
                route,
                target,
                kind,
            } => {
                let kind_label = match kind {
                    BusKind::AudioTrack => "音频轨",
                    BusKind::GroupBus => "编组总线",
                    BusKind::FxBus => "效果总线",
                    BusKind::MasterBus => "主总线",
                };
                write!(
                    f,
                    "侧链键控路由 {} 目标节点 {} 类型为{}，不允许作为侧链输入目标",
                    route.0, target.0, kind_label
                )
            }
            SidechainDagErrorKind::DisallowedTapPoint {
                route,
                source,
                tap_point,
            } => {
                let tap_label = match tap_point {
                    SignalTapPoint::PreFader => "推子前",
                    SignalTapPoint::PostFader => "推子后",
                    SignalTapPoint::PostPan => "声像后",
                };
                write!(
                    f,
                    "侧链键控路由 {} 在源节点 {} 上使用了未开放的取样点：{}",
                    route.0, source.0, tap_label
                )
            }
            SidechainDagErrorKind::SlotCollision {
                target,
                slot,
                first_route,
                second_route,
            } => {
                write!(
                    f,
                    "目标节点 {} 的侧链槽位 {} 发生冲突：路由 {} 与路由 {} 重复占用",
                    target.0, slot.0, first_route.0, second_route.0
                )
            }
            SidechainDagErrorKind::SidechainFanInExceeded {
                target,
                actual,
                limit,
            } => {
                write!(
                    f,
                    "目标节点 {} 的侧链汇合路数超出上限：实际 {}，上限 {}",
                    target.0, actual, limit
                )
            }
            SidechainDagErrorKind::TrimOutOfRange {
                route,
                trim_db_milli,
                min_db_milli,
                max_db_milli,
            } => {
                write!(
                    f,
                    "侧链键控路由 {} 增益微调 {} 毫分贝超出允许范围 [{}, {}]",
                    route.0, trim_db_milli, min_db_milli, max_db_milli
                )
            }
            SidechainDagErrorKind::HpfOutOfRange {
                route,
                hpf_hz,
                min_hz,
                max_hz,
            } => {
                write!(
                    f,
                    "侧链键控路由 {} 高通截止频率 {} 赫兹超出允许范围 [{}, {}]",
                    route.0, hpf_hz, min_hz, max_hz
                )
            }
            SidechainDagErrorKind::CycleDetected { path } => {
                let joined = path
                    .iter()
                    .map(|n| n.0.to_string())
                    .collect::<Vec<_>>()
                    .join(" -> ");
                write!(f, "检测到信号反馈环路：{}", joined)
            }
            SidechainDagErrorKind::DepthLimitExceeded { node, depth, limit } => {
                write!(
                    f,
                    "节点 {} 路由链路深度 {} 超出上限 {}",
                    node.0, depth, limit
                )
            }
            SidechainDagErrorKind::LatencyOverflow { node } => {
                write!(f, "节点 {} 累计延迟计算发生整数溢出", node.0)
            }
            SidechainDagErrorKind::LatencyLimitExceeded {
                node,
                latency_samples,
                limit_samples,
            } => {
                write!(
                    f,
                    "节点 {} 累计延迟 {} 采样点超出预算上限 {}",
                    node.0, latency_samples, limit_samples
                )
            }
            SidechainDagErrorKind::SkewLimitExceeded {
                target,
                skew_samples,
                limit_samples,
            } => {
                write!(
                    f,
                    "目标节点 {} 多源汇合延迟差 {} 采样点超出允许偏差上限 {}",
                    target.0, skew_samples, limit_samples
                )
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct EdgeRef {
    route_id: RouteId,
    route_kind: RouteKind,
    source: NodeId,
    target: NodeId,
    trim_db_milli: Option<i32>,
    invert_polarity: bool,
}

fn validate_budget(budget: &DagBudget) -> Result<(), SidechainDagError> {
    if budget.max_nodes == 0 {
        return Err(SidechainDagError::new(
            SidechainDagErrorKind::InvalidBudget {
                field: "max_nodes".to_string(),
                value: budget.max_nodes.to_string(),
            },
        ));
    }
    if budget.max_routes == 0 {
        return Err(SidechainDagError::new(
            SidechainDagErrorKind::InvalidBudget {
                field: "max_routes".to_string(),
                value: budget.max_routes.to_string(),
            },
        ));
    }
    if budget.sample_rate_hz == 0 {
        return Err(SidechainDagError::new(
            SidechainDagErrorKind::InvalidBudget {
                field: "sample_rate_hz".to_string(),
                value: budget.sample_rate_hz.to_string(),
            },
        ));
    }
    if budget.min_trim_db_milli > budget.max_trim_db_milli {
        return Err(SidechainDagError::new(
            SidechainDagErrorKind::InvalidBudget {
                field: "trim_db_milli".to_string(),
                value: format!("{}..{}", budget.min_trim_db_milli, budget.max_trim_db_milli),
            },
        ));
    }
    if budget.min_hpf_hz > budget.max_hpf_hz {
        return Err(SidechainDagError::new(
            SidechainDagErrorKind::InvalidBudget {
                field: "hpf_hz".to_string(),
                value: format!("{}..{}", budget.min_hpf_hz, budget.max_hpf_hz),
            },
        ));
    }
    if budget.max_hpf_hz > budget.sample_rate_hz / 2 {
        return Err(SidechainDagError::new(
            SidechainDagErrorKind::InvalidBudget {
                field: "max_hpf_hz".to_string(),
                value: budget.max_hpf_hz.to_string(),
            },
        ));
    }
    Ok(())
}

fn find_cycle_path(
    active_nodes: &BTreeSet<NodeId>,
    adjacency: &BTreeMap<NodeId, BTreeSet<NodeId>>,
) -> Option<Vec<NodeId>> {
    let mut color: BTreeMap<NodeId, u8> = BTreeMap::new();
    let mut stack: Vec<NodeId> = Vec::new();

    for &start in active_nodes {
        if color.get(&start).copied().unwrap_or(0) != 0 {
            continue;
        }
        if let Some(cycle) = dfs_cycle(start, adjacency, &mut color, &mut stack) {
            return Some(cycle);
        }
    }
    None
}

fn dfs_cycle(
    node: NodeId,
    adjacency: &BTreeMap<NodeId, BTreeSet<NodeId>>,
    color: &mut BTreeMap<NodeId, u8>,
    stack: &mut Vec<NodeId>,
) -> Option<Vec<NodeId>> {
    color.insert(node, 1);
    stack.push(node);

    if let Some(neighbors) = adjacency.get(&node) {
        for &next in neighbors {
            let state = color.get(&next).copied().unwrap_or(0);
            if state == 1 {
                if let Some(pos) = stack.iter().position(|&item| item == next) {
                    let mut cycle = stack[pos..].to_vec();
                    cycle.push(next);
                    return Some(cycle);
                }
            } else if state == 0
                && let Some(cycle) = dfs_cycle(next, adjacency, color, stack)
            {
                return Some(cycle);
            }
        }
    }

    stack.pop();
    color.insert(node, 2);
    None
}

pub fn validate_and_plan(spec: &SidechainDagSpec) -> Result<SidechainDagPlan, SidechainDagError> {
    validate_budget(&spec.budget)?;

    if spec.nodes.len() > spec.budget.max_nodes {
        return Err(SidechainDagError::new(
            SidechainDagErrorKind::NodeLimitExceeded {
                actual: spec.nodes.len(),
                limit: spec.budget.max_nodes,
            },
        ));
    }

    let total_routes = spec
        .main_routes
        .len()
        .saturating_add(spec.sidechain_routes.len());
    if total_routes > spec.budget.max_routes {
        return Err(SidechainDagError::new(
            SidechainDagErrorKind::RouteLimitExceeded {
                actual: total_routes,
                limit: spec.budget.max_routes,
            },
        ));
    }

    let mut nodes_by_id: BTreeMap<NodeId, &BusNodeSpec> = BTreeMap::new();
    let mut active_nodes: BTreeSet<NodeId> = BTreeSet::new();
    for node in &spec.nodes {
        if nodes_by_id.contains_key(&node.id) {
            return Err(SidechainDagError::new(
                SidechainDagErrorKind::DuplicateNodeId { node: node.id },
            ));
        }
        nodes_by_id.insert(node.id, node);
        if node.enabled {
            active_nodes.insert(node.id);
        }
    }

    let mut seen_route_ids: BTreeSet<RouteId> = BTreeSet::new();
    let mut active_edges: Vec<EdgeRef> = Vec::new();
    let mut slot_owners: BTreeMap<(NodeId, SlotIndex), RouteId> = BTreeMap::new();
    let mut sidechain_counts: BTreeMap<NodeId, u16> = BTreeMap::new();

    for route in &spec.main_routes {
        if !seen_route_ids.insert(route.id) {
            return Err(SidechainDagError::new(
                SidechainDagErrorKind::DuplicateRouteId { route: route.id },
            ));
        }
        if !route.enabled {
            continue;
        }
        let source_node = match nodes_by_id.get(&route.source) {
            Some(node) => *node,
            None => {
                return Err(SidechainDagError::new(SidechainDagErrorKind::UnknownNode {
                    route: route.id,
                    node: route.source,
                    is_source: true,
                }));
            }
        };
        let target_node = match nodes_by_id.get(&route.target) {
            Some(node) => *node,
            None => {
                return Err(SidechainDagError::new(SidechainDagErrorKind::UnknownNode {
                    route: route.id,
                    node: route.target,
                    is_source: false,
                }));
            }
        };
        if !source_node.enabled {
            return Err(SidechainDagError::new(
                SidechainDagErrorKind::DisabledEndpoint {
                    route: route.id,
                    node: route.source,
                },
            ));
        }
        if !target_node.enabled {
            return Err(SidechainDagError::new(
                SidechainDagErrorKind::DisabledEndpoint {
                    route: route.id,
                    node: route.target,
                },
            ));
        }
        if route.source == route.target {
            return Err(SidechainDagError::new(SidechainDagErrorKind::SelfLoop {
                route: route.id,
                node: route.source,
                route_kind: RouteKind::MainAudio,
            }));
        }
        active_edges.push(EdgeRef {
            route_id: route.id,
            route_kind: RouteKind::MainAudio,
            source: route.source,
            target: route.target,
            trim_db_milli: None,
            invert_polarity: false,
        });
    }

    for route in &spec.sidechain_routes {
        if !seen_route_ids.insert(route.id) {
            return Err(SidechainDagError::new(
                SidechainDagErrorKind::DuplicateRouteId { route: route.id },
            ));
        }
        if !route.enabled {
            continue;
        }
        let source_node = match nodes_by_id.get(&route.source) {
            Some(node) => *node,
            None => {
                return Err(SidechainDagError::new(SidechainDagErrorKind::UnknownNode {
                    route: route.id,
                    node: route.source,
                    is_source: true,
                }));
            }
        };
        let target_node = match nodes_by_id.get(&route.target) {
            Some(node) => *node,
            None => {
                return Err(SidechainDagError::new(SidechainDagErrorKind::UnknownNode {
                    route: route.id,
                    node: route.target,
                    is_source: false,
                }));
            }
        };
        if !source_node.enabled {
            return Err(SidechainDagError::new(
                SidechainDagErrorKind::DisabledEndpoint {
                    route: route.id,
                    node: route.source,
                },
            ));
        }
        if !target_node.enabled {
            return Err(SidechainDagError::new(
                SidechainDagErrorKind::DisabledEndpoint {
                    route: route.id,
                    node: route.target,
                },
            ));
        }
        if route.source == route.target {
            return Err(SidechainDagError::new(SidechainDagErrorKind::SelfLoop {
                route: route.id,
                node: route.source,
                route_kind: RouteKind::SidechainKey,
            }));
        }
        if source_node.kind == BusKind::MasterBus {
            return Err(SidechainDagError::new(
                SidechainDagErrorKind::DisallowedMasterSource {
                    route: route.id,
                    source: route.source,
                },
            ));
        }
        if target_node.kind == BusKind::AudioTrack {
            return Err(SidechainDagError::new(
                SidechainDagErrorKind::DisallowedSidechainTarget {
                    route: route.id,
                    target: route.target,
                    kind: target_node.kind,
                },
            ));
        }
        if !source_node.allowed_tap_points.contains(&route.tap_point) {
            return Err(SidechainDagError::new(
                SidechainDagErrorKind::DisallowedTapPoint {
                    route: route.id,
                    source: route.source,
                    tap_point: route.tap_point,
                },
            ));
        }
        if route.trim_db_milli < spec.budget.min_trim_db_milli
            || route.trim_db_milli > spec.budget.max_trim_db_milli
        {
            return Err(SidechainDagError::new(
                SidechainDagErrorKind::TrimOutOfRange {
                    route: route.id,
                    trim_db_milli: route.trim_db_milli,
                    min_db_milli: spec.budget.min_trim_db_milli,
                    max_db_milli: spec.budget.max_trim_db_milli,
                },
            ));
        }
        if route.hpf_hz < spec.budget.min_hpf_hz || route.hpf_hz > spec.budget.max_hpf_hz {
            return Err(SidechainDagError::new(
                SidechainDagErrorKind::HpfOutOfRange {
                    route: route.id,
                    hpf_hz: route.hpf_hz,
                    min_hz: spec.budget.min_hpf_hz,
                    max_hz: spec.budget.max_hpf_hz,
                },
            ));
        }
        let slot_key = (route.target, route.slot);
        if let Some(&first_route) = slot_owners.get(&slot_key) {
            return Err(SidechainDagError::new(
                SidechainDagErrorKind::SlotCollision {
                    target: route.target,
                    slot: route.slot,
                    first_route,
                    second_route: route.id,
                },
            ));
        }
        slot_owners.insert(slot_key, route.id);

        let count_entry = sidechain_counts.entry(route.target).or_insert(0);
        *count_entry = count_entry.saturating_add(1);
        let limit = target_node
            .max_sidechain_inputs
            .min(spec.budget.max_fan_in_per_target);
        if *count_entry > limit {
            return Err(SidechainDagError::new(
                SidechainDagErrorKind::SidechainFanInExceeded {
                    target: route.target,
                    actual: *count_entry,
                    limit,
                },
            ));
        }

        active_edges.push(EdgeRef {
            route_id: route.id,
            route_kind: RouteKind::SidechainKey,
            source: route.source,
            target: route.target,
            trim_db_milli: Some(route.trim_db_milli),
            invert_polarity: route.invert_polarity,
        });
    }

    let mut adjacency: BTreeMap<NodeId, BTreeSet<NodeId>> = BTreeMap::new();
    let mut incoming_edges: BTreeMap<NodeId, Vec<EdgeRef>> = BTreeMap::new();
    let mut in_degree: BTreeMap<NodeId, usize> = BTreeMap::new();

    for &node_id in &active_nodes {
        adjacency.insert(node_id, BTreeSet::new());
        incoming_edges.insert(node_id, Vec::new());
        in_degree.insert(node_id, 0);
    }

    for edge in &active_edges {
        if let Some(neighbors) = adjacency.get_mut(&edge.source)
            && neighbors.insert(edge.target)
            && let Some(deg) = in_degree.get_mut(&edge.target)
        {
            *deg = deg.saturating_add(1);
        }
        if let Some(list) = incoming_edges.get_mut(&edge.target) {
            list.push(*edge);
        }
    }

    let mut ready: BTreeSet<NodeId> = in_degree
        .iter()
        .filter(|(_, deg)| **deg == 0)
        .map(|(node_id, _)| *node_id)
        .collect();
    let mut topo_order: Vec<NodeId> = Vec::with_capacity(active_nodes.len());

    while let Some(node_id) = ready.pop_first() {
        topo_order.push(node_id);
        if let Some(neighbors) = adjacency.get(&node_id) {
            for &next in neighbors {
                if let Some(deg) = in_degree.get_mut(&next) {
                    *deg = deg.saturating_sub(1);
                    if *deg == 0 {
                        ready.insert(next);
                    }
                }
            }
        }
    }

    if topo_order.len() != active_nodes.len() {
        let cycle_path = find_cycle_path(&active_nodes, &adjacency).unwrap_or_default();
        return Err(SidechainDagError::new(
            SidechainDagErrorKind::CycleDetected { path: cycle_path },
        ));
    }

    let mut node_arrival_latency: BTreeMap<NodeId, u32> = BTreeMap::new();
    let mut node_output_latency: BTreeMap<NodeId, u32> = BTreeMap::new();
    let mut node_depth: BTreeMap<NodeId, u32> = BTreeMap::new();
    let mut route_compensations: BTreeMap<RouteId, RouteCompensation> = BTreeMap::new();
    let mut convergence_reports: BTreeMap<NodeId, ConvergenceReport> = BTreeMap::new();
    let mut max_depth: u32 = 0;
    let mut total_system_latency_samples: u32 = 0;

    for &node_id in &topo_order {
        let node_spec = match nodes_by_id.get(&node_id) {
            Some(spec_ref) => *spec_ref,
            None => continue,
        };
        let edges = incoming_edges
            .get(&node_id)
            .map(|items| items.as_slice())
            .unwrap_or(&[]);

        if edges.is_empty() {
            let output_latency = node_spec.processing_latency_samples;
            if output_latency > spec.budget.max_latency_samples {
                return Err(SidechainDagError::new(
                    SidechainDagErrorKind::LatencyLimitExceeded {
                        node: node_id,
                        latency_samples: output_latency,
                        limit_samples: spec.budget.max_latency_samples,
                    },
                ));
            }
            node_arrival_latency.insert(node_id, 0);
            node_output_latency.insert(node_id, output_latency);
            node_depth.insert(node_id, 0);
            total_system_latency_samples = total_system_latency_samples.max(output_latency);
            continue;
        }

        let mut min_arrival: u32 = u32::MAX;
        let mut max_arrival: u32 = 0;
        let mut computed_depth: u32 = 0;
        let mut main_input_count: u16 = 0;
        let mut sidechain_input_count: u16 = 0;
        let mut has_normal_polarity = false;
        let mut has_inverted_polarity = false;
        let mut max_sidechain_trim: Option<i32> = None;

        for edge in edges {
            let src_out = node_output_latency.get(&edge.source).copied().unwrap_or(0);
            let src_depth = node_depth.get(&edge.source).copied().unwrap_or(0);
            min_arrival = min_arrival.min(src_out);
            max_arrival = max_arrival.max(src_out);
            computed_depth = computed_depth.max(src_depth.saturating_add(1));

            match edge.route_kind {
                RouteKind::MainAudio => {
                    main_input_count = main_input_count.saturating_add(1);
                }
                RouteKind::SidechainKey => {
                    sidechain_input_count = sidechain_input_count.saturating_add(1);
                    if edge.invert_polarity {
                        has_inverted_polarity = true;
                    } else {
                        has_normal_polarity = true;
                    }
                    if let Some(trim) = edge.trim_db_milli {
                        max_sidechain_trim = Some(match max_sidechain_trim {
                            Some(current) => current.max(trim),
                            None => trim,
                        });
                    }
                }
            }
        }

        if computed_depth > spec.budget.max_chain_depth {
            return Err(SidechainDagError::new(
                SidechainDagErrorKind::DepthLimitExceeded {
                    node: node_id,
                    depth: computed_depth,
                    limit: spec.budget.max_chain_depth,
                },
            ));
        }

        let skew_samples = max_arrival.saturating_sub(min_arrival);
        if edges.len() > 1 && skew_samples > spec.budget.max_skew_samples {
            return Err(SidechainDagError::new(
                SidechainDagErrorKind::SkewLimitExceeded {
                    target: node_id,
                    skew_samples,
                    limit_samples: spec.budget.max_skew_samples,
                },
            ));
        }

        let output_latency = max_arrival
            .checked_add(node_spec.processing_latency_samples)
            .ok_or_else(|| {
                SidechainDagError::new(SidechainDagErrorKind::LatencyOverflow { node: node_id })
            })?;

        if output_latency > spec.budget.max_latency_samples {
            return Err(SidechainDagError::new(
                SidechainDagErrorKind::LatencyLimitExceeded {
                    node: node_id,
                    latency_samples: output_latency,
                    limit_samples: spec.budget.max_latency_samples,
                },
            ));
        }

        for edge in edges {
            let src_out = node_output_latency.get(&edge.source).copied().unwrap_or(0);
            let compensation_samples = max_arrival.saturating_sub(src_out);
            route_compensations.insert(
                edge.route_id,
                RouteCompensation {
                    route_id: edge.route_id,
                    route_kind: edge.route_kind,
                    source: edge.source,
                    target: edge.target,
                    raw_arrival_samples: src_out,
                    aligned_arrival_samples: max_arrival,
                    compensation_samples,
                },
            );
        }

        convergence_reports.insert(
            node_id,
            ConvergenceReport {
                target: node_id,
                main_input_count,
                sidechain_input_count,
                min_arrival_samples: min_arrival,
                max_arrival_samples: max_arrival,
                skew_samples,
                aligned_arrival_samples: max_arrival,
                has_polarity_mix: has_normal_polarity && has_inverted_polarity,
                max_sidechain_trim_db_milli: max_sidechain_trim,
            },
        );

        node_arrival_latency.insert(node_id, max_arrival);
        node_output_latency.insert(node_id, output_latency);
        node_depth.insert(node_id, computed_depth);
        max_depth = max_depth.max(computed_depth);
        total_system_latency_samples = total_system_latency_samples.max(output_latency);
    }

    Ok(SidechainDagPlan {
        topo_order,
        node_arrival_latency,
        node_output_latency,
        node_depth,
        route_compensations,
        convergence_reports,
        max_depth,
        total_system_latency_samples,
    })
}

#[cfg(test)]
mod tests;

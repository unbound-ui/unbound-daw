use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EndpointId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RouteId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EndpointKind {
    AudioTrack,
    InstrumentTrack,
    GroupBus,
    FxReturnBus,
    SidechainProcessor,
    MasterBus,
}

impl EndpointKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AudioTrack => "音频轨",
            Self::InstrumentTrack => "乐器轨",
            Self::GroupBus => "编组总线",
            Self::FxReturnBus => "效果返回总线",
            Self::SidechainProcessor => "侧链处理器",
            Self::MasterBus => "主总线",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelLayout {
    Mono,
    Stereo,
    Surround51,
    Custom(u8),
}

impl ChannelLayout {
    pub fn channel_count(self) -> u8 {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
            Self::Surround51 => 6,
            Self::Custom(n) => n,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TapPoint {
    PreFader,
    PostFader,
    PostInsert { slot_index: u8 },
}

impl TapPoint {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::PreFader => "推子前",
            Self::PostFader => "推子后",
            Self::PostInsert { .. } => "插入效果后",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelFoldMode {
    ExactMatch,
    MonoSum,
    LeftOnly,
    RightOnly,
    MidSideMid,
    MidSideSide,
}

impl ChannelFoldMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ExactMatch => "原样匹配",
            Self::MonoSum => "单声道求和",
            Self::LeftOnly => "仅左声道",
            Self::RightOnly => "仅右声道",
            Self::MidSideMid => "中侧中置提取",
            Self::MidSideSide => "中侧侧翼提取",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RoutePolarity {
    Normal,
    Inverted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EdgeKind {
    MainSignal,
    AuxSend,
    SidechainKey,
}

impl EdgeKind {
    pub fn is_audio_path(self) -> bool {
        !matches!(self, Self::SidechainKey)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MainSignal => "主信号",
            Self::AuxSend => "辅助发送",
            Self::SidechainKey => "侧链钥匙",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SidechainEndpoint {
    pub id: EndpointId,
    pub name: String,
    pub kind: EndpointKind,
    pub channels: ChannelLayout,
    pub processing_latency_samples: u64,
    pub muted: bool,
    pub bypassed: bool,
    pub accepts_sidechain: bool,
    pub max_key_inputs: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SidechainKeyConfig {
    pub tap_point: TapPoint,
    pub fold_mode: ChannelFoldMode,
    pub gain_db_milli: i32,
    pub polarity: RoutePolarity,
    pub hpf_hz: Option<u32>,
    pub lpf_hz: Option<u32>,
    pub listen_enabled: bool,
    pub priority: u16,
}

impl Default for SidechainKeyConfig {
    fn default() -> Self {
        Self {
            tap_point: TapPoint::PreFader,
            fold_mode: ChannelFoldMode::MonoSum,
            gain_db_milli: 0,
            polarity: RoutePolarity::Normal,
            hpf_hz: None,
            lpf_hz: None,
            listen_enabled: false,
            priority: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoutingEdge {
    pub id: RouteId,
    pub source: EndpointId,
    pub target: EndpointId,
    pub kind: EdgeKind,
    pub enabled: bool,
    pub key_config: Option<SidechainKeyConfig>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SidechainGraph {
    pub endpoints: BTreeMap<EndpointId, SidechainEndpoint>,
    pub edges: Vec<RoutingEdge>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LatencyCompensationEntry {
    pub endpoint_id: EndpointId,
    pub cumulative_latency_samples: u64,
    pub main_arrival_samples: u64,
    pub key_arrival_samples: BTreeMap<RouteId, u64>,
    pub key_compensation_delays: BTreeMap<RouteId, u64>,
    pub main_compensation_delay_samples: u64,
    pub max_aligned_latency_samples: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct KeyRouteAlignment {
    pub route_id: RouteId,
    pub source: EndpointId,
    pub target: EndpointId,
    pub source_latency_samples: u64,
    pub target_main_latency_samples: u64,
    pub key_delay_samples: u64,
    pub main_delay_samples: u64,
    pub effective_channel_count: u8,
    pub gain_linear_approx: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LatencyAlignmentPlan {
    pub layers: Vec<Vec<EndpointId>>,
    pub endpoints: BTreeMap<EndpointId, LatencyCompensationEntry>,
    pub key_alignments: Vec<KeyRouteAlignment>,
    pub total_graph_latency_samples: u64,
    pub warnings_zh: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SidechainRouteError {
    EmptyGraph,
    DuplicateEndpointId(EndpointId),
    DuplicateRouteId(RouteId),
    InvalidChannelCount {
        endpoint: EndpointId,
        channels: u8,
    },
    DanglingEdge {
        route_id: RouteId,
        source: EndpointId,
        target: EndpointId,
    },
    SelfLoop {
        route_id: RouteId,
        endpoint: EndpointId,
    },
    CycleDetected {
        path: Vec<EndpointId>,
    },
    TargetDoesNotAcceptSidechain(EndpointId),
    KeyInputLimitExceeded {
        target: EndpointId,
        limit: u8,
        actual: usize,
    },
    MissingKeyConfig(RouteId),
    DisallowedKeyConfig(RouteId),
    InvalidGainRange {
        route_id: RouteId,
        gain_db_milli: i32,
    },
    InvalidFilterRange {
        route_id: RouteId,
        hpf_hz: Option<u32>,
        lpf_hz: Option<u32>,
    },
    IncompatibleChannelFold {
        source_channels: u8,
        target_channels: u8,
        mode: ChannelFoldMode,
    },
    CompensationDelayExceeded {
        route_id: RouteId,
        required_samples: u64,
        max_allowed_samples: u64,
    },
    LatencyOverflow(EndpointId),
}

impl SidechainRouteError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::EmptyGraph => "侧链路由图为空，无法执行校验或延迟对齐".to_string(),
            Self::DuplicateEndpointId(id) => format!("检测到重复的端点编号：{}", id.0),
            Self::DuplicateRouteId(id) => format!("检测到重复的路由编号：{}", id.0),
            Self::InvalidChannelCount { endpoint, channels } => {
                format!("端点 {} 的声道数 {} 无效，必须大于 0", endpoint.0, channels)
            }
            Self::DanglingEdge {
                route_id,
                source,
                target,
            } => format!(
                "路由 {} 引用了不存在的端点：源 {} -> 目标 {}",
                route_id.0, source.0, target.0
            ),
            Self::SelfLoop { route_id, endpoint } => {
                format!("路由 {} 在端点 {} 上形成自环", route_id.0, endpoint.0)
            }
            Self::CycleDetected { path } => {
                let ids: Vec<String> = path.iter().map(|id| id.0.to_string()).collect();
                format!("检测到侧链或信号路由环路：{}", ids.join(" -> "))
            }
            Self::TargetDoesNotAcceptSidechain(id) => {
                format!("目标端点 {} 不支持接收侧链钥匙输入", id.0)
            }
            Self::KeyInputLimitExceeded {
                target,
                limit,
                actual,
            } => format!(
                "目标端点 {} 的侧链钥匙输入数量超出上限：上限 {}，当前 {}",
                target.0, limit, actual
            ),
            Self::MissingKeyConfig(route_id) => {
                format!("侧链钥匙路由 {} 缺少钥匙输入参数配置", route_id.0)
            }
            Self::DisallowedKeyConfig(route_id) => {
                format!("非侧链钥匙路由 {} 不应包含钥匙输入参数配置", route_id.0)
            }
            Self::InvalidGainRange {
                route_id,
                gain_db_milli,
            } => format!(
                "路由 {} 的钥匙增益 {} 毫分贝超出允许范围 [-60000, 24000]",
                route_id.0, gain_db_milli
            ),
            Self::InvalidFilterRange {
                route_id,
                hpf_hz,
                lpf_hz,
            } => format!(
                "路由 {} 的侧链滤波频率范围无效：高通 {:?} Hz，低通 {:?} Hz",
                route_id.0, hpf_hz, lpf_hz
            ),
            Self::IncompatibleChannelFold {
                source_channels,
                target_channels,
                mode,
            } => format!(
                "声道折叠模式「{}」无法将 {} 声道源信号适配至 {} 声道目标",
                mode.label_zh(),
                source_channels,
                target_channels
            ),
            Self::CompensationDelayExceeded {
                route_id,
                required_samples,
                max_allowed_samples,
            } => format!(
                "路由 {} 所需延迟补偿 {} 采样点超出上限 {} 采样点",
                route_id.0, required_samples, max_allowed_samples
            ),
            Self::LatencyOverflow(id) => {
                format!("端点 {} 的累计延迟计算发生整数溢出", id.0)
            }
        }
    }
}

impl fmt::Display for SidechainRouteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message_zh())
    }
}

impl Error for SidechainRouteError {}

impl SidechainGraph {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_endpoint(
        &mut self,
        endpoint: SidechainEndpoint,
    ) -> Result<(), SidechainRouteError> {
        let ch = endpoint.channels.channel_count();
        if ch == 0 {
            return Err(SidechainRouteError::InvalidChannelCount {
                endpoint: endpoint.id,
                channels: ch,
            });
        }
        if self.endpoints.contains_key(&endpoint.id) {
            return Err(SidechainRouteError::DuplicateEndpointId(endpoint.id));
        }
        self.endpoints.insert(endpoint.id, endpoint);
        Ok(())
    }

    pub fn connect_main(
        &mut self,
        id: RouteId,
        source: EndpointId,
        target: EndpointId,
    ) -> Result<(), SidechainRouteError> {
        self.push_edge(RoutingEdge {
            id,
            source,
            target,
            kind: EdgeKind::MainSignal,
            enabled: true,
            key_config: None,
        })
    }

    pub fn connect_aux(
        &mut self,
        id: RouteId,
        source: EndpointId,
        target: EndpointId,
    ) -> Result<(), SidechainRouteError> {
        self.push_edge(RoutingEdge {
            id,
            source,
            target,
            kind: EdgeKind::AuxSend,
            enabled: true,
            key_config: None,
        })
    }

    pub fn connect_sidechain_key(
        &mut self,
        id: RouteId,
        source: EndpointId,
        target: EndpointId,
        config: SidechainKeyConfig,
    ) -> Result<(), SidechainRouteError> {
        self.push_edge(RoutingEdge {
            id,
            source,
            target,
            kind: EdgeKind::SidechainKey,
            enabled: true,
            key_config: Some(config),
        })
    }

    fn push_edge(&mut self, edge: RoutingEdge) -> Result<(), SidechainRouteError> {
        if self.edges.iter().any(|existing| existing.id == edge.id) {
            return Err(SidechainRouteError::DuplicateRouteId(edge.id));
        }
        if edge.source == edge.target {
            return Err(SidechainRouteError::SelfLoop {
                route_id: edge.id,
                endpoint: edge.source,
            });
        }
        if !self.endpoints.contains_key(&edge.source) || !self.endpoints.contains_key(&edge.target)
        {
            return Err(SidechainRouteError::DanglingEdge {
                route_id: edge.id,
                source: edge.source,
                target: edge.target,
            });
        }
        validate_edge_semantics(self, &edge)?;
        self.edges.push(edge);
        Ok(())
    }

    pub fn remove_route(&mut self, id: RouteId) -> bool {
        let before = self.edges.len();
        self.edges.retain(|edge| edge.id != id);
        self.edges.len() != before
    }

    pub fn validate_topology(&self) -> Result<(), SidechainRouteError> {
        if self.endpoints.is_empty() {
            return Err(SidechainRouteError::EmptyGraph);
        }
        for ep in self.endpoints.values() {
            let ch = ep.channels.channel_count();
            if ch == 0 {
                return Err(SidechainRouteError::InvalidChannelCount {
                    endpoint: ep.id,
                    channels: ch,
                });
            }
        }
        let mut seen_routes: BTreeSet<RouteId> = BTreeSet::new();
        let mut key_counts: BTreeMap<EndpointId, usize> = BTreeMap::new();
        for edge in &self.edges {
            if !seen_routes.insert(edge.id) {
                return Err(SidechainRouteError::DuplicateRouteId(edge.id));
            }
            if edge.source == edge.target {
                return Err(SidechainRouteError::SelfLoop {
                    route_id: edge.id,
                    endpoint: edge.source,
                });
            }
            if !self.endpoints.contains_key(&edge.source)
                || !self.endpoints.contains_key(&edge.target)
            {
                return Err(SidechainRouteError::DanglingEdge {
                    route_id: edge.id,
                    source: edge.source,
                    target: edge.target,
                });
            }
            validate_edge_semantics(self, edge)?;
            if edge.enabled && edge.kind == EdgeKind::SidechainKey {
                let count = key_counts.entry(edge.target).or_insert(0);
                *count += 1;
                if let Some(target_ep) = self.endpoints.get(&edge.target)
                    && *count > usize::from(target_ep.max_key_inputs)
                {
                    return Err(SidechainRouteError::KeyInputLimitExceeded {
                        target: edge.target,
                        limit: target_ep.max_key_inputs,
                        actual: *count,
                    });
                }
            }
        }
        if let Some(path) = detect_cycle(self) {
            return Err(SidechainRouteError::CycleDetected { path });
        }
        Ok(())
    }
}

fn validate_edge_semantics(
    graph: &SidechainGraph,
    edge: &RoutingEdge,
) -> Result<(), SidechainRouteError> {
    match edge.kind {
        EdgeKind::SidechainKey => {
            let Some(cfg) = &edge.key_config else {
                return Err(SidechainRouteError::MissingKeyConfig(edge.id));
            };
            let Some(target_ep) = graph.endpoints.get(&edge.target) else {
                return Err(SidechainRouteError::DanglingEdge {
                    route_id: edge.id,
                    source: edge.source,
                    target: edge.target,
                });
            };
            if !target_ep.accepts_sidechain {
                return Err(SidechainRouteError::TargetDoesNotAcceptSidechain(
                    edge.target,
                ));
            }
            if !(-60_000..=24_000).contains(&cfg.gain_db_milli) {
                return Err(SidechainRouteError::InvalidGainRange {
                    route_id: edge.id,
                    gain_db_milli: cfg.gain_db_milli,
                });
            }
            if let Some(hpf) = cfg.hpf_hz
                && !(20..=2_000).contains(&hpf)
            {
                return Err(SidechainRouteError::InvalidFilterRange {
                    route_id: edge.id,
                    hpf_hz: cfg.hpf_hz,
                    lpf_hz: cfg.lpf_hz,
                });
            }
            if let Some(lpf) = cfg.lpf_hz
                && !(200..=20_000).contains(&lpf)
            {
                return Err(SidechainRouteError::InvalidFilterRange {
                    route_id: edge.id,
                    hpf_hz: cfg.hpf_hz,
                    lpf_hz: cfg.lpf_hz,
                });
            }
            if let (Some(hpf), Some(lpf)) = (cfg.hpf_hz, cfg.lpf_hz)
                && hpf >= lpf
            {
                return Err(SidechainRouteError::InvalidFilterRange {
                    route_id: edge.id,
                    hpf_hz: cfg.hpf_hz,
                    lpf_hz: cfg.lpf_hz,
                });
            }
            if let Some(source_ep) = graph.endpoints.get(&edge.source) {
                let _ = validate_channel_fold(
                    source_ep.channels.channel_count(),
                    cfg.fold_mode,
                    target_ep.channels.channel_count(),
                )?;
            }
            Ok(())
        }
        EdgeKind::MainSignal | EdgeKind::AuxSend => {
            if edge.key_config.is_some() {
                return Err(SidechainRouteError::DisallowedKeyConfig(edge.id));
            }
            Ok(())
        }
    }
}

pub fn validate_channel_fold(
    source_channels: u8,
    mode: ChannelFoldMode,
    target_channels: u8,
) -> Result<u8, SidechainRouteError> {
    if source_channels == 0 || target_channels == 0 {
        return Err(SidechainRouteError::IncompatibleChannelFold {
            source_channels,
            target_channels,
            mode,
        });
    }
    match mode {
        ChannelFoldMode::ExactMatch => {
            if source_channels == target_channels {
                Ok(source_channels)
            } else {
                Err(SidechainRouteError::IncompatibleChannelFold {
                    source_channels,
                    target_channels,
                    mode,
                })
            }
        }
        ChannelFoldMode::MonoSum => Ok(1),
        ChannelFoldMode::LeftOnly | ChannelFoldMode::RightOnly => {
            if source_channels >= 2 {
                Ok(1)
            } else {
                Err(SidechainRouteError::IncompatibleChannelFold {
                    source_channels,
                    target_channels,
                    mode,
                })
            }
        }
        ChannelFoldMode::MidSideMid | ChannelFoldMode::MidSideSide => {
            if source_channels >= 2 {
                Ok(1)
            } else {
                Err(SidechainRouteError::IncompatibleChannelFold {
                    source_channels,
                    target_channels,
                    mode,
                })
            }
        }
    }
}

pub fn gain_db_milli_to_linear(db_milli: i32) -> f64 {
    let db = f64::from(db_milli) / 1000.0;
    10.0_f64.powf(db / 20.0)
}

pub fn detect_cycle(graph: &SidechainGraph) -> Option<Vec<EndpointId>> {
    let mut adjacency: BTreeMap<EndpointId, BTreeSet<EndpointId>> = BTreeMap::new();
    for id in graph.endpoints.keys() {
        adjacency.insert(*id, BTreeSet::new());
    }
    for edge in &graph.edges {
        if !edge.enabled {
            continue;
        }
        if let Some(neighbors) = adjacency.get_mut(&edge.source) {
            neighbors.insert(edge.target);
        }
    }

    let mut state: BTreeMap<EndpointId, u8> = BTreeMap::new();
    let mut stack: Vec<EndpointId> = Vec::new();
    let nodes: Vec<EndpointId> = graph.endpoints.keys().copied().collect();

    for start in nodes {
        let cur_state = match state.get(&start) {
            Some(v) => *v,
            None => 0,
        };
        if cur_state != 0 {
            continue;
        }
        if let Some(path) = dfs_cycle(start, &adjacency, &mut state, &mut stack) {
            return Some(path);
        }
    }

    None
}

fn dfs_cycle(
    node: EndpointId,
    adjacency: &BTreeMap<EndpointId, BTreeSet<EndpointId>>,
    state: &mut BTreeMap<EndpointId, u8>,
    stack: &mut Vec<EndpointId>,
) -> Option<Vec<EndpointId>> {
    state.insert(node, 1);
    stack.push(node);

    if let Some(neighbors) = adjacency.get(&node) {
        for next in neighbors {
            let next_state = match state.get(next) {
                Some(v) => *v,
                None => 0,
            };
            if next_state == 1 {
                let mut cycle: Vec<EndpointId> = Vec::new();
                if let Some(pos) = stack.iter().position(|id| id == next) {
                    cycle.extend_from_slice(&stack[pos..]);
                    cycle.push(*next);
                    return Some(cycle);
                }
            } else if next_state == 0
                && let Some(cycle) = dfs_cycle(*next, adjacency, state, stack)
            {
                return Some(cycle);
            }
        }
    }

    let _ = stack.pop();
    state.insert(node, 2);
    None
}

pub fn topological_order(
    graph: &SidechainGraph,
) -> Result<Vec<Vec<EndpointId>>, SidechainRouteError> {
    if graph.endpoints.is_empty() {
        return Err(SidechainRouteError::EmptyGraph);
    }
    if let Some(path) = detect_cycle(graph) {
        return Err(SidechainRouteError::CycleDetected { path });
    }

    let mut in_degree: BTreeMap<EndpointId, usize> = BTreeMap::new();
    let mut forward: BTreeMap<EndpointId, BTreeSet<EndpointId>> = BTreeMap::new();
    for id in graph.endpoints.keys() {
        in_degree.insert(*id, 0);
        forward.insert(*id, BTreeSet::new());
    }

    for edge in &graph.edges {
        if !edge.enabled {
            continue;
        }
        if let Some(targets) = forward.get_mut(&edge.source)
            && targets.insert(edge.target)
            && let Some(deg) = in_degree.get_mut(&edge.target)
        {
            *deg += 1;
        }
    }

    let mut ready: BTreeSet<EndpointId> = in_degree
        .iter()
        .filter_map(|(id, deg)| if *deg == 0 { Some(*id) } else { None })
        .collect();

    let mut layers: Vec<Vec<EndpointId>> = Vec::new();
    while !ready.is_empty() {
        let current: Vec<EndpointId> = ready.iter().copied().collect();
        ready.clear();
        let mut next_ready: BTreeSet<EndpointId> = BTreeSet::new();

        for node in &current {
            if let Some(targets) = forward.get(node) {
                for target in targets {
                    if let Some(deg) = in_degree.get_mut(target) {
                        *deg -= 1;
                        if *deg == 0 {
                            next_ready.insert(*target);
                        }
                    }
                }
            }
        }
        layers.push(current);
        ready = next_ready;
    }

    Ok(layers)
}

fn cumulative_latency_of(
    entries: &BTreeMap<EndpointId, LatencyCompensationEntry>,
    id: EndpointId,
) -> u64 {
    match entries.get(&id) {
        Some(entry) => entry.cumulative_latency_samples,
        None => 0,
    }
}

pub fn compute_latency_alignment(
    graph: &SidechainGraph,
    max_delay_samples: u64,
) -> Result<LatencyAlignmentPlan, SidechainRouteError> {
    graph.validate_topology()?;
    let layers = topological_order(graph)?;

    let mut incoming_audio: BTreeMap<EndpointId, Vec<&RoutingEdge>> = BTreeMap::new();
    let mut incoming_keys: BTreeMap<EndpointId, Vec<&RoutingEdge>> = BTreeMap::new();
    for id in graph.endpoints.keys() {
        incoming_audio.insert(*id, Vec::new());
        incoming_keys.insert(*id, Vec::new());
    }
    for edge in &graph.edges {
        if !edge.enabled {
            continue;
        }
        if edge.kind.is_audio_path() {
            if let Some(list) = incoming_audio.get_mut(&edge.target) {
                list.push(edge);
            }
        } else if let Some(list) = incoming_keys.get_mut(&edge.target) {
            list.push(edge);
        }
    }

    let mut entries: BTreeMap<EndpointId, LatencyCompensationEntry> = BTreeMap::new();
    let mut key_alignments: Vec<KeyRouteAlignment> = Vec::new();
    let mut warnings_zh: Vec<String> = Vec::new();
    let mut total_graph_latency_samples = 0u64;

    for layer in &layers {
        for endpoint_id in layer {
            let Some(ep) = graph.endpoints.get(endpoint_id) else {
                continue;
            };
            let self_latency = if ep.bypassed {
                0
            } else {
                ep.processing_latency_samples
            };

            let mut main_arrival = 0u64;
            if let Some(audio_edges) = incoming_audio.get(endpoint_id) {
                for edge in audio_edges {
                    let src_lat = cumulative_latency_of(&entries, edge.source);
                    if src_lat > main_arrival {
                        main_arrival = src_lat;
                    }
                }
            }

            let mut max_aligned = main_arrival;
            let mut key_arrival_samples: BTreeMap<RouteId, u64> = BTreeMap::new();
            if let Some(key_edges) = incoming_keys.get(endpoint_id) {
                for edge in key_edges {
                    let src_lat = cumulative_latency_of(&entries, edge.source);
                    let src_ep = graph.endpoints.get(&edge.source);
                    if let Some(s) = src_ep
                        && s.muted
                    {
                        warnings_zh.push(format!(
                            "侧链钥匙源端点 {} 当前处于静音状态，路由 {} 可能无触发信号",
                            s.id.0, edge.id.0
                        ));
                    }
                    key_arrival_samples.insert(edge.id, src_lat);
                    if src_lat > max_aligned {
                        max_aligned = src_lat;
                    }
                }
            }

            let main_delay = max_aligned.saturating_sub(main_arrival);
            if main_delay > max_delay_samples {
                let first_route = match incoming_audio
                    .get(endpoint_id)
                    .and_then(|list| list.first())
                {
                    Some(edge) => edge.id,
                    None => RouteId(0),
                };
                return Err(SidechainRouteError::CompensationDelayExceeded {
                    route_id: first_route,
                    required_samples: main_delay,
                    max_allowed_samples: max_delay_samples,
                });
            }

            let mut key_compensation_delays: BTreeMap<RouteId, u64> = BTreeMap::new();
            if let Some(key_edges) = incoming_keys.get(endpoint_id) {
                for edge in key_edges {
                    let key_arr = match key_arrival_samples.get(&edge.id) {
                        Some(v) => *v,
                        None => 0,
                    };
                    let key_delay = max_aligned.saturating_sub(key_arr);
                    if key_delay > max_delay_samples {
                        return Err(SidechainRouteError::CompensationDelayExceeded {
                            route_id: edge.id,
                            required_samples: key_delay,
                            max_allowed_samples: max_delay_samples,
                        });
                    }
                    key_compensation_delays.insert(edge.id, key_delay);
                    if let Some(cfg) = &edge.key_config
                        && let Some(src_ep) = graph.endpoints.get(&edge.source)
                    {
                        let eff_ch = validate_channel_fold(
                            src_ep.channels.channel_count(),
                            cfg.fold_mode,
                            ep.channels.channel_count(),
                        )?;
                        key_alignments.push(KeyRouteAlignment {
                            route_id: edge.id,
                            source: edge.source,
                            target: *endpoint_id,
                            source_latency_samples: key_arr,
                            target_main_latency_samples: main_arrival,
                            key_delay_samples: key_delay,
                            main_delay_samples: main_delay,
                            effective_channel_count: eff_ch,
                            gain_linear_approx: gain_db_milli_to_linear(cfg.gain_db_milli),
                        });
                    }
                }
            }

            let cumulative = max_aligned
                .checked_add(self_latency)
                .ok_or(SidechainRouteError::LatencyOverflow(*endpoint_id))?;

            if cumulative > total_graph_latency_samples {
                total_graph_latency_samples = cumulative;
            }

            entries.insert(
                *endpoint_id,
                LatencyCompensationEntry {
                    endpoint_id: *endpoint_id,
                    cumulative_latency_samples: cumulative,
                    main_arrival_samples: main_arrival,
                    key_arrival_samples,
                    key_compensation_delays,
                    main_compensation_delay_samples: main_delay,
                    max_aligned_latency_samples: max_aligned,
                },
            );
        }
    }

    key_alignments.sort_by_key(|item| item.route_id);

    Ok(LatencyAlignmentPlan {
        layers,
        endpoints: entries,
        key_alignments,
        total_graph_latency_samples,
        warnings_zh,
    })
}

#[cfg(test)]
mod tests;

use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LatencyMode {
    Capture,
    Playback,
}

impl fmt::Display for LatencyMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Capture => write!(f, "采集延迟"),
            Self::Playback => write!(f, "回放延迟"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PortDirection {
    Input,
    Output,
}

impl fmt::Display for PortDirection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Input => write!(f, "输入端口"),
            Self::Output => write!(f, "输出端口"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct JackLatencyRange {
    min_frames: u32,
    max_frames: u32,
}

impl JackLatencyRange {
    pub fn zero() -> Self {
        Self {
            min_frames: 0,
            max_frames: 0,
        }
    }

    pub fn new(min_frames: u32, max_frames: u32) -> Result<Self, LatencyError> {
        if min_frames > max_frames {
            return Err(LatencyError::InvalidRange {
                min_frames,
                max_frames,
            });
        }
        Ok(Self {
            min_frames,
            max_frames,
        })
    }

    pub fn min_frames(&self) -> u32 {
        self.min_frames
    }

    pub fn max_frames(&self) -> u32 {
        self.max_frames
    }

    pub fn is_zero(&self) -> bool {
        self.min_frames == 0 && self.max_frames == 0
    }

    pub fn merge_union(self, other: Self) -> Self {
        Self {
            min_frames: self.min_frames.min(other.min_frames),
            max_frames: self.max_frames.max(other.max_frames),
        }
    }

    pub fn add_checked(self, extra_frames: u32) -> Result<Self, LatencyError> {
        let min_frames =
            self.min_frames
                .checked_add(extra_frames)
                .ok_or(LatencyError::ArithmeticOverflow {
                    base_frames: self.min_frames,
                    extra_frames,
                })?;
        let max_frames =
            self.max_frames
                .checked_add(extra_frames)
                .ok_or(LatencyError::ArithmeticOverflow {
                    base_frames: self.max_frames,
                    extra_frames,
                })?;
        Ok(Self {
            min_frames,
            max_frames,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JackClientSpec {
    pub id: String,
    pub extra_latency_frames: u32,
    pub has_latency_callback: bool,
}

impl JackClientSpec {
    pub fn new(
        id: impl Into<String>,
        extra_latency_frames: u32,
        has_latency_callback: bool,
    ) -> Result<Self, LatencyError> {
        let id = normalize_identifier(id.into(), "客户端标识")?;
        Ok(Self {
            id,
            extra_latency_frames,
            has_latency_callback,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JackPortSpec {
    pub id: String,
    pub client_id: String,
    pub direction: PortDirection,
    pub is_physical: bool,
    pub is_terminal: bool,
    pub intrinsic_capture: JackLatencyRange,
    pub intrinsic_playback: JackLatencyRange,
}

impl JackPortSpec {
    pub fn new(
        id: impl Into<String>,
        client_id: impl Into<String>,
        direction: PortDirection,
        is_physical: bool,
        is_terminal: bool,
        intrinsic_capture: JackLatencyRange,
        intrinsic_playback: JackLatencyRange,
    ) -> Result<Self, LatencyError> {
        let id = normalize_identifier(id.into(), "端口标识")?;
        let client_id = normalize_identifier(client_id.into(), "客户端标识")?;
        Ok(Self {
            id,
            client_id,
            direction,
            is_physical,
            is_terminal,
            intrinsic_capture,
            intrinsic_playback,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RecomputeTrigger {
    PortConnected,
    PortDisconnected,
    IntrinsicLatencyChanged,
    ClientExtraLatencyChanged,
    ManualRecompute,
}

impl fmt::Display for RecomputeTrigger {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PortConnected => write!(f, "端口连接"),
            Self::PortDisconnected => write!(f, "端口断开"),
            Self::IntrinsicLatencyChanged => write!(f, "端口固有延迟变更"),
            Self::ClientExtraLatencyChanged => write!(f, "客户端附加延迟变更"),
            Self::ManualRecompute => write!(f, "手动重算"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LatencyCallbackEvent {
    pub sequence: u64,
    pub revision: u64,
    pub mode: LatencyMode,
    pub client_id: String,
    pub port_ranges: BTreeMap<String, JackLatencyRange>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortLatencyDelta {
    pub port_id: String,
    pub mode: LatencyMode,
    pub previous: JackLatencyRange,
    pub current: JackLatencyRange,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecomputeReport {
    pub revision: u64,
    pub trigger: RecomputeTrigger,
    pub topo_order_clients: Vec<String>,
    pub reverse_topo_order_clients: Vec<String>,
    pub capture_ranges: BTreeMap<String, JackLatencyRange>,
    pub playback_ranges: BTreeMap<String, JackLatencyRange>,
    pub callback_events: Vec<LatencyCallbackEvent>,
    pub deltas: Vec<PortLatencyDelta>,
    pub total_capture_max_frames: u32,
    pub total_playback_max_frames: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecomputeSummary {
    pub revision: u64,
    pub client_count: usize,
    pub port_count: usize,
    pub connection_count: usize,
    pub dirty: bool,
    pub recompute_in_progress: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LatencyError {
    EmptyIdentifier {
        field: &'static str,
    },
    InvalidRange {
        min_frames: u32,
        max_frames: u32,
    },
    ArithmeticOverflow {
        base_frames: u32,
        extra_frames: u32,
    },
    DuplicateClient {
        client_id: String,
    },
    DuplicatePort {
        port_id: String,
    },
    UnknownClient {
        client_id: String,
    },
    UnknownPort {
        port_id: String,
    },
    PortClientMismatch {
        port_id: String,
        expected_client: String,
        actual_client: String,
    },
    InvalidConnectionDirection {
        from_port: String,
        from_direction: PortDirection,
        to_port: String,
        to_direction: PortDirection,
    },
    SelfLoopConnection {
        port_id: String,
    },
    DuplicateConnection {
        from_port: String,
        to_port: String,
    },
    ConnectionNotFound {
        from_port: String,
        to_port: String,
    },
    CycleDetected {
        remaining_clients: Vec<String>,
    },
    CallbackReentrancyDetected {
        revision: u64,
    },
}

impl fmt::Display for LatencyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { field } => write!(f, "{field}不能为空"),
            Self::InvalidRange {
                min_frames,
                max_frames,
            } => write!(
                f,
                "延迟区间无效：最小值 {min_frames} 帧大于最大值 {max_frames} 帧"
            ),
            Self::ArithmeticOverflow {
                base_frames,
                extra_frames,
            } => write!(
                f,
                "延迟累加溢出：基础值 {base_frames} 帧与附加值 {extra_frames} 帧超出范围"
            ),
            Self::DuplicateClient { client_id } => write!(f, "客户端已存在：{client_id}"),
            Self::DuplicatePort { port_id } => write!(f, "端口已存在：{port_id}"),
            Self::UnknownClient { client_id } => write!(f, "未找到客户端：{client_id}"),
            Self::UnknownPort { port_id } => write!(f, "未找到端口：{port_id}"),
            Self::PortClientMismatch {
                port_id,
                expected_client,
                actual_client,
            } => write!(
                f,
                "端口 {port_id} 所属客户端不匹配：期望 {expected_client}，实际 {actual_client}"
            ),
            Self::InvalidConnectionDirection {
                from_port,
                from_direction,
                to_port,
                to_direction,
            } => write!(
                f,
                "连接方向非法：{from_port}（{from_direction}）-> {to_port}（{to_direction}），仅允许输出端口连接到输入端口"
            ),
            Self::SelfLoopConnection { port_id } => {
                write!(f, "禁止端口自环连接：{port_id}")
            }
            Self::DuplicateConnection { from_port, to_port } => {
                write!(f, "连接已存在：{from_port} -> {to_port}")
            }
            Self::ConnectionNotFound { from_port, to_port } => {
                write!(f, "未找到连接：{from_port} -> {to_port}")
            }
            Self::CycleDetected { remaining_clients } => write!(
                f,
                "检测到音频图拓扑环路，无法执行严格拓扑延迟重算：{}",
                remaining_clients.join("、")
            ),
            Self::CallbackReentrancyDetected { revision } => {
                write!(f, "检测到延迟回调重入：修订号 {revision} 正在重算中")
            }
        }
    }
}

impl Error for LatencyError {}

#[derive(Debug, Clone, Default)]
pub struct JackLatencyGraph {
    clients: BTreeMap<String, JackClientSpec>,
    ports: BTreeMap<String, JackPortSpec>,
    connections: BTreeSet<(String, String)>,
}

impl JackLatencyGraph {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_client(&mut self, client: JackClientSpec) -> Result<(), LatencyError> {
        if self.clients.contains_key(&client.id) {
            return Err(LatencyError::DuplicateClient {
                client_id: client.id,
            });
        }
        self.clients.insert(client.id.clone(), client);
        Ok(())
    }

    pub fn add_port(&mut self, port: JackPortSpec) -> Result<(), LatencyError> {
        if !self.clients.contains_key(&port.client_id) {
            return Err(LatencyError::UnknownClient {
                client_id: port.client_id,
            });
        }
        if self.ports.contains_key(&port.id) {
            return Err(LatencyError::DuplicatePort { port_id: port.id });
        }
        self.ports.insert(port.id.clone(), port);
        Ok(())
    }

    pub fn connect(&mut self, from_port: &str, to_port: &str) -> Result<(), LatencyError> {
        let from_id = normalize_identifier(from_port.to_string(), "源端口标识")?;
        let to_id = normalize_identifier(to_port.to_string(), "目标端口标识")?;
        if from_id == to_id {
            return Err(LatencyError::SelfLoopConnection { port_id: from_id });
        }
        let from_spec = self
            .ports
            .get(&from_id)
            .ok_or_else(|| LatencyError::UnknownPort {
                port_id: from_id.clone(),
            })?;
        let to_spec = self
            .ports
            .get(&to_id)
            .ok_or_else(|| LatencyError::UnknownPort {
                port_id: to_id.clone(),
            })?;
        if from_spec.direction != PortDirection::Output || to_spec.direction != PortDirection::Input
        {
            return Err(LatencyError::InvalidConnectionDirection {
                from_port: from_id,
                from_direction: from_spec.direction,
                to_port: to_id,
                to_direction: to_spec.direction,
            });
        }
        let edge = (from_id, to_id);
        if !self.connections.insert(edge.clone()) {
            return Err(LatencyError::DuplicateConnection {
                from_port: edge.0,
                to_port: edge.1,
            });
        }
        Ok(())
    }

    pub fn disconnect(&mut self, from_port: &str, to_port: &str) -> Result<(), LatencyError> {
        let from_id = normalize_identifier(from_port.to_string(), "源端口标识")?;
        let to_id = normalize_identifier(to_port.to_string(), "目标端口标识")?;
        let edge = (from_id, to_id);
        if !self.connections.remove(&edge) {
            return Err(LatencyError::ConnectionNotFound {
                from_port: edge.0,
                to_port: edge.1,
            });
        }
        Ok(())
    }

    pub fn set_client_extra_latency(
        &mut self,
        client_id: &str,
        extra_latency_frames: u32,
    ) -> Result<(), LatencyError> {
        let client =
            self.clients
                .get_mut(client_id)
                .ok_or_else(|| LatencyError::UnknownClient {
                    client_id: client_id.to_string(),
                })?;
        client.extra_latency_frames = extra_latency_frames;
        Ok(())
    }

    pub fn set_port_intrinsic_latency(
        &mut self,
        port_id: &str,
        mode: LatencyMode,
        range: JackLatencyRange,
    ) -> Result<(), LatencyError> {
        let port = self
            .ports
            .get_mut(port_id)
            .ok_or_else(|| LatencyError::UnknownPort {
                port_id: port_id.to_string(),
            })?;
        match mode {
            LatencyMode::Capture => port.intrinsic_capture = range,
            LatencyMode::Playback => port.intrinsic_playback = range,
        }
        Ok(())
    }

    pub fn client_count(&self) -> usize {
        self.clients.len()
    }

    pub fn port_count(&self) -> usize {
        self.ports.len()
    }

    pub fn connection_count(&self) -> usize {
        self.connections.len()
    }

    pub fn topological_client_order(&self) -> Result<Vec<String>, LatencyError> {
        let mut adjacency: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        let mut indegree: BTreeMap<String, usize> = BTreeMap::new();
        for client_id in self.clients.keys() {
            adjacency.insert(client_id.clone(), BTreeSet::new());
            indegree.insert(client_id.clone(), 0);
        }
        for (from_port, to_port) in &self.connections {
            let from_spec = self
                .ports
                .get(from_port)
                .ok_or_else(|| LatencyError::UnknownPort {
                    port_id: from_port.clone(),
                })?;
            let to_spec = self
                .ports
                .get(to_port)
                .ok_or_else(|| LatencyError::UnknownPort {
                    port_id: to_port.clone(),
                })?;
            if from_spec.client_id == to_spec.client_id {
                continue;
            }
            if let Some(neighbors) = adjacency.get_mut(&from_spec.client_id)
                && neighbors.insert(to_spec.client_id.clone())
                && let Some(count) = indegree.get_mut(&to_spec.client_id)
            {
                *count += 1;
            }
        }
        let mut ready: BTreeSet<String> = indegree
            .iter()
            .filter_map(|(id, deg)| if *deg == 0 { Some(id.clone()) } else { None })
            .collect();
        let mut ordered = Vec::with_capacity(self.clients.len());
        while let Some(current) = ready.pop_first() {
            ordered.push(current.clone());
            if let Some(neighbors) = adjacency.get(&current) {
                for next in neighbors {
                    if let Some(deg) = indegree.get_mut(next) {
                        *deg -= 1;
                        if *deg == 0 {
                            ready.insert(next.clone());
                        }
                    }
                }
            }
        }
        if ordered.len() != self.clients.len() {
            let visited: BTreeSet<&str> = ordered.iter().map(String::as_str).collect();
            let remaining_clients = self
                .clients
                .keys()
                .filter(|id| !visited.contains(id.as_str()))
                .cloned()
                .collect();
            return Err(LatencyError::CycleDetected { remaining_clients });
        }
        Ok(ordered)
    }

    fn client_ports_by_direction(&self, client_id: &str, direction: PortDirection) -> Vec<String> {
        self.ports
            .values()
            .filter(|port| port.client_id == client_id && port.direction == direction)
            .map(|port| port.id.clone())
            .collect()
    }

    fn incoming_sources(&self) -> BTreeMap<String, Vec<String>> {
        let mut map: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (from_port, to_port) in &self.connections {
            map.entry(to_port.clone())
                .or_default()
                .push(from_port.clone());
        }
        map
    }

    fn outgoing_targets(&self) -> BTreeMap<String, Vec<String>> {
        let mut map: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (from_port, to_port) in &self.connections {
            map.entry(from_port.clone())
                .or_default()
                .push(to_port.clone());
        }
        map
    }
}

#[derive(Debug, Clone)]
pub struct LatencyRecomputeEngine {
    graph: JackLatencyGraph,
    revision: u64,
    recompute_in_progress: bool,
    dirty: bool,
    last_capture: BTreeMap<String, JackLatencyRange>,
    last_playback: BTreeMap<String, JackLatencyRange>,
}

impl LatencyRecomputeEngine {
    pub fn new(graph: JackLatencyGraph) -> Self {
        Self {
            graph,
            revision: 0,
            recompute_in_progress: false,
            dirty: true,
            last_capture: BTreeMap::new(),
            last_playback: BTreeMap::new(),
        }
    }

    pub fn graph(&self) -> &JackLatencyGraph {
        &self.graph
    }

    pub fn graph_mut(&mut self) -> &mut JackLatencyGraph {
        self.dirty = true;
        &mut self.graph
    }

    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    pub fn summary_snapshot(&self) -> RecomputeSummary {
        RecomputeSummary {
            revision: self.revision,
            client_count: self.graph.client_count(),
            port_count: self.graph.port_count(),
            connection_count: self.graph.connection_count(),
            dirty: self.dirty,
            recompute_in_progress: self.recompute_in_progress,
        }
    }

    pub fn simulate_reentrant_callback(&mut self) -> Result<(), LatencyError> {
        if self.recompute_in_progress {
            return Err(LatencyError::CallbackReentrancyDetected {
                revision: self.revision,
            });
        }
        self.recompute_in_progress = true;
        let result = self.recompute(RecomputeTrigger::ManualRecompute);
        self.recompute_in_progress = false;
        result.map(|_| ())
    }

    pub fn apply_client_callback_override(
        &mut self,
        client_id: &str,
        port_id: &str,
        mode: LatencyMode,
        range: JackLatencyRange,
    ) -> Result<(), LatencyError> {
        let port = self
            .graph
            .ports
            .get(port_id)
            .ok_or_else(|| LatencyError::UnknownPort {
                port_id: port_id.to_string(),
            })?;
        if port.client_id != client_id {
            return Err(LatencyError::PortClientMismatch {
                port_id: port_id.to_string(),
                expected_client: port.client_id.clone(),
                actual_client: client_id.to_string(),
            });
        }
        self.graph
            .set_port_intrinsic_latency(port_id, mode, range)?;
        self.dirty = true;
        Ok(())
    }

    pub fn recompute(
        &mut self,
        trigger: RecomputeTrigger,
    ) -> Result<RecomputeReport, LatencyError> {
        if self.recompute_in_progress {
            return Err(LatencyError::CallbackReentrancyDetected {
                revision: self.revision,
            });
        }
        self.recompute_in_progress = true;
        let outcome = self.recompute_inner(trigger);
        self.recompute_in_progress = false;
        outcome
    }

    fn recompute_inner(
        &mut self,
        trigger: RecomputeTrigger,
    ) -> Result<RecomputeReport, LatencyError> {
        let topo_order_clients = self.graph.topological_client_order()?;
        let mut reverse_topo_order_clients = topo_order_clients.clone();
        reverse_topo_order_clients.reverse();
        let incoming = self.graph.incoming_sources();
        let outgoing = self.graph.outgoing_targets();

        let mut capture_ranges: BTreeMap<String, JackLatencyRange> = BTreeMap::new();
        for client_id in &topo_order_clients {
            let client =
                self.graph
                    .clients
                    .get(client_id)
                    .ok_or_else(|| LatencyError::UnknownClient {
                        client_id: client_id.clone(),
                    })?;
            let input_ids = self
                .graph
                .client_ports_by_direction(client_id, PortDirection::Input);
            let mut input_union: Option<JackLatencyRange> = None;
            for input_id in &input_ids {
                let port =
                    self.graph
                        .ports
                        .get(input_id)
                        .ok_or_else(|| LatencyError::UnknownPort {
                            port_id: input_id.clone(),
                        })?;
                let mut range = if let Some(sources) = incoming.get(input_id) {
                    merge_ranges(sources, &capture_ranges)?
                } else {
                    JackLatencyRange::zero()
                };
                if !port.intrinsic_capture.is_zero() {
                    range = range.merge_union(port.intrinsic_capture);
                }
                capture_ranges.insert(input_id.clone(), range);
                input_union = Some(match input_union {
                    Some(existing) => existing.merge_union(range),
                    None => range,
                });
            }

            let output_ids = self
                .graph
                .client_ports_by_direction(client_id, PortDirection::Output);
            for output_id in &output_ids {
                let port =
                    self.graph
                        .ports
                        .get(output_id)
                        .ok_or_else(|| LatencyError::UnknownPort {
                            port_id: output_id.clone(),
                        })?;
                let base_from_inputs = match input_union {
                    Some(u) => u.add_checked(client.extra_latency_frames)?,
                    None => JackLatencyRange::zero().add_checked(client.extra_latency_frames)?,
                };
                let mut final_range = if !port.intrinsic_capture.is_zero() {
                    port.intrinsic_capture
                } else {
                    base_from_inputs
                };
                if port.is_physical || port.is_terminal {
                    if !port.intrinsic_capture.is_zero() {
                        final_range = port.intrinsic_capture;
                    } else if input_union.is_some() {
                        final_range = base_from_inputs;
                    }
                } else if !port.intrinsic_capture.is_zero() && input_union.is_some() {
                    final_range = port.intrinsic_capture.merge_union(base_from_inputs);
                }
                capture_ranges.insert(output_id.clone(), final_range);
            }
        }

        let mut playback_ranges: BTreeMap<String, JackLatencyRange> = BTreeMap::new();
        for client_id in &reverse_topo_order_clients {
            let client =
                self.graph
                    .clients
                    .get(client_id)
                    .ok_or_else(|| LatencyError::UnknownClient {
                        client_id: client_id.clone(),
                    })?;
            let output_ids = self
                .graph
                .client_ports_by_direction(client_id, PortDirection::Output);
            let mut output_union: Option<JackLatencyRange> = None;
            for output_id in &output_ids {
                let port =
                    self.graph
                        .ports
                        .get(output_id)
                        .ok_or_else(|| LatencyError::UnknownPort {
                            port_id: output_id.clone(),
                        })?;
                let mut range = if let Some(targets) = outgoing.get(output_id) {
                    merge_ranges(targets, &playback_ranges)?
                } else {
                    JackLatencyRange::zero()
                };
                if !port.intrinsic_playback.is_zero() {
                    range = range.merge_union(port.intrinsic_playback);
                }
                playback_ranges.insert(output_id.clone(), range);
                output_union = Some(match output_union {
                    Some(existing) => existing.merge_union(range),
                    None => range,
                });
            }

            let input_ids = self
                .graph
                .client_ports_by_direction(client_id, PortDirection::Input);
            for input_id in &input_ids {
                let port =
                    self.graph
                        .ports
                        .get(input_id)
                        .ok_or_else(|| LatencyError::UnknownPort {
                            port_id: input_id.clone(),
                        })?;
                let base_from_outputs = match output_union {
                    Some(u) => u.add_checked(client.extra_latency_frames)?,
                    None => JackLatencyRange::zero().add_checked(client.extra_latency_frames)?,
                };
                let mut final_range = if !port.intrinsic_playback.is_zero() {
                    port.intrinsic_playback
                } else {
                    base_from_outputs
                };
                if port.is_physical || port.is_terminal {
                    if !port.intrinsic_playback.is_zero() {
                        final_range = port.intrinsic_playback;
                    } else if output_union.is_some() {
                        final_range = base_from_outputs;
                    }
                } else if !port.intrinsic_playback.is_zero() && output_union.is_some() {
                    final_range = port.intrinsic_playback.merge_union(base_from_outputs);
                }
                playback_ranges.insert(input_id.clone(), final_range);
            }
        }

        let next_revision = self.revision + 1;
        let mut callback_events = Vec::new();
        let mut sequence: u64 = 1;

        for client_id in &topo_order_clients {
            if let Some(client) = self.graph.clients.get(client_id)
                && client.has_latency_callback
            {
                let port_ranges = collect_client_ranges(&self.graph, client_id, &capture_ranges);
                callback_events.push(LatencyCallbackEvent {
                    sequence,
                    revision: next_revision,
                    mode: LatencyMode::Capture,
                    client_id: client_id.clone(),
                    port_ranges,
                });
                sequence += 1;
            }
        }

        for client_id in &reverse_topo_order_clients {
            if let Some(client) = self.graph.clients.get(client_id)
                && client.has_latency_callback
            {
                let port_ranges = collect_client_ranges(&self.graph, client_id, &playback_ranges);
                callback_events.push(LatencyCallbackEvent {
                    sequence,
                    revision: next_revision,
                    mode: LatencyMode::Playback,
                    client_id: client_id.clone(),
                    port_ranges,
                });
                sequence += 1;
            }
        }

        let mut deltas = Vec::new();
        collect_deltas(
            &self.last_capture,
            &capture_ranges,
            LatencyMode::Capture,
            &mut deltas,
        );
        collect_deltas(
            &self.last_playback,
            &playback_ranges,
            LatencyMode::Playback,
            &mut deltas,
        );

        let total_capture_max_frames = capture_ranges
            .values()
            .map(JackLatencyRange::max_frames)
            .max()
            .unwrap_or(0);
        let total_playback_max_frames = playback_ranges
            .values()
            .map(JackLatencyRange::max_frames)
            .max()
            .unwrap_or(0);

        self.revision = next_revision;
        self.last_capture = capture_ranges.clone();
        self.last_playback = playback_ranges.clone();
        self.dirty = false;

        Ok(RecomputeReport {
            revision: next_revision,
            trigger,
            topo_order_clients,
            reverse_topo_order_clients,
            capture_ranges,
            playback_ranges,
            callback_events,
            deltas,
            total_capture_max_frames,
            total_playback_max_frames,
        })
    }
}

fn normalize_identifier(raw: String, field: &'static str) -> Result<String, LatencyError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(LatencyError::EmptyIdentifier { field });
    }
    Ok(trimmed.to_string())
}

fn merge_ranges(
    port_ids: &[String],
    ranges: &BTreeMap<String, JackLatencyRange>,
) -> Result<JackLatencyRange, LatencyError> {
    let mut merged: Option<JackLatencyRange> = None;
    for port_id in port_ids {
        let range = ranges
            .get(port_id)
            .copied()
            .ok_or_else(|| LatencyError::UnknownPort {
                port_id: port_id.clone(),
            })?;
        merged = Some(match merged {
            Some(current) => current.merge_union(range),
            None => range,
        });
    }
    Ok(merged.unwrap_or_else(JackLatencyRange::zero))
}

fn collect_client_ranges(
    graph: &JackLatencyGraph,
    client_id: &str,
    ranges: &BTreeMap<String, JackLatencyRange>,
) -> BTreeMap<String, JackLatencyRange> {
    let mut collected = BTreeMap::new();
    for (port_id, port) in &graph.ports {
        if port.client_id == client_id
            && let Some(range) = ranges.get(port_id)
        {
            collected.insert(port_id.clone(), *range);
        }
    }
    collected
}

fn collect_deltas(
    previous_map: &BTreeMap<String, JackLatencyRange>,
    current_map: &BTreeMap<String, JackLatencyRange>,
    mode: LatencyMode,
    out: &mut Vec<PortLatencyDelta>,
) {
    for (port_id, current) in current_map {
        let previous = previous_map
            .get(port_id)
            .copied()
            .unwrap_or_else(JackLatencyRange::zero);
        if previous != *current {
            out.push(PortLatencyDelta {
                port_id: port_id.clone(),
                mode,
                previous,
                current: *current,
            });
        }
    }
}

#[cfg(test)]
mod tests;

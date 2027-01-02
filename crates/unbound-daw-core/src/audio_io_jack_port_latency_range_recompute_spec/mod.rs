use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum LatencyCallbackMode {
    Capture,
    Playback,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum PortDirection {
    Input,
    Output,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct PortLatencyRange {
    pub min_frames: u32,
    pub max_frames: u32,
}

impl PortLatencyRange {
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

    pub fn zero() -> Self {
        Self {
            min_frames: 0,
            max_frames: 0,
        }
    }

    pub fn is_valid(&self) -> bool {
        self.min_frames <= self.max_frames
    }

    pub fn merge_union(&self, other: Self) -> Self {
        Self {
            min_frames: self.min_frames.min(other.min_frames),
            max_frames: self.max_frames.max(other.max_frames),
        }
    }

    pub fn checked_shift_add(
        &self,
        extra_min: u32,
        extra_max: u32,
        port_id: u32,
    ) -> Result<Self, LatencyError> {
        if extra_min > extra_max {
            return Err(LatencyError::InvalidRange {
                min_frames: extra_min,
                max_frames: extra_max,
            });
        }
        let min_frames =
            self.min_frames
                .checked_add(extra_min)
                .ok_or(LatencyError::FrameOverflow {
                    port_id,
                    base_frames: self.min_frames,
                    delta_frames: extra_min,
                })?;
        let max_frames =
            self.max_frames
                .checked_add(extra_max)
                .ok_or(LatencyError::FrameOverflow {
                    port_id,
                    base_frames: self.max_frames,
                    delta_frames: extra_max,
                })?;
        Ok(Self {
            min_frames,
            max_frames,
        })
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClientLatencySpec {
    pub client_id: u32,
    pub self_min_frames: u32,
    pub self_max_frames: u32,
    pub bypass_passthrough: bool,
}

impl ClientLatencySpec {
    pub fn effective_delay(&self) -> Result<(u32, u32), LatencyError> {
        if self.self_min_frames > self.self_max_frames {
            return Err(LatencyError::InvalidClientLatency {
                client_id: self.client_id,
                min_frames: self.self_min_frames,
                max_frames: self.self_max_frames,
            });
        }
        if self.bypass_passthrough {
            Ok((0, 0))
        } else {
            Ok((self.self_min_frames, self.self_max_frames))
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PortNodeSpec {
    pub port_id: u32,
    pub client_id: u32,
    pub direction: PortDirection,
    pub physical: bool,
    pub terminal: bool,
    pub own_capture_range: Option<PortLatencyRange>,
    pub own_playback_range: Option<PortLatencyRange>,
    pub cached_capture: PortLatencyRange,
    pub cached_playback: PortLatencyRange,
}

impl PortNodeSpec {
    pub fn range_for_mode(&self, mode: LatencyCallbackMode) -> PortLatencyRange {
        match mode {
            LatencyCallbackMode::Capture => self.cached_capture,
            LatencyCallbackMode::Playback => self.cached_playback,
        }
    }

    pub fn set_range_for_mode(&mut self, mode: LatencyCallbackMode, range: PortLatencyRange) {
        match mode {
            LatencyCallbackMode::Capture => self.cached_capture = range,
            LatencyCallbackMode::Playback => self.cached_playback = range,
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct LatencyGraph {
    pub clients: BTreeMap<u32, ClientLatencySpec>,
    pub ports: BTreeMap<u32, PortNodeSpec>,
    pub connections: BTreeSet<(u32, u32)>,
    pub internal_links: BTreeSet<(u32, u32)>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LatencyError {
    InvalidRange {
        min_frames: u32,
        max_frames: u32,
    },
    InvalidClientLatency {
        client_id: u32,
        min_frames: u32,
        max_frames: u32,
    },
    DuplicateClient {
        client_id: u32,
    },
    DuplicatePort {
        port_id: u32,
    },
    MissingClient {
        port_id: u32,
        client_id: u32,
    },
    MissingPort {
        port_id: u32,
    },
    InvalidConnectionDirection {
        src_port_id: u32,
        dst_port_id: u32,
    },
    InvalidInternalLinkDirection {
        in_port_id: u32,
        out_port_id: u32,
    },
    CrossClientInternalLink {
        in_port_id: u32,
        out_port_id: u32,
        in_client_id: u32,
        out_client_id: u32,
    },
    SelfLoopDetected {
        port_id: u32,
    },
    CycleDetected {
        remaining_ports: usize,
    },
    FrameOverflow {
        port_id: u32,
        base_frames: u32,
        delta_frames: u32,
    },
}

impl LatencyError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidRange {
                min_frames,
                max_frames,
            } => format!(
                "无效延迟区间：最小帧数 {} 大于最大帧数 {}",
                min_frames, max_frames
            ),
            Self::InvalidClientLatency {
                client_id,
                min_frames,
                max_frames,
            } => format!(
                "客户端 {} 内部延迟配置无效：最小帧数 {} 大于最大帧数 {}",
                client_id, min_frames, max_frames
            ),
            Self::DuplicateClient { client_id } => {
                format!("重复注册的客户端编号：{}", client_id)
            }
            Self::DuplicatePort { port_id } => {
                format!("重复注册的端口编号：{}", port_id)
            }
            Self::MissingClient { port_id, client_id } => {
                format!("端口 {} 引用的客户端 {} 不存在", port_id, client_id)
            }
            Self::MissingPort { port_id } => {
                format!("拓扑边引用的端口 {} 不存在", port_id)
            }
            Self::InvalidConnectionDirection {
                src_port_id,
                dst_port_id,
            } => format!(
                "外部连线 {} -> {} 方向非法：必须由输出端口指向输入端口",
                src_port_id, dst_port_id
            ),
            Self::InvalidInternalLinkDirection {
                in_port_id,
                out_port_id,
            } => format!(
                "内部直通边 {} -> {} 方向非法：必须由输入端口指向输出端口",
                in_port_id, out_port_id
            ),
            Self::CrossClientInternalLink {
                in_port_id,
                out_port_id,
                in_client_id,
                out_client_id,
            } => format!(
                "内部直通边 {} -> {} 跨越不同客户端：{} 与 {}",
                in_port_id, out_port_id, in_client_id, out_client_id
            ),
            Self::SelfLoopDetected { port_id } => {
                format!("检测到端口 {} 存在自环边", port_id)
            }
            Self::CycleDetected { remaining_ports } => {
                format!(
                    "拓扑图中检测到环路，剩余未排序端口数量：{}",
                    remaining_ports
                )
            }
            Self::FrameOverflow {
                port_id,
                base_frames,
                delta_frames,
            } => format!(
                "端口 {} 延迟帧数相加溢出：基准 {} 叠加增量 {}",
                port_id, base_frames, delta_frames
            ),
        }
    }
}

impl fmt::Display for LatencyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RecomputeReport {
    pub mode: LatencyCallbackMode,
    pub visited_order: Vec<u32>,
    pub updated_ports: BTreeSet<u32>,
    pub ranges: BTreeMap<u32, PortLatencyRange>,
    pub changed: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FullCycleReport {
    pub capture: RecomputeReport,
    pub playback: RecomputeReport,
    pub roundtrip_by_port: BTreeMap<u32, PortLatencyRange>,
}

impl LatencyGraph {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_client(&mut self, spec: ClientLatencySpec) -> Result<(), LatencyError> {
        spec.effective_delay()?;
        if self.clients.contains_key(&spec.client_id) {
            return Err(LatencyError::DuplicateClient {
                client_id: spec.client_id,
            });
        }
        self.clients.insert(spec.client_id, spec);
        Ok(())
    }

    pub fn add_port(&mut self, port: PortNodeSpec) -> Result<(), LatencyError> {
        if !self.clients.contains_key(&port.client_id) {
            return Err(LatencyError::MissingClient {
                port_id: port.port_id,
                client_id: port.client_id,
            });
        }
        if self.ports.contains_key(&port.port_id) {
            return Err(LatencyError::DuplicatePort {
                port_id: port.port_id,
            });
        }
        if let Some(range) = port.own_capture_range
            && !range.is_valid()
        {
            return Err(LatencyError::InvalidRange {
                min_frames: range.min_frames,
                max_frames: range.max_frames,
            });
        }
        if let Some(range) = port.own_playback_range
            && !range.is_valid()
        {
            return Err(LatencyError::InvalidRange {
                min_frames: range.min_frames,
                max_frames: range.max_frames,
            });
        }
        if !port.cached_capture.is_valid() {
            return Err(LatencyError::InvalidRange {
                min_frames: port.cached_capture.min_frames,
                max_frames: port.cached_capture.max_frames,
            });
        }
        if !port.cached_playback.is_valid() {
            return Err(LatencyError::InvalidRange {
                min_frames: port.cached_playback.min_frames,
                max_frames: port.cached_playback.max_frames,
            });
        }
        self.ports.insert(port.port_id, port);
        Ok(())
    }

    pub fn connect_ports(
        &mut self,
        src_port_id: u32,
        dst_port_id: u32,
    ) -> Result<(), LatencyError> {
        if src_port_id == dst_port_id {
            return Err(LatencyError::SelfLoopDetected {
                port_id: src_port_id,
            });
        }
        let src = self
            .ports
            .get(&src_port_id)
            .ok_or(LatencyError::MissingPort {
                port_id: src_port_id,
            })?;
        let dst = self
            .ports
            .get(&dst_port_id)
            .ok_or(LatencyError::MissingPort {
                port_id: dst_port_id,
            })?;
        if src.direction != PortDirection::Output || dst.direction != PortDirection::Input {
            return Err(LatencyError::InvalidConnectionDirection {
                src_port_id,
                dst_port_id,
            });
        }
        self.connections.insert((src_port_id, dst_port_id));
        Ok(())
    }

    pub fn add_internal_link(
        &mut self,
        in_port_id: u32,
        out_port_id: u32,
    ) -> Result<(), LatencyError> {
        if in_port_id == out_port_id {
            return Err(LatencyError::SelfLoopDetected {
                port_id: in_port_id,
            });
        }
        let input = self
            .ports
            .get(&in_port_id)
            .ok_or(LatencyError::MissingPort {
                port_id: in_port_id,
            })?;
        let output = self
            .ports
            .get(&out_port_id)
            .ok_or(LatencyError::MissingPort {
                port_id: out_port_id,
            })?;
        if input.direction != PortDirection::Input || output.direction != PortDirection::Output {
            return Err(LatencyError::InvalidInternalLinkDirection {
                in_port_id,
                out_port_id,
            });
        }
        if input.client_id != output.client_id {
            return Err(LatencyError::CrossClientInternalLink {
                in_port_id,
                out_port_id,
                in_client_id: input.client_id,
                out_client_id: output.client_id,
            });
        }
        self.internal_links.insert((in_port_id, out_port_id));
        Ok(())
    }

    pub fn validate_topology(&self) -> Result<Vec<u32>, LatencyError> {
        for client in self.clients.values() {
            client.effective_delay()?;
        }
        for port in self.ports.values() {
            if !self.clients.contains_key(&port.client_id) {
                return Err(LatencyError::MissingClient {
                    port_id: port.port_id,
                    client_id: port.client_id,
                });
            }
            if let Some(range) = port.own_capture_range
                && !range.is_valid()
            {
                return Err(LatencyError::InvalidRange {
                    min_frames: range.min_frames,
                    max_frames: range.max_frames,
                });
            }
            if let Some(range) = port.own_playback_range
                && !range.is_valid()
            {
                return Err(LatencyError::InvalidRange {
                    min_frames: range.min_frames,
                    max_frames: range.max_frames,
                });
            }
        }
        for &(src_port_id, dst_port_id) in &self.connections {
            if src_port_id == dst_port_id {
                return Err(LatencyError::SelfLoopDetected {
                    port_id: src_port_id,
                });
            }
            let src = self
                .ports
                .get(&src_port_id)
                .ok_or(LatencyError::MissingPort {
                    port_id: src_port_id,
                })?;
            let dst = self
                .ports
                .get(&dst_port_id)
                .ok_or(LatencyError::MissingPort {
                    port_id: dst_port_id,
                })?;
            if src.direction != PortDirection::Output || dst.direction != PortDirection::Input {
                return Err(LatencyError::InvalidConnectionDirection {
                    src_port_id,
                    dst_port_id,
                });
            }
        }
        for &(in_port_id, out_port_id) in &self.internal_links {
            if in_port_id == out_port_id {
                return Err(LatencyError::SelfLoopDetected {
                    port_id: in_port_id,
                });
            }
            let input = self
                .ports
                .get(&in_port_id)
                .ok_or(LatencyError::MissingPort {
                    port_id: in_port_id,
                })?;
            let output = self
                .ports
                .get(&out_port_id)
                .ok_or(LatencyError::MissingPort {
                    port_id: out_port_id,
                })?;
            if input.direction != PortDirection::Input || output.direction != PortDirection::Output
            {
                return Err(LatencyError::InvalidInternalLinkDirection {
                    in_port_id,
                    out_port_id,
                });
            }
            if input.client_id != output.client_id {
                return Err(LatencyError::CrossClientInternalLink {
                    in_port_id,
                    out_port_id,
                    in_client_id: input.client_id,
                    out_client_id: output.client_id,
                });
            }
        }
        self.topological_sort()
    }

    fn topological_sort(&self) -> Result<Vec<u32>, LatencyError> {
        let mut indegree: BTreeMap<u32, usize> = BTreeMap::new();
        let mut adj: BTreeMap<u32, BTreeSet<u32>> = BTreeMap::new();
        for &port_id in self.ports.keys() {
            indegree.insert(port_id, 0);
            adj.insert(port_id, BTreeSet::new());
        }
        for &(src, dst) in self.connections.iter().chain(self.internal_links.iter()) {
            if let Some(neighbors) = adj.get_mut(&src)
                && neighbors.insert(dst)
                && let Some(deg) = indegree.get_mut(&dst)
            {
                *deg += 1;
            }
        }
        let mut ready: BTreeSet<u32> = BTreeSet::new();
        for (&port_id, &deg) in &indegree {
            if deg == 0 {
                ready.insert(port_id);
            }
        }
        let mut queue: VecDeque<u32> = VecDeque::new();
        for port_id in ready {
            queue.push_back(port_id);
        }
        let mut order: Vec<u32> = Vec::with_capacity(self.ports.len());
        while let Some(node) = queue.pop_front() {
            order.push(node);
            if let Some(neighbors) = adj.get(&node) {
                for &next in neighbors {
                    if let Some(deg) = indegree.get_mut(&next) {
                        *deg -= 1;
                        if *deg == 0 {
                            queue.push_back(next);
                        }
                    }
                }
            }
        }
        if order.len() != self.ports.len() {
            return Err(LatencyError::CycleDetected {
                remaining_ports: self.ports.len() - order.len(),
            });
        }
        Ok(order)
    }

    fn merge_optional_range(
        current: Option<PortLatencyRange>,
        incoming: PortLatencyRange,
    ) -> PortLatencyRange {
        match current {
            Some(existing) => existing.merge_union(incoming),
            None => incoming,
        }
    }

    pub fn recompute_latency_ranges(
        &mut self,
        mode: LatencyCallbackMode,
    ) -> Result<RecomputeReport, LatencyError> {
        let forward_order = self.validate_topology()?;
        let visited_order = match mode {
            LatencyCallbackMode::Capture => forward_order,
            LatencyCallbackMode::Playback => {
                let mut rev = forward_order;
                rev.reverse();
                rev
            }
        };

        let mut ext_in_by_dst: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        let mut ext_out_by_src: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        for &(src, dst) in &self.connections {
            ext_in_by_dst.entry(dst).or_default().push(src);
            ext_out_by_src.entry(src).or_default().push(dst);
        }

        let mut int_in_by_out: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        let mut int_out_by_in: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        for &(inp, outp) in &self.internal_links {
            int_in_by_out.entry(outp).or_default().push(inp);
            int_out_by_in.entry(inp).or_default().push(outp);
        }

        let mut computed: BTreeMap<u32, PortLatencyRange> = BTreeMap::new();
        for &port_id in &visited_order {
            let port = self
                .ports
                .get(&port_id)
                .ok_or(LatencyError::MissingPort { port_id })?;
            let client = self
                .clients
                .get(&port.client_id)
                .ok_or(LatencyError::MissingClient {
                    port_id,
                    client_id: port.client_id,
                })?;
            let (eff_min, eff_max) = client.effective_delay()?;

            let range = match (mode, port.direction) {
                (LatencyCallbackMode::Capture, PortDirection::Input) => {
                    let mut acc = port.own_capture_range;
                    if let Some(sources) = ext_in_by_dst.get(&port_id) {
                        for &src_id in sources {
                            let src_range = computed
                                .get(&src_id)
                                .copied()
                                .unwrap_or_else(PortLatencyRange::zero);
                            acc = Some(Self::merge_optional_range(acc, src_range));
                        }
                    }
                    acc.unwrap_or_else(PortLatencyRange::zero)
                }
                (LatencyCallbackMode::Capture, PortDirection::Output) => {
                    let mut acc = port.own_capture_range;
                    if let Some(inputs) = int_in_by_out.get(&port_id) {
                        for &in_id in inputs {
                            let in_range = computed
                                .get(&in_id)
                                .copied()
                                .unwrap_or_else(PortLatencyRange::zero);
                            let shifted = in_range.checked_shift_add(eff_min, eff_max, port_id)?;
                            acc = Some(Self::merge_optional_range(acc, shifted));
                        }
                    }
                    acc.unwrap_or_else(PortLatencyRange::zero)
                }
                (LatencyCallbackMode::Playback, PortDirection::Output) => {
                    let mut acc = port.own_playback_range;
                    if let Some(targets) = ext_out_by_src.get(&port_id) {
                        for &dst_id in targets {
                            let dst_range = computed
                                .get(&dst_id)
                                .copied()
                                .unwrap_or_else(PortLatencyRange::zero);
                            acc = Some(Self::merge_optional_range(acc, dst_range));
                        }
                    }
                    acc.unwrap_or_else(PortLatencyRange::zero)
                }
                (LatencyCallbackMode::Playback, PortDirection::Input) => {
                    let mut acc = port.own_playback_range;
                    if let Some(outputs) = int_out_by_in.get(&port_id) {
                        for &out_id in outputs {
                            let out_range = computed
                                .get(&out_id)
                                .copied()
                                .unwrap_or_else(PortLatencyRange::zero);
                            let shifted = out_range.checked_shift_add(eff_min, eff_max, port_id)?;
                            acc = Some(Self::merge_optional_range(acc, shifted));
                        }
                    }
                    acc.unwrap_or_else(PortLatencyRange::zero)
                }
            };
            computed.insert(port_id, range);
        }

        let mut updated_ports: BTreeSet<u32> = BTreeSet::new();
        for (&port_id, &new_range) in &computed {
            if let Some(port) = self.ports.get_mut(&port_id) {
                let prev = port.range_for_mode(mode);
                if prev != new_range {
                    port.set_range_for_mode(mode, new_range);
                    updated_ports.insert(port_id);
                }
            }
        }
        let changed = !updated_ports.is_empty();
        Ok(RecomputeReport {
            mode,
            visited_order,
            updated_ports,
            ranges: computed,
            changed,
        })
    }

    pub fn run_full_recompute_cycle(&mut self) -> Result<FullCycleReport, LatencyError> {
        let capture = self.recompute_latency_ranges(LatencyCallbackMode::Capture)?;
        let playback = self.recompute_latency_ranges(LatencyCallbackMode::Playback)?;
        let mut roundtrip_by_port: BTreeMap<u32, PortLatencyRange> = BTreeMap::new();
        for (&port_id, port) in &self.ports {
            let total = port.cached_capture.checked_shift_add(
                port.cached_playback.min_frames,
                port.cached_playback.max_frames,
                port_id,
            )?;
            roundtrip_by_port.insert(port_id, total);
        }
        Ok(FullCycleReport {
            capture,
            playback,
            roundtrip_by_port,
        })
    }

    pub fn verify_monotonic_invariants(&self) -> Result<(), LatencyError> {
        for port in self.ports.values() {
            if !port.cached_capture.is_valid() {
                return Err(LatencyError::InvalidRange {
                    min_frames: port.cached_capture.min_frames,
                    max_frames: port.cached_capture.max_frames,
                });
            }
            if !port.cached_playback.is_valid() {
                return Err(LatencyError::InvalidRange {
                    min_frames: port.cached_playback.min_frames,
                    max_frames: port.cached_playback.max_frames,
                });
            }
        }
        for &(in_id, out_id) in &self.internal_links {
            let inp = self
                .ports
                .get(&in_id)
                .ok_or(LatencyError::MissingPort { port_id: in_id })?;
            let outp = self
                .ports
                .get(&out_id)
                .ok_or(LatencyError::MissingPort { port_id: out_id })?;
            let client = self
                .clients
                .get(&inp.client_id)
                .ok_or(LatencyError::MissingClient {
                    port_id: in_id,
                    client_id: inp.client_id,
                })?;
            let (eff_min, eff_max) = client.effective_delay()?;
            let expected_cap_min = inp.cached_capture.min_frames.checked_add(eff_min).ok_or(
                LatencyError::FrameOverflow {
                    port_id: out_id,
                    base_frames: inp.cached_capture.min_frames,
                    delta_frames: eff_min,
                },
            )?;
            let expected_cap_max = inp.cached_capture.max_frames.checked_add(eff_max).ok_or(
                LatencyError::FrameOverflow {
                    port_id: out_id,
                    base_frames: inp.cached_capture.max_frames,
                    delta_frames: eff_max,
                },
            )?;
            if outp.cached_capture.min_frames > expected_cap_min && outp.own_capture_range.is_none()
            {
                return Err(LatencyError::InvalidRange {
                    min_frames: outp.cached_capture.min_frames,
                    max_frames: expected_cap_min,
                });
            }
            if outp.cached_capture.max_frames < expected_cap_max {
                return Err(LatencyError::InvalidRange {
                    min_frames: expected_cap_max,
                    max_frames: outp.cached_capture.max_frames,
                });
            }
        }
        Ok(())
    }
}

pub fn format_range_zh(range: PortLatencyRange) -> String {
    format!("最小 {} 帧，最大 {} 帧", range.min_frames, range.max_frames)
}

#[cfg(test)]
mod tests;

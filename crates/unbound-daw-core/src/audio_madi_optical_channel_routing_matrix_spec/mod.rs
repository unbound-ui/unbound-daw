use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_64_PRIME: u64 = 0x00000100000001b3;
const VARISPEED_MAX_BPS: i32 = 1250;
const VARISPEED_BASE_BPS: i64 = 10_000;
const MIN_GAIN_MILLIDB: i32 = -120_000;
const MAX_GAIN_MILLIDB: i32 = 12_000;
const SUBFRAME_BITS: u8 = 32;
const MAX_GLITCH_FREE_GUARD_SAMPLES: u32 = 48_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MadiSpecError {
    InvalidSampleRate {
        rate_hz: u32,
    },
    SmuxRateMismatch {
        smux_mode: MadiSmuxMode,
        rate_hz: u32,
        required_hz: u32,
    },
    VarispeedOutOfRange {
        varispeed_bps: i32,
    },
    InvalidPortConfiguration {
        port_id: u16,
        detail: String,
    },
    DuplicatePort {
        port_id: u16,
    },
    UnknownPort {
        port_id: u16,
    },
    PortDirectionNotAllowed {
        port_id: u16,
        as_source: bool,
    },
    ChannelOutOfRange {
        port_id: u16,
        channel: u16,
        max_channel: u16,
    },
    GainOutOfRange {
        gain_millidb: i32,
    },
    SampleRateDomainMismatch {
        source_port_id: u16,
        source_hz: u32,
        destination_port_id: u16,
        destination_hz: u32,
    },
    DestinationConflict {
        destination: MadiChannelEndpoint,
        existing_source: MadiChannelEndpoint,
        attempted_source: MadiChannelEndpoint,
    },
    FeedbackLoopDetected {
        cycle_path: Vec<MadiChannelEndpoint>,
    },
    CompensationLimitExceeded {
        destination: MadiChannelEndpoint,
        required_samples: u32,
        limit_samples: u32,
    },
    InvalidThresholdConfiguration {
        detail: String,
    },
    InvalidTelemetrySample {
        detail: String,
    },
    FingerprintMismatch {
        target: u64,
        actual: u64,
    },
}

impl fmt::Display for MadiSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { rate_hz } => {
                write!(
                    f,
                    "非法的 MADI 标称采样率 {} Hz，仅支持 48000、96000 或 192000 Hz",
                    rate_hz
                )
            }
            Self::SmuxRateMismatch {
                smux_mode,
                rate_hz,
                required_hz,
            } => {
                write!(
                    f,
                    "SMUX 倍频模式 {:?} 与采样率 {} Hz 不匹配，应为 {} Hz",
                    smux_mode, rate_hz, required_hz
                )
            }
            Self::VarispeedOutOfRange { varispeed_bps } => {
                write!(
                    f,
                    "变速偏移 {} 万分比超出 MADI 规范允许范围（正负 1250 万分比，即正负 12.5%）",
                    varispeed_bps
                )
            }
            Self::InvalidPortConfiguration { port_id, detail } => {
                write!(f, "端口 {} 配置无效：{}", port_id, detail)
            }
            Self::DuplicatePort { port_id } => {
                write!(f, "端口 {} 已存在，禁止重复注册", port_id)
            }
            Self::UnknownPort { port_id } => {
                write!(f, "未找到编号为 {} 的 MADI 端口", port_id)
            }
            Self::PortDirectionNotAllowed { port_id, as_source } => {
                if *as_source {
                    write!(f, "端口 {} 未启用输入功能，无法作为路由源端", port_id)
                } else {
                    write!(f, "端口 {} 未启用输出功能，无法作为路由目标端", port_id)
                }
            }
            Self::ChannelOutOfRange {
                port_id,
                channel,
                max_channel,
            } => {
                write!(
                    f,
                    "端口 {} 通道编号 {} 越界，有效范围为 1 至 {}",
                    port_id, channel, max_channel
                )
            }
            Self::GainOutOfRange { gain_millidb } => {
                write!(
                    f,
                    "路由增益 {} 毫分贝超出允许范围（{} 至 {} 毫分贝）",
                    gain_millidb, MIN_GAIN_MILLIDB, MAX_GAIN_MILLIDB
                )
            }
            Self::SampleRateDomainMismatch {
                source_port_id,
                source_hz,
                destination_port_id,
                destination_hz,
            } => {
                write!(
                    f,
                    "源端口 {}（{} Hz）与目标端口 {}（{} Hz）有效采样率不一致，禁止直连路由",
                    source_port_id, source_hz, destination_port_id, destination_hz
                )
            }
            Self::DestinationConflict {
                destination,
                existing_source,
                attempted_source,
            } => {
                write!(
                    f,
                    "目标端点 P{}:CH{} 已被 P{}:CH{} 占用，拒绝 P{}:CH{} 的多对一冲突覆写",
                    destination.port_id,
                    destination.channel,
                    existing_source.port_id,
                    existing_source.channel,
                    attempted_source.port_id,
                    attempted_source.channel
                )
            }
            Self::FeedbackLoopDetected { cycle_path } => {
                let path_text = format_endpoint_path(cycle_path);
                write!(f, "检测到路由反馈环路，已拒绝连接：{}", path_text)
            }
            Self::CompensationLimitExceeded {
                destination,
                required_samples,
                limit_samples,
            } => {
                write!(
                    f,
                    "目标端点 P{}:CH{} 所需延迟补偿 {} 采样点超出上限 {} 采样点",
                    destination.port_id, destination.channel, required_samples, limit_samples
                )
            }
            Self::InvalidThresholdConfiguration { detail } => {
                write!(f, "冗余链路健康阈值配置无效：{}", detail)
            }
            Self::InvalidTelemetrySample { detail } => {
                write!(f, "链路遥测采样数据无效：{}", detail)
            }
            Self::FingerprintMismatch { target, actual } => {
                write!(
                    f,
                    "配置快照指纹校验失败：期望 {:016x}，实际 {:016x}",
                    target, actual
                )
            }
        }
    }
}

impl std::error::Error for MadiSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MadiPhysicalMedium {
    OpticalMultimode,
    OpticalSinglemode,
    CoaxialBnc,
}

impl MadiPhysicalMedium {
    pub fn code(self) -> u8 {
        match self {
            Self::OpticalMultimode => 1,
            Self::OpticalSinglemode => 2,
            Self::CoaxialBnc => 3,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::OpticalMultimode => "多模光纤",
            Self::OpticalSinglemode => "单模光纤",
            Self::CoaxialBnc => "同轴电缆",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MadiChannelMode {
    Mode56,
    Mode64,
}

impl MadiChannelMode {
    pub fn base_channel_count(self) -> u16 {
        match self {
            Self::Mode56 => 56,
            Self::Mode64 => 64,
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::Mode56 => 56,
            Self::Mode64 => 64,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MadiSmuxMode {
    SingleSpeed1x,
    DoubleSpeed2x,
    QuadSpeed4x,
}

impl MadiSmuxMode {
    pub fn divisor(self) -> u16 {
        match self {
            Self::SingleSpeed1x => 1,
            Self::DoubleSpeed2x => 2,
            Self::QuadSpeed4x => 4,
        }
    }

    pub fn required_nominal_rate_hz(self) -> u32 {
        match self {
            Self::SingleSpeed1x => 48_000,
            Self::DoubleSpeed2x => 96_000,
            Self::QuadSpeed4x => 192_000,
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::SingleSpeed1x => 1,
            Self::DoubleSpeed2x => 2,
            Self::QuadSpeed4x => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MadiLinkFormatSpec {
    pub medium: MadiPhysicalMedium,
    pub channel_mode: MadiChannelMode,
    pub smux_mode: MadiSmuxMode,
    pub nominal_sample_rate_hz: u32,
    pub varispeed_bps: i32,
}

impl MadiLinkFormatSpec {
    pub fn new(
        medium: MadiPhysicalMedium,
        channel_mode: MadiChannelMode,
        smux_mode: MadiSmuxMode,
        nominal_sample_rate_hz: u32,
        varispeed_bps: i32,
    ) -> Result<Self, MadiSpecError> {
        let spec = Self {
            medium,
            channel_mode,
            smux_mode,
            nominal_sample_rate_hz,
            varispeed_bps,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> Result<(), MadiSpecError> {
        match self.nominal_sample_rate_hz {
            48_000 | 96_000 | 192_000 => {}
            other => {
                return Err(MadiSpecError::InvalidSampleRate { rate_hz: other });
            }
        }
        let required_hz = self.smux_mode.required_nominal_rate_hz();
        if self.nominal_sample_rate_hz != required_hz {
            return Err(MadiSpecError::SmuxRateMismatch {
                smux_mode: self.smux_mode,
                rate_hz: self.nominal_sample_rate_hz,
                required_hz,
            });
        }
        if !self.is_varispeed_within_bounds() {
            return Err(MadiSpecError::VarispeedOutOfRange {
                varispeed_bps: self.varispeed_bps,
            });
        }
        Ok(())
    }

    pub fn is_varispeed_within_bounds(&self) -> bool {
        (-VARISPEED_MAX_BPS..=VARISPEED_MAX_BPS).contains(&self.varispeed_bps)
    }

    pub fn effective_channel_count(&self) -> u16 {
        self.channel_mode.base_channel_count() / self.smux_mode.divisor()
    }

    pub fn effective_sample_rate_hz(&self) -> u32 {
        let scaled = i64::from(self.nominal_sample_rate_hz)
            * (VARISPEED_BASE_BPS + i64::from(self.varispeed_bps));
        (scaled / VARISPEED_BASE_BPS) as u32
    }

    pub fn subframe_bits(&self) -> u8 {
        SUBFRAME_BITS
    }

    pub fn frame_total_bits(&self) -> u32 {
        u32::from(self.channel_mode.base_channel_count()) * u32::from(SUBFRAME_BITS)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct MadiChannelEndpoint {
    pub port_id: u16,
    pub channel: u16,
}

impl MadiChannelEndpoint {
    pub fn new(port_id: u16, channel: u16) -> Self {
        Self { port_id, channel }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MadiPortSpec {
    pub port_id: u16,
    pub label: String,
    pub format: MadiLinkFormatSpec,
    pub input_enabled: bool,
    pub output_enabled: bool,
    pub intrinsic_latency_samples: u32,
}

impl MadiPortSpec {
    pub fn validate(&self) -> Result<(), MadiSpecError> {
        self.format.validate()?;
        if self.label.trim().is_empty() {
            return Err(MadiSpecError::InvalidPortConfiguration {
                port_id: self.port_id,
                detail: String::from("端口名称不能为空"),
            });
        }
        if !self.input_enabled && !self.output_enabled {
            return Err(MadiSpecError::InvalidPortConfiguration {
                port_id: self.port_id,
                detail: String::from("端口至少需启用输入或输出方向之一"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MadiCrosspointRoute {
    pub source: MadiChannelEndpoint,
    pub destination: MadiChannelEndpoint,
    pub gain_millidb: i32,
    pub phase_inverted: bool,
    pub manual_delay_samples: u32,
}

impl MadiCrosspointRoute {
    pub fn unity(source: MadiChannelEndpoint, destination: MadiChannelEndpoint) -> Self {
        Self {
            source,
            destination,
            gain_millidb: 0,
            phase_inverted: false,
            manual_delay_samples: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MadiRejectedRouteReason {
    DestinationConflict {
        existing_source: MadiChannelEndpoint,
    },
    FeedbackLoop {
        cycle_path: Vec<MadiChannelEndpoint>,
    },
    SampleRateMismatch {
        source_hz: u32,
        destination_hz: u32,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MadiRejectedRouteRecord {
    pub source: MadiChannelEndpoint,
    pub destination: MadiChannelEndpoint,
    pub reason: MadiRejectedRouteReason,
    pub message_zh: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MadiDelayCompensationEntry {
    pub source: MadiChannelEndpoint,
    pub destination: MadiChannelEndpoint,
    pub raw_path_latency_samples: u32,
    pub compensation_delay_samples: u32,
    pub aligned_total_latency_samples: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MadiDelayCompensationPlan {
    pub target_aligned_latency_samples: u32,
    pub entries: BTreeMap<MadiChannelEndpoint, MadiDelayCompensationEntry>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MadiChannelOccupancySummary {
    pub total_input_channels: usize,
    pub occupied_input_channels: usize,
    pub idle_input_channels: usize,
    pub total_output_channels: usize,
    pub occupied_output_channels: usize,
    pub idle_output_channels: usize,
    pub active_route_count: usize,
    pub broadcast_source_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MadiRoutingMatrix {
    ports: BTreeMap<u16, MadiPortSpec>,
    routes_by_destination: BTreeMap<MadiChannelEndpoint, MadiCrosspointRoute>,
    destinations_by_source: BTreeMap<MadiChannelEndpoint, BTreeSet<MadiChannelEndpoint>>,
    rejected_conflicts: Vec<MadiRejectedRouteRecord>,
    max_compensation_samples: u32,
}

impl MadiRoutingMatrix {
    pub fn new(max_compensation_samples: u32) -> Result<Self, MadiSpecError> {
        if max_compensation_samples == 0 {
            return Err(MadiSpecError::InvalidThresholdConfiguration {
                detail: String::from("最大延迟补偿采样点数必须大于 0"),
            });
        }
        Ok(Self {
            ports: BTreeMap::new(),
            routes_by_destination: BTreeMap::new(),
            destinations_by_source: BTreeMap::new(),
            rejected_conflicts: Vec::new(),
            max_compensation_samples,
        })
    }

    pub fn register_port(&mut self, port: MadiPortSpec) -> Result<(), MadiSpecError> {
        port.validate()?;
        if self.ports.contains_key(&port.port_id) {
            return Err(MadiSpecError::DuplicatePort {
                port_id: port.port_id,
            });
        }
        self.ports.insert(port.port_id, port);
        Ok(())
    }

    pub fn ports(&self) -> &BTreeMap<u16, MadiPortSpec> {
        &self.ports
    }

    pub fn active_routes(&self) -> &BTreeMap<MadiChannelEndpoint, MadiCrosspointRoute> {
        &self.routes_by_destination
    }

    pub fn rejected_conflicts(&self) -> &[MadiRejectedRouteRecord] {
        &self.rejected_conflicts
    }

    pub fn max_compensation_samples(&self) -> u32 {
        self.max_compensation_samples
    }

    pub fn add_route(&mut self, route: MadiCrosspointRoute) -> Result<(), MadiSpecError> {
        let source_port =
            self.ports
                .get(&route.source.port_id)
                .ok_or(MadiSpecError::UnknownPort {
                    port_id: route.source.port_id,
                })?;
        let dest_port =
            self.ports
                .get(&route.destination.port_id)
                .ok_or(MadiSpecError::UnknownPort {
                    port_id: route.destination.port_id,
                })?;

        if !source_port.input_enabled {
            return Err(MadiSpecError::PortDirectionNotAllowed {
                port_id: route.source.port_id,
                as_source: true,
            });
        }
        if !dest_port.output_enabled {
            return Err(MadiSpecError::PortDirectionNotAllowed {
                port_id: route.destination.port_id,
                as_source: false,
            });
        }

        let source_max_ch = source_port.format.effective_channel_count();
        if route.source.channel == 0 || route.source.channel > source_max_ch {
            return Err(MadiSpecError::ChannelOutOfRange {
                port_id: route.source.port_id,
                channel: route.source.channel,
                max_channel: source_max_ch,
            });
        }

        let dest_max_ch = dest_port.format.effective_channel_count();
        if route.destination.channel == 0 || route.destination.channel > dest_max_ch {
            return Err(MadiSpecError::ChannelOutOfRange {
                port_id: route.destination.port_id,
                channel: route.destination.channel,
                max_channel: dest_max_ch,
            });
        }

        if !(MIN_GAIN_MILLIDB..=MAX_GAIN_MILLIDB).contains(&route.gain_millidb) {
            return Err(MadiSpecError::GainOutOfRange {
                gain_millidb: route.gain_millidb,
            });
        }

        let source_hz = source_port.format.effective_sample_rate_hz();
        let destination_hz = dest_port.format.effective_sample_rate_hz();
        if source_hz != destination_hz {
            let err = MadiSpecError::SampleRateDomainMismatch {
                source_port_id: route.source.port_id,
                source_hz,
                destination_port_id: route.destination.port_id,
                destination_hz,
            };
            self.rejected_conflicts.push(MadiRejectedRouteRecord {
                source: route.source,
                destination: route.destination,
                reason: MadiRejectedRouteReason::SampleRateMismatch {
                    source_hz,
                    destination_hz,
                },
                message_zh: err.to_string(),
            });
            return Err(err);
        }

        if let Some(existing) = self.routes_by_destination.get(&route.destination) {
            let err = MadiSpecError::DestinationConflict {
                destination: route.destination,
                existing_source: existing.source,
                attempted_source: route.source,
            };
            self.rejected_conflicts.push(MadiRejectedRouteRecord {
                source: route.source,
                destination: route.destination,
                reason: MadiRejectedRouteReason::DestinationConflict {
                    existing_source: existing.source,
                },
                message_zh: err.to_string(),
            });
            return Err(err);
        }

        if let Some(cycle_path) = self.detect_cycle_if_added(route.source, route.destination) {
            let err = MadiSpecError::FeedbackLoopDetected {
                cycle_path: cycle_path.clone(),
            };
            self.rejected_conflicts.push(MadiRejectedRouteRecord {
                source: route.source,
                destination: route.destination,
                reason: MadiRejectedRouteReason::FeedbackLoop { cycle_path },
                message_zh: err.to_string(),
            });
            return Err(err);
        }

        self.routes_by_destination.insert(route.destination, route);
        self.destinations_by_source
            .entry(route.source)
            .or_default()
            .insert(route.destination);
        Ok(())
    }

    pub fn remove_route(
        &mut self,
        destination: MadiChannelEndpoint,
    ) -> Option<MadiCrosspointRoute> {
        let removed = self.routes_by_destination.remove(&destination)?;
        let remove_source_entry =
            if let Some(targets) = self.destinations_by_source.get_mut(&removed.source) {
                targets.remove(&destination);
                targets.is_empty()
            } else {
                false
            };
        if remove_source_entry {
            self.destinations_by_source.remove(&removed.source);
        }
        Some(removed)
    }

    pub fn broadcast_fanout(&self, source: MadiChannelEndpoint) -> Vec<MadiChannelEndpoint> {
        match self.destinations_by_source.get(&source) {
            Some(targets) => targets.iter().copied().collect(),
            None => Vec::new(),
        }
    }

    pub fn compute_delay_compensation_plan(
        &self,
    ) -> Result<MadiDelayCompensationPlan, MadiSpecError> {
        let mut raw_latencies: BTreeMap<MadiChannelEndpoint, u32> = BTreeMap::new();
        let mut max_latency: u32 = 0;

        for (&destination, route) in &self.routes_by_destination {
            let raw_latency = self.resolve_cumulative_latency(destination, &mut BTreeSet::new())?;
            raw_latencies.insert(destination, raw_latency);
            if raw_latency > max_latency {
                max_latency = raw_latency;
            }
            let _ = route;
        }

        let mut entries = BTreeMap::new();
        for (&destination, route) in &self.routes_by_destination {
            let raw_latency = match raw_latencies.get(&destination) {
                Some(&val) => val,
                None => 0,
            };
            let compensation = max_latency.saturating_sub(raw_latency);
            if compensation > self.max_compensation_samples {
                return Err(MadiSpecError::CompensationLimitExceeded {
                    destination,
                    required_samples: compensation,
                    limit_samples: self.max_compensation_samples,
                });
            }
            entries.insert(
                destination,
                MadiDelayCompensationEntry {
                    source: route.source,
                    destination,
                    raw_path_latency_samples: raw_latency,
                    compensation_delay_samples: compensation,
                    aligned_total_latency_samples: raw_latency.saturating_add(compensation),
                },
            );
        }

        Ok(MadiDelayCompensationPlan {
            target_aligned_latency_samples: max_latency,
            entries,
        })
    }

    pub fn occupancy_summary(&self) -> MadiChannelOccupancySummary {
        let mut total_input_channels: usize = 0;
        let mut total_output_channels: usize = 0;
        for port in self.ports.values() {
            let channels = usize::from(port.format.effective_channel_count());
            if port.input_enabled {
                total_input_channels = total_input_channels.saturating_add(channels);
            }
            if port.output_enabled {
                total_output_channels = total_output_channels.saturating_add(channels);
            }
        }
        let occupied_input_channels = self.destinations_by_source.len();
        let occupied_output_channels = self.routes_by_destination.len();
        let broadcast_source_count = self
            .destinations_by_source
            .values()
            .filter(|targets| targets.len() > 1)
            .count();

        MadiChannelOccupancySummary {
            total_input_channels,
            occupied_input_channels,
            idle_input_channels: total_input_channels.saturating_sub(occupied_input_channels),
            total_output_channels,
            occupied_output_channels,
            idle_output_channels: total_output_channels.saturating_sub(occupied_output_channels),
            active_route_count: self.routes_by_destination.len(),
            broadcast_source_count,
        }
    }

    fn resolve_cumulative_latency(
        &self,
        destination: MadiChannelEndpoint,
        visiting: &mut BTreeSet<MadiChannelEndpoint>,
    ) -> Result<u32, MadiSpecError> {
        if !visiting.insert(destination) {
            return Err(MadiSpecError::FeedbackLoopDetected {
                cycle_path: vec![destination],
            });
        }

        let route = match self.routes_by_destination.get(&destination) {
            Some(r) => r,
            None => {
                visiting.remove(&destination);
                return Ok(0);
            }
        };

        let dest_intrinsic = match self.ports.get(&destination.port_id) {
            Some(p) => p.intrinsic_latency_samples,
            None => 0,
        };

        let upstream_latency = if self.routes_by_destination.contains_key(&route.source) {
            self.resolve_cumulative_latency(route.source, visiting)?
        } else {
            match self.ports.get(&route.source.port_id) {
                Some(p) => p.intrinsic_latency_samples,
                None => 0,
            }
        };

        visiting.remove(&destination);

        Ok(upstream_latency
            .saturating_add(dest_intrinsic)
            .saturating_add(route.manual_delay_samples))
    }

    fn detect_cycle_if_added(
        &self,
        source: MadiChannelEndpoint,
        destination: MadiChannelEndpoint,
    ) -> Option<Vec<MadiChannelEndpoint>> {
        if source == destination {
            return Some(vec![source, destination]);
        }

        let mut stack: Vec<(MadiChannelEndpoint, Vec<MadiChannelEndpoint>)> =
            vec![(destination, vec![source, destination])];
        let mut visited: BTreeSet<MadiChannelEndpoint> = BTreeSet::new();

        while let Some((current, path)) = stack.pop() {
            if !visited.insert(current) {
                continue;
            }
            if let Some(next_targets) = self.destinations_by_source.get(&current) {
                for &next in next_targets {
                    let mut next_path = path.clone();
                    next_path.push(next);
                    if next == source {
                        return Some(next_path);
                    }
                    if !visited.contains(&next) {
                        stack.push((next, next_path));
                    }
                }
            }
        }
        None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MadiRedundancyRole {
    Primary,
    Secondary,
}

impl MadiRedundancyRole {
    pub fn counterpart(self) -> Self {
        match self {
            Self::Primary => Self::Secondary,
            Self::Secondary => Self::Primary,
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::Primary => 1,
            Self::Secondary => 2,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Primary => "主光纤链路",
            Self::Secondary => "备光纤链路",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MadiLinkHealthState {
    Healthy,
    Degraded,
    Failed,
}

impl MadiLinkHealthState {
    pub fn code(self) -> u8 {
        match self {
            Self::Healthy => 0,
            Self::Degraded => 1,
            Self::Failed => 2,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Healthy => "健康",
            Self::Degraded => "降级预警",
            Self::Failed => "故障失锁",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MadiOpticalHealthThresholds {
    pub min_optical_power_tenth_dbm: i32,
    pub warn_optical_power_tenth_dbm: i32,
    pub max_optical_power_tenth_dbm: i32,
    pub warn_crc_error_rate_ppm: u32,
    pub max_crc_error_rate_ppm: u32,
    pub window_sample_capacity: usize,
    pub max_unlock_events_in_window: u32,
    pub glitch_free_guard_window_samples: u32,
    pub switch_holdoff_frames: u64,
}

impl MadiOpticalHealthThresholds {
    pub fn default_optical_spec() -> Self {
        Self {
            min_optical_power_tenth_dbm: -240,
            warn_optical_power_tenth_dbm: -180,
            max_optical_power_tenth_dbm: -30,
            warn_crc_error_rate_ppm: 50,
            max_crc_error_rate_ppm: 500,
            window_sample_capacity: 16,
            max_unlock_events_in_window: 2,
            glitch_free_guard_window_samples: 256,
            switch_holdoff_frames: 8,
        }
    }

    pub fn validate(&self) -> Result<(), MadiSpecError> {
        if self.min_optical_power_tenth_dbm >= self.warn_optical_power_tenth_dbm
            || self.warn_optical_power_tenth_dbm >= self.max_optical_power_tenth_dbm
        {
            return Err(MadiSpecError::InvalidThresholdConfiguration {
                detail: String::from("光功率阈值必须严格满足 最低门限 < 预警门限 < 过载上限"),
            });
        }
        if self.warn_crc_error_rate_ppm > self.max_crc_error_rate_ppm {
            return Err(MadiSpecError::InvalidThresholdConfiguration {
                detail: String::from("CRC 预警误码率不得高于最大允许误码率"),
            });
        }
        if self.window_sample_capacity == 0 {
            return Err(MadiSpecError::InvalidThresholdConfiguration {
                detail: String::from("误码率统计窗口容量必须大于 0"),
            });
        }
        if self.glitch_free_guard_window_samples == 0
            || self.glitch_free_guard_window_samples > MAX_GLITCH_FREE_GUARD_SAMPLES
        {
            return Err(MadiSpecError::InvalidThresholdConfiguration {
                detail: format!(
                    "平滑无爆音切换保护窗口须在 1 至 {} 采样点之间",
                    MAX_GLITCH_FREE_GUARD_SAMPLES
                ),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MadiLinkTelemetrySample {
    pub frame_index: u64,
    pub optical_power_tenth_dbm: i32,
    pub locked: bool,
    pub crc_errors: u32,
    pub frames_observed: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MadiLinkHealthSnapshot {
    pub sample_count: usize,
    pub total_frames_in_window: u64,
    pub total_crc_errors_in_window: u64,
    pub crc_error_rate_ppm: u32,
    pub unlock_events_in_window: u32,
    pub latest_optical_power_tenth_dbm: Option<i32>,
    pub latest_locked: bool,
    pub health_state: MadiLinkHealthState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MadiLinkHealthWindow {
    samples: VecDeque<MadiLinkTelemetrySample>,
    total_frames: u64,
    total_crc_errors: u64,
    unlock_events: u32,
    latest_optical_power_tenth_dbm: Option<i32>,
    latest_locked: bool,
}

impl MadiLinkHealthWindow {
    pub fn new() -> Self {
        Self {
            samples: VecDeque::new(),
            total_frames: 0,
            total_crc_errors: 0,
            unlock_events: 0,
            latest_optical_power_tenth_dbm: None,
            latest_locked: true,
        }
    }

    pub fn record_sample(
        &mut self,
        sample: MadiLinkTelemetrySample,
        thresholds: &MadiOpticalHealthThresholds,
    ) -> Result<MadiLinkHealthSnapshot, MadiSpecError> {
        if sample.frames_observed == 0 {
            return Err(MadiSpecError::InvalidTelemetrySample {
                detail: String::from("遥测样本的观测帧数必须大于 0"),
            });
        }
        if sample.crc_errors > sample.frames_observed {
            return Err(MadiSpecError::InvalidTelemetrySample {
                detail: String::from("CRC 误码帧数不得大于观测总帧数"),
            });
        }

        if self.samples.len() >= thresholds.window_sample_capacity
            && let Some(evicted) = self.samples.pop_front()
        {
            self.total_frames = self
                .total_frames
                .saturating_sub(u64::from(evicted.frames_observed));
            self.total_crc_errors = self
                .total_crc_errors
                .saturating_sub(u64::from(evicted.crc_errors));
            if !evicted.locked {
                self.unlock_events = self.unlock_events.saturating_sub(1);
            }
        }

        self.total_frames = self
            .total_frames
            .saturating_add(u64::from(sample.frames_observed));
        self.total_crc_errors = self
            .total_crc_errors
            .saturating_add(u64::from(sample.crc_errors));
        if !sample.locked {
            self.unlock_events = self.unlock_events.saturating_add(1);
        }
        self.latest_optical_power_tenth_dbm = Some(sample.optical_power_tenth_dbm);
        self.latest_locked = sample.locked;
        self.samples.push_back(sample);

        Ok(self.snapshot(thresholds))
    }

    pub fn snapshot(&self, thresholds: &MadiOpticalHealthThresholds) -> MadiLinkHealthSnapshot {
        let crc_error_rate_ppm = if self.total_frames == 0 {
            0
        } else {
            let scaled = self.total_crc_errors.saturating_mul(1_000_000);
            let ppm = scaled / self.total_frames;
            match u32::try_from(ppm) {
                Ok(val) => val,
                Err(_) => u32::MAX,
            }
        };

        let power_state = match self.latest_optical_power_tenth_dbm {
            None => MadiLinkHealthState::Healthy,
            Some(power) => {
                if power < thresholds.min_optical_power_tenth_dbm
                    || power > thresholds.max_optical_power_tenth_dbm
                {
                    MadiLinkHealthState::Failed
                } else if power < thresholds.warn_optical_power_tenth_dbm {
                    MadiLinkHealthState::Degraded
                } else {
                    MadiLinkHealthState::Healthy
                }
            }
        };

        let health_state = if !self.latest_locked
            || self.unlock_events > thresholds.max_unlock_events_in_window
            || crc_error_rate_ppm > thresholds.max_crc_error_rate_ppm
            || power_state == MadiLinkHealthState::Failed
        {
            MadiLinkHealthState::Failed
        } else if self.unlock_events > 0
            || crc_error_rate_ppm > thresholds.warn_crc_error_rate_ppm
            || power_state == MadiLinkHealthState::Degraded
        {
            MadiLinkHealthState::Degraded
        } else {
            MadiLinkHealthState::Healthy
        };

        MadiLinkHealthSnapshot {
            sample_count: self.samples.len(),
            total_frames_in_window: self.total_frames,
            total_crc_errors_in_window: self.total_crc_errors,
            crc_error_rate_ppm,
            unlock_events_in_window: self.unlock_events,
            latest_optical_power_tenth_dbm: self.latest_optical_power_tenth_dbm,
            latest_locked: self.latest_locked,
            health_state,
        }
    }
}

impl Default for MadiLinkHealthWindow {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MadiSwitchReason {
    ActiveLinkFailed,
    ActiveLinkDegradedStandbyHealthy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MadiRedundancySwitchEvent {
    pub frame_index: u64,
    pub from: MadiRedundancyRole,
    pub to: MadiRedundancyRole,
    pub crossfade_samples: u32,
    pub reason: MadiSwitchReason,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MadiSwitchDecision {
    StayOnCurrent,
    Switched(MadiRedundancySwitchEvent),
    HeldByGuardWindow { remaining_frames: u64 },
    BothLinksFailed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MadiRedundancyController {
    thresholds: MadiOpticalHealthThresholds,
    active_role: MadiRedundancyRole,
    primary_window: MadiLinkHealthWindow,
    secondary_window: MadiLinkHealthWindow,
    switch_count: u64,
    last_switch_frame: Option<u64>,
    switch_history: Vec<MadiRedundancySwitchEvent>,
}

impl MadiRedundancyController {
    pub fn new(thresholds: MadiOpticalHealthThresholds) -> Result<Self, MadiSpecError> {
        thresholds.validate()?;
        Ok(Self {
            thresholds,
            active_role: MadiRedundancyRole::Primary,
            primary_window: MadiLinkHealthWindow::new(),
            secondary_window: MadiLinkHealthWindow::new(),
            switch_count: 0,
            last_switch_frame: None,
            switch_history: Vec::new(),
        })
    }

    pub fn thresholds(&self) -> MadiOpticalHealthThresholds {
        self.thresholds
    }

    pub fn active_role(&self) -> MadiRedundancyRole {
        self.active_role
    }

    pub fn switch_count(&self) -> u64 {
        self.switch_count
    }

    pub fn switch_history(&self) -> &[MadiRedundancySwitchEvent] {
        &self.switch_history
    }

    pub fn ingest_telemetry(
        &mut self,
        role: MadiRedundancyRole,
        sample: MadiLinkTelemetrySample,
    ) -> Result<MadiLinkHealthSnapshot, MadiSpecError> {
        match role {
            MadiRedundancyRole::Primary => {
                self.primary_window.record_sample(sample, &self.thresholds)
            }
            MadiRedundancyRole::Secondary => self
                .secondary_window
                .record_sample(sample, &self.thresholds),
        }
    }

    pub fn health_snapshot(&self, role: MadiRedundancyRole) -> MadiLinkHealthSnapshot {
        match role {
            MadiRedundancyRole::Primary => self.primary_window.snapshot(&self.thresholds),
            MadiRedundancyRole::Secondary => self.secondary_window.snapshot(&self.thresholds),
        }
    }

    pub fn remaining_guard_frames(&self, current_frame: u64) -> u64 {
        match self.last_switch_frame {
            None => 0,
            Some(last_frame) => {
                let guard_end = last_frame.saturating_add(self.thresholds.switch_holdoff_frames);
                guard_end.saturating_sub(current_frame)
            }
        }
    }

    pub fn evaluate_redundancy(&mut self, current_frame: u64) -> MadiSwitchDecision {
        let active_snap = self.health_snapshot(self.active_role);
        let standby_role = self.active_role.counterpart();
        let standby_snap = self.health_snapshot(standby_role);

        if active_snap.health_state == MadiLinkHealthState::Failed
            && standby_snap.health_state == MadiLinkHealthState::Failed
        {
            return MadiSwitchDecision::BothLinksFailed;
        }

        let switch_reason = match (active_snap.health_state, standby_snap.health_state) {
            (MadiLinkHealthState::Failed, MadiLinkHealthState::Healthy)
            | (MadiLinkHealthState::Failed, MadiLinkHealthState::Degraded) => {
                Some(MadiSwitchReason::ActiveLinkFailed)
            }
            (MadiLinkHealthState::Degraded, MadiLinkHealthState::Healthy) => {
                Some(MadiSwitchReason::ActiveLinkDegradedStandbyHealthy)
            }
            _ => None,
        };

        let reason = match switch_reason {
            Some(r) => r,
            None => return MadiSwitchDecision::StayOnCurrent,
        };

        let remaining = self.remaining_guard_frames(current_frame);
        if remaining > 0 {
            return MadiSwitchDecision::HeldByGuardWindow {
                remaining_frames: remaining,
            };
        }

        let event = MadiRedundancySwitchEvent {
            frame_index: current_frame,
            from: self.active_role,
            to: standby_role,
            crossfade_samples: self.thresholds.glitch_free_guard_window_samples,
            reason,
        };
        self.active_role = standby_role;
        self.switch_count = self.switch_count.saturating_add(1);
        self.last_switch_frame = Some(current_frame);
        self.switch_history.push(event);
        MadiSwitchDecision::Switched(event)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MadiSnapshotFingerprint {
    pub value: u64,
}

impl MadiSnapshotFingerprint {
    pub fn to_hex_string(self) -> String {
        format!("{:016x}", self.value)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MadiDiagnosticReport {
    pub occupancy: MadiChannelOccupancySummary,
    pub rejected_conflict_count: usize,
    pub rejected_conflicts: Vec<MadiRejectedRouteRecord>,
    pub active_redundancy_role: MadiRedundancyRole,
    pub redundancy_switch_count: u64,
    pub primary_health: MadiLinkHealthSnapshot,
    pub secondary_health: MadiLinkHealthSnapshot,
    pub target_aligned_latency_samples: u32,
    pub fingerprint: MadiSnapshotFingerprint,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MadiSystemSpec {
    pub matrix: MadiRoutingMatrix,
    pub redundancy: MadiRedundancyController,
}

impl MadiSystemSpec {
    pub fn new(
        max_compensation_samples: u32,
        thresholds: MadiOpticalHealthThresholds,
    ) -> Result<Self, MadiSpecError> {
        Ok(Self {
            matrix: MadiRoutingMatrix::new(max_compensation_samples)?,
            redundancy: MadiRedundancyController::new(thresholds)?,
        })
    }

    pub fn compute_snapshot_fingerprint(&self) -> Result<MadiSnapshotFingerprint, MadiSpecError> {
        let plan = self.matrix.compute_delay_compensation_plan()?;
        let mut hasher = Fnv1a64Hasher::new();

        hasher.write_u32(self.matrix.max_compensation_samples());
        hasher.write_u64(self.matrix.ports().len() as u64);
        for port in self.matrix.ports().values() {
            hasher.write_u16(port.port_id);
            hasher.write_bytes(port.label.as_bytes());
            hasher.write_u8(port.format.medium.code());
            hasher.write_u8(port.format.channel_mode.code());
            hasher.write_u8(port.format.smux_mode.code());
            hasher.write_u32(port.format.nominal_sample_rate_hz);
            hasher.write_i32(port.format.varispeed_bps);
            hasher.write_u8(u8::from(port.input_enabled));
            hasher.write_u8(u8::from(port.output_enabled));
            hasher.write_u32(port.intrinsic_latency_samples);
        }

        hasher.write_u64(self.matrix.active_routes().len() as u64);
        for route in self.matrix.active_routes().values() {
            hasher.write_u16(route.source.port_id);
            hasher.write_u16(route.source.channel);
            hasher.write_u16(route.destination.port_id);
            hasher.write_u16(route.destination.channel);
            hasher.write_i32(route.gain_millidb);
            hasher.write_u8(u8::from(route.phase_inverted));
            hasher.write_u32(route.manual_delay_samples);
        }

        hasher.write_u32(plan.target_aligned_latency_samples);
        for entry in plan.entries.values() {
            hasher.write_u16(entry.destination.port_id);
            hasher.write_u16(entry.destination.channel);
            hasher.write_u32(entry.compensation_delay_samples);
        }

        let thresholds = self.redundancy.thresholds();
        hasher.write_i32(thresholds.min_optical_power_tenth_dbm);
        hasher.write_i32(thresholds.warn_optical_power_tenth_dbm);
        hasher.write_i32(thresholds.max_optical_power_tenth_dbm);
        hasher.write_u32(thresholds.warn_crc_error_rate_ppm);
        hasher.write_u32(thresholds.max_crc_error_rate_ppm);
        hasher.write_u64(thresholds.window_sample_capacity as u64);
        hasher.write_u32(thresholds.max_unlock_events_in_window);
        hasher.write_u32(thresholds.glitch_free_guard_window_samples);
        hasher.write_u64(thresholds.switch_holdoff_frames);
        hasher.write_u8(self.redundancy.active_role().code());
        hasher.write_u64(self.redundancy.switch_count());

        Ok(MadiSnapshotFingerprint {
            value: hasher.finish(),
        })
    }

    pub fn verify_snapshot_fingerprint(&self, target: u64) -> Result<(), MadiSpecError> {
        let actual = self.compute_snapshot_fingerprint()?.value;
        if actual != target {
            return Err(MadiSpecError::FingerprintMismatch { target, actual });
        }
        Ok(())
    }

    pub fn build_diagnostic_report(&self) -> Result<MadiDiagnosticReport, MadiSpecError> {
        let plan = self.matrix.compute_delay_compensation_plan()?;
        let occupancy = self.matrix.occupancy_summary();
        let primary_health = self.redundancy.health_snapshot(MadiRedundancyRole::Primary);
        let secondary_health = self
            .redundancy
            .health_snapshot(MadiRedundancyRole::Secondary);
        let fingerprint = self.compute_snapshot_fingerprint()?;
        let rejected_conflicts = self.matrix.rejected_conflicts().to_vec();
        let rejected_conflict_count = rejected_conflicts.len();
        let active_redundancy_role = self.redundancy.active_role();
        let redundancy_switch_count = self.redundancy.switch_count();

        let summary_zh = format!(
            "MADI 链路与路由诊断报告：输入通道已占用 {}/{}（空闲 {}），输出通道已占用 {}/{}（空闲 {}），活跃路由 {} 条（广播扇出源 {} 个），被拒路由冲突 {} 次，当前在用{}，主链路状态：{}，备链路状态：{}，累计冗余切换 {} 次，延迟补偿对齐目标 {} 采样点，配置指纹 {}。",
            occupancy.occupied_input_channels,
            occupancy.total_input_channels,
            occupancy.idle_input_channels,
            occupancy.occupied_output_channels,
            occupancy.total_output_channels,
            occupancy.idle_output_channels,
            occupancy.active_route_count,
            occupancy.broadcast_source_count,
            rejected_conflict_count,
            active_redundancy_role.label_zh(),
            primary_health.health_state.label_zh(),
            secondary_health.health_state.label_zh(),
            redundancy_switch_count,
            plan.target_aligned_latency_samples,
            fingerprint.to_hex_string()
        );

        Ok(MadiDiagnosticReport {
            occupancy,
            rejected_conflict_count,
            rejected_conflicts,
            active_redundancy_role,
            redundancy_switch_count,
            primary_health,
            secondary_health,
            target_aligned_latency_samples: plan.target_aligned_latency_samples,
            fingerprint,
            summary_zh,
        })
    }
}

struct Fnv1a64Hasher {
    state: u64,
}

impl Fnv1a64Hasher {
    fn new() -> Self {
        Self {
            state: FNV1A_64_OFFSET_BASIS,
        }
    }

    fn write_bytes(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.state ^= u64::from(byte);
            self.state = self.state.wrapping_mul(FNV1A_64_PRIME);
        }
    }

    fn write_u8(&mut self, value: u8) {
        self.write_bytes(&[value]);
    }

    fn write_u16(&mut self, value: u16) {
        self.write_bytes(&value.to_le_bytes());
    }

    fn write_u32(&mut self, value: u32) {
        self.write_bytes(&value.to_le_bytes());
    }

    fn write_i32(&mut self, value: i32) {
        self.write_bytes(&value.to_le_bytes());
    }

    fn write_u64(&mut self, value: u64) {
        self.write_bytes(&value.to_le_bytes());
    }

    fn finish(self) -> u64 {
        self.state
    }
}

fn format_endpoint_path(path: &[MadiChannelEndpoint]) -> String {
    let mut parts = Vec::with_capacity(path.len());
    for ep in path {
        parts.push(format!("P{}:CH{}", ep.port_id, ep.channel));
    }
    parts.join(" -> ")
}

#[cfg(test)]
mod tests;

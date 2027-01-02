use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

const SPEC_SCHEMA_VERSION: u32 = 1;
const MAX_DANTE_CHANNELS: u16 = 512;
const MAX_AES67_CHANNELS: u16 = 128;
const MIN_GAIN_TRIM_DB: f64 = -24.0;
const MAX_GAIN_TRIM_DB: f64 = 12.0;
const MAX_CLOCK_JITTER_PS: u32 = 1_000;
const MAX_CLOCK_HOPS: u16 = 8;
const MAX_NOMINAL_LATENCY_US: u32 = 20_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DeviceId(u32);

impl DeviceId {
    pub fn new(value: u32) -> Self {
        Self(value)
    }

    pub fn get(self) -> u32 {
        self.0
    }
}

impl fmt::Display for DeviceId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "设备#{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClockDomainId(u32);

impl ClockDomainId {
    pub fn new(value: u32) -> Self {
        Self(value)
    }

    pub fn get(self) -> u32 {
        self.0
    }
}

impl fmt::Display for ClockDomainId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "时钟域#{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PatchRouteId(u64);

impl PatchRouteId {
    pub fn new(value: u64) -> Self {
        Self(value)
    }

    pub fn get(self) -> u64 {
        self.0
    }
}

impl fmt::Display for PatchRouteId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "路由#{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NetworkAudioProtocol {
    DantePrimary,
    DanteRedundant,
    MadiOptical,
    MadiCoaxial,
    Aes67Bridge,
}

impl NetworkAudioProtocol {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::DantePrimary => "Dante主网",
            Self::DanteRedundant => "Dante冗余副网",
            Self::MadiOptical => "MADI光纤",
            Self::MadiCoaxial => "MADI同轴",
            Self::Aes67Bridge => "AES67桥接",
        }
    }

    pub fn is_dante_family(self) -> bool {
        matches!(
            self,
            Self::DantePrimary | Self::DanteRedundant | Self::Aes67Bridge
        )
    }

    pub fn is_madi_family(self) -> bool {
        matches!(self, Self::MadiOptical | Self::MadiCoaxial)
    }

    pub fn supports_multicast(self) -> bool {
        self.is_dante_family()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SampleRateHz {
    Hz44100,
    Hz48000,
    Hz88200,
    Hz96000,
    Hz176400,
    Hz192000,
}

impl SampleRateHz {
    pub fn hz(self) -> u32 {
        match self {
            Self::Hz44100 => 44_100,
            Self::Hz48000 => 48_000,
            Self::Hz88200 => 88_200,
            Self::Hz96000 => 96_000,
            Self::Hz176400 => 176_400,
            Self::Hz192000 => 192_000,
        }
    }

    pub fn smux_divisor(self) -> u16 {
        match self {
            Self::Hz44100 | Self::Hz48000 => 1,
            Self::Hz88200 | Self::Hz96000 => 2,
            Self::Hz176400 | Self::Hz192000 => 4,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Hz44100 => "44.1千赫",
            Self::Hz48000 => "48千赫",
            Self::Hz88200 => "88.2千赫",
            Self::Hz96000 => "96千赫",
            Self::Hz176400 => "176.4千赫",
            Self::Hz192000 => "192千赫",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MadiFrameMode {
    Legacy56,
    Extended64,
}

impl MadiFrameMode {
    pub fn base_channels(self) -> u16 {
        match self {
            Self::Legacy56 => 56,
            Self::Extended64 => 64,
        }
    }

    pub fn max_channels_at(self, sample_rate: SampleRateHz) -> u16 {
        self.base_channels() / sample_rate.smux_divisor()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClockDomainRole {
    GrandMaster,
    BoundaryMaster,
    Follower,
    FreeRun,
}

impl ClockDomainRole {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::GrandMaster => "主时钟",
            Self::BoundaryMaster => "边界主时钟",
            Self::Follower => "从时钟",
            Self::FreeRun => "自由运行",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClockSourceKind {
    PtpV2GrandMaster,
    PtpV1Dante,
    WordClockBnc,
    MadiEmbeddedClock,
    InternalOscillator,
}

impl ClockSourceKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::PtpV2GrandMaster => "PTPv2主时钟",
            Self::PtpV1Dante => "Dante-PTPv1时钟",
            Self::WordClockBnc => "BNC字时钟",
            Self::MadiEmbeddedClock => "MADI内嵌时钟",
            Self::InternalOscillator => "内部晶振",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SignalPolarity {
    Normal,
    Inverted,
}

impl SignalPolarity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Normal => "正相",
            Self::Inverted => "反相",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagnosticEntry {
    pub severity: DiagnosticSeverity,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatchbayDevice {
    pub id: DeviceId,
    pub name: String,
    pub protocol: NetworkAudioProtocol,
    pub sample_rate: SampleRateHz,
    pub madi_frame_mode: Option<MadiFrameMode>,
    pub tx_channels: u16,
    pub rx_channels: u16,
    pub max_tx_flows: u16,
    pub max_rx_flows: u16,
    pub nominal_latency_us: u32,
    pub redundant_capable: bool,
    pub asrc_enabled: bool,
    pub clock_domain: ClockDomainId,
    pub clock_role: ClockDomainRole,
    pub clock_source: ClockSourceKind,
    pub clock_priority: u8,
    pub intrinsic_jitter_ps: u32,
}

impl PatchbayDevice {
    pub fn protocol_channel_limit(&self) -> u16 {
        match self.protocol {
            NetworkAudioProtocol::DantePrimary | NetworkAudioProtocol::DanteRedundant => {
                MAX_DANTE_CHANNELS
            }
            NetworkAudioProtocol::Aes67Bridge => MAX_AES67_CHANNELS,
            NetworkAudioProtocol::MadiOptical | NetworkAudioProtocol::MadiCoaxial => {
                let mode = self.madi_frame_mode.unwrap_or(MadiFrameMode::Extended64);
                mode.max_channels_at(self.sample_rate)
            }
        }
    }

    pub fn validate(&self) -> Result<(), PatchbayMatrixError> {
        if self.name.trim().is_empty() {
            return Err(PatchbayMatrixError::EmptyDeviceName);
        }
        let limit = self.protocol_channel_limit();
        if self.tx_channels > limit {
            return Err(PatchbayMatrixError::InvalidChannelCapacity {
                device_id: self.id,
                protocol: self.protocol.label_zh(),
                requested: self.tx_channels,
                limit,
            });
        }
        if self.rx_channels > limit {
            return Err(PatchbayMatrixError::InvalidChannelCapacity {
                device_id: self.id,
                protocol: self.protocol.label_zh(),
                requested: self.rx_channels,
                limit,
            });
        }
        if self.tx_channels == 0 && self.rx_channels == 0 {
            return Err(PatchbayMatrixError::InvalidChannelCapacity {
                device_id: self.id,
                protocol: self.protocol.label_zh(),
                requested: 0,
                limit,
            });
        }
        if self.nominal_latency_us == 0 || self.nominal_latency_us > MAX_NOMINAL_LATENCY_US {
            return Err(PatchbayMatrixError::InvalidNominalLatency {
                device_id: self.id,
                latency_us: self.nominal_latency_us,
            });
        }
        if self.protocol.is_dante_family() && (self.max_tx_flows == 0 || self.max_rx_flows == 0) {
            return Err(PatchbayMatrixError::InvalidFlowBudget { device_id: self.id });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PatchRoute {
    pub id: PatchRouteId,
    pub source_device: DeviceId,
    pub source_channel: u16,
    pub dest_device: DeviceId,
    pub dest_channel: u16,
    pub gain_trim_db: f64,
    pub polarity: SignalPolarity,
    pub multicast_group: Option<u16>,
    pub redundant_protected: bool,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClockSyncLink {
    pub upstream: DeviceId,
    pub downstream: DeviceId,
    pub link_jitter_ps: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClockNodeStatus {
    pub device_id: DeviceId,
    pub role: ClockDomainRole,
    pub source_kind: ClockSourceKind,
    pub hops_from_master: u16,
    pub cumulative_jitter_ps: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClockHierarchySummary {
    pub domain_id: ClockDomainId,
    pub grand_master: DeviceId,
    pub backup_candidates: Vec<DeviceId>,
    pub nodes: BTreeMap<DeviceId, ClockNodeStatus>,
    pub max_hops: u16,
    pub max_jitter_ps: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceFlowUsage {
    pub device_id: DeviceId,
    pub used_tx_channels: u16,
    pub used_rx_channels: u16,
    pub active_tx_flows: u16,
    pub active_rx_flows: u16,
    pub multicast_groups: BTreeSet<u16>,
    pub max_outbound_latency_us: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelMappingRow {
    pub route_id: PatchRouteId,
    pub source_device: DeviceId,
    pub source_label_zh: String,
    pub source_channel: u16,
    pub dest_device: DeviceId,
    pub dest_label_zh: String,
    pub dest_channel: u16,
    pub sample_rate_label_zh: &'static str,
    pub total_latency_us: u32,
    pub gain_trim_db: f64,
    pub polarity_label_zh: &'static str,
    pub redundant_protected: bool,
    pub multicast_group: Option<u16>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FailoverElectionResult {
    pub domain_id: ClockDomainId,
    pub failed_device: DeviceId,
    pub elected_master: DeviceId,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatrixValidationReport {
    pub schema_version: u32,
    pub device_count: usize,
    pub active_route_count: usize,
    pub clock_hierarchies: BTreeMap<ClockDomainId, ClockHierarchySummary>,
    pub flow_usage: BTreeMap<DeviceId, DeviceFlowUsage>,
    pub diagnostics: Vec<DiagnosticEntry>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PatchbayMatrixError {
    EmptyDeviceName,
    DuplicateDevice {
        device_id: DeviceId,
    },
    DeviceNotFound {
        device_id: DeviceId,
    },
    InvalidChannelCapacity {
        device_id: DeviceId,
        protocol: &'static str,
        requested: u16,
        limit: u16,
    },
    InvalidNominalLatency {
        device_id: DeviceId,
        latency_us: u32,
    },
    InvalidFlowBudget {
        device_id: DeviceId,
    },
    ChannelOutOfRange {
        device_id: DeviceId,
        direction: &'static str,
        channel: u16,
        capacity: u16,
    },
    SelfLoopbackRejected {
        device_id: DeviceId,
        channel: u16,
    },
    RxChannelConflict {
        dest_device: DeviceId,
        dest_channel: u16,
        existing_route: PatchRouteId,
    },
    SampleRateMismatch {
        source_device: DeviceId,
        source_rate: u32,
        dest_device: DeviceId,
        dest_rate: u32,
    },
    ClockDomainMismatch {
        source_device: DeviceId,
        source_domain: ClockDomainId,
        dest_device: DeviceId,
        dest_domain: ClockDomainId,
    },
    RedundancyUnsupported {
        device_id: DeviceId,
    },
    InvalidGainTrimDb {
        value: f64,
    },
    MulticastUnsupportedForProtocol {
        source_device: DeviceId,
        protocol: &'static str,
    },
    DanteFlowBudgetExceeded {
        device_id: DeviceId,
        active_flows: u16,
        max_flows: u16,
    },
    RouteNotFound {
        route_id: PatchRouteId,
    },
    RouteIdOverflow,
    ClockDomainMissingMaster {
        domain_id: ClockDomainId,
    },
    ClockDomainMultipleMasters {
        domain_id: ClockDomainId,
        masters: Vec<DeviceId>,
    },
    ClockSyncCycleDetected {
        domain_id: ClockDomainId,
        path: Vec<DeviceId>,
    },
    ClockNodeUnreachable {
        domain_id: ClockDomainId,
        device_id: DeviceId,
    },
    ClockSyncCrossDomain {
        upstream: DeviceId,
        downstream: DeviceId,
    },
    ClockSyncSelfLoop {
        device_id: DeviceId,
    },
    ClockSyncDuplicateDownstream {
        downstream: DeviceId,
    },
    ClockMasterCannotFollow {
        device_id: DeviceId,
    },
    ClockJitterBudgetExceeded {
        domain_id: ClockDomainId,
        device_id: DeviceId,
        total_jitter_ps: u32,
        limit_ps: u32,
    },
    ClockHopLimitExceeded {
        domain_id: ClockDomainId,
        device_id: DeviceId,
        hops: u16,
        limit: u16,
    },
    NoFailoverMasterAvailable {
        domain_id: ClockDomainId,
    },
}

impl fmt::Display for PatchbayMatrixError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyDeviceName => write!(formatter, "跳线盘设备名称不能为空"),
            Self::DuplicateDevice { device_id } => {
                write!(formatter, "{}已存在，不能重复注册", device_id)
            }
            Self::DeviceNotFound { device_id } => write!(formatter, "未找到{}", device_id),
            Self::InvalidChannelCapacity {
                device_id,
                protocol,
                requested,
                limit,
            } => write!(
                formatter,
                "{}在{}协议下配置的通道数{}超出允许上限{}",
                device_id, protocol, requested, limit
            ),
            Self::InvalidNominalLatency {
                device_id,
                latency_us,
            } => write!(
                formatter,
                "{}的标称传输延迟{}微秒无效，须位于1至{}微秒之间",
                device_id, latency_us, MAX_NOMINAL_LATENCY_US
            ),
            Self::InvalidFlowBudget { device_id } => {
                write!(formatter, "{}的Dante流配额必须大于0", device_id)
            }
            Self::ChannelOutOfRange {
                device_id,
                direction,
                channel,
                capacity,
            } => write!(
                formatter,
                "{}的{}通道{}越界，合法范围为1至{}",
                device_id, direction, channel, capacity
            ),
            Self::SelfLoopbackRejected { device_id, channel } => {
                write!(
                    formatter,
                    "{}的第{}通道禁止直接自环路由",
                    device_id, channel
                )
            }
            Self::RxChannelConflict {
                dest_device,
                dest_channel,
                existing_route,
            } => write!(
                formatter,
                "{}的接收通道{}已被{}占用，禁止多源冲突写入",
                dest_device, dest_channel, existing_route
            ),
            Self::SampleRateMismatch {
                source_device,
                source_rate,
                dest_device,
                dest_rate,
            } => write!(
                formatter,
                "{}({}赫兹)与{}({}赫兹)采样率不一致，无法建立跳线路由",
                source_device, source_rate, dest_device, dest_rate
            ),
            Self::ClockDomainMismatch {
                source_device,
                source_domain,
                dest_device,
                dest_domain,
            } => write!(
                formatter,
                "{}({})与{}({})分属不同时钟域且接收端未启用异步重采样",
                source_device, source_domain, dest_device, dest_domain
            ),
            Self::RedundancyUnsupported { device_id } => {
                write!(
                    formatter,
                    "{}不支持冗余副网保护，无法开启冗余路由",
                    device_id
                )
            }
            Self::InvalidGainTrimDb { value } => write!(
                formatter,
                "通道增益微调{:.2}分贝超出允许范围({:.0}至+{:.0}分贝)",
                value, MIN_GAIN_TRIM_DB, MAX_GAIN_TRIM_DB
            ),
            Self::MulticastUnsupportedForProtocol {
                source_device,
                protocol,
            } => write!(
                formatter,
                "{}使用的{}协议不支持多播流分组",
                source_device, protocol
            ),
            Self::DanteFlowBudgetExceeded {
                device_id,
                active_flows,
                max_flows,
            } => write!(
                formatter,
                "{}的活跃网络音频流数{}超出设备上限{}",
                device_id, active_flows, max_flows
            ),
            Self::RouteNotFound { route_id } => write!(formatter, "未找到{}", route_id),
            Self::RouteIdOverflow => write!(formatter, "跳线路由编号已达上限，无法继续分配"),
            Self::ClockDomainMissingMaster { domain_id } => {
                write!(formatter, "{}缺少主时钟源节点", domain_id)
            }
            Self::ClockDomainMultipleMasters { domain_id, masters } => write!(
                formatter,
                "{}存在多个主时钟冲突，冲突节点数：{}",
                domain_id,
                masters.len()
            ),
            Self::ClockSyncCycleDetected { domain_id, path } => write!(
                formatter,
                "{}检测到时钟主从同步闭环，环路节点数：{}",
                domain_id,
                path.len()
            ),
            Self::ClockNodeUnreachable {
                domain_id,
                device_id,
            } => write!(
                formatter,
                "{}中的{}未锁定至主时钟同步树",
                domain_id, device_id
            ),
            Self::ClockSyncCrossDomain {
                upstream,
                downstream,
            } => write!(
                formatter,
                "时钟同步链{}至{}跨越不同时钟域，已拒绝建立",
                upstream, downstream
            ),
            Self::ClockSyncSelfLoop { device_id } => {
                write!(formatter, "{}不能将自身设为上游时钟源", device_id)
            }
            Self::ClockSyncDuplicateDownstream { downstream } => {
                write!(
                    formatter,
                    "{}已存在上游时钟同步源，禁止重复锁定",
                    downstream
                )
            }
            Self::ClockMasterCannotFollow { device_id } => {
                write!(
                    formatter,
                    "主时钟{}不能作为下游节点跟随其他时钟源",
                    device_id
                )
            }
            Self::ClockJitterBudgetExceeded {
                domain_id,
                device_id,
                total_jitter_ps,
                limit_ps,
            } => write!(
                formatter,
                "{}中{}的累计时钟抖动{}皮秒超出规范上限{}皮秒",
                domain_id, device_id, total_jitter_ps, limit_ps
            ),
            Self::ClockHopLimitExceeded {
                domain_id,
                device_id,
                hops,
                limit,
            } => write!(
                formatter,
                "{}中{}的时钟级联跳数{}超出规范上限{}",
                domain_id, device_id, hops, limit
            ),
            Self::NoFailoverMasterAvailable { domain_id } => {
                write!(
                    formatter,
                    "{}在主时钟失效后无可接管的候补主时钟节点",
                    domain_id
                )
            }
        }
    }
}

impl Error for PatchbayMatrixError {}

#[derive(Debug, Clone, PartialEq)]
pub struct PatchbayMatrixSpec {
    devices: BTreeMap<DeviceId, PatchbayDevice>,
    routes: BTreeMap<PatchRouteId, PatchRoute>,
    clock_links: BTreeMap<DeviceId, ClockSyncLink>,
    next_route_id: u64,
}

impl Default for PatchbayMatrixSpec {
    fn default() -> Self {
        Self::new()
    }
}

impl PatchbayMatrixSpec {
    pub fn new() -> Self {
        Self {
            devices: BTreeMap::new(),
            routes: BTreeMap::new(),
            clock_links: BTreeMap::new(),
            next_route_id: 1,
        }
    }

    pub fn schema_version() -> u32 {
        SPEC_SCHEMA_VERSION
    }

    pub fn register_device(&mut self, device: PatchbayDevice) -> Result<(), PatchbayMatrixError> {
        device.validate()?;
        if self.devices.contains_key(&device.id) {
            return Err(PatchbayMatrixError::DuplicateDevice {
                device_id: device.id,
            });
        }
        self.devices.insert(device.id, device);
        Ok(())
    }

    pub fn device(&self, device_id: DeviceId) -> Option<&PatchbayDevice> {
        self.devices.get(&device_id)
    }

    pub fn route(&self, route_id: PatchRouteId) -> Option<&PatchRoute> {
        self.routes.get(&route_id)
    }

    pub fn add_clock_sync_link(
        &mut self,
        upstream: DeviceId,
        downstream: DeviceId,
        link_jitter_ps: u32,
    ) -> Result<(), PatchbayMatrixError> {
        if upstream == downstream {
            return Err(PatchbayMatrixError::ClockSyncSelfLoop {
                device_id: upstream,
            });
        }
        let up_dev = self
            .devices
            .get(&upstream)
            .ok_or(PatchbayMatrixError::DeviceNotFound {
                device_id: upstream,
            })?;
        let down_dev =
            self.devices
                .get(&downstream)
                .ok_or(PatchbayMatrixError::DeviceNotFound {
                    device_id: downstream,
                })?;
        if up_dev.clock_domain != down_dev.clock_domain {
            return Err(PatchbayMatrixError::ClockSyncCrossDomain {
                upstream,
                downstream,
            });
        }
        if down_dev.clock_role == ClockDomainRole::GrandMaster {
            return Err(PatchbayMatrixError::ClockMasterCannotFollow {
                device_id: downstream,
            });
        }
        if self.clock_links.contains_key(&downstream) {
            return Err(PatchbayMatrixError::ClockSyncDuplicateDownstream { downstream });
        }
        let mut cursor = upstream;
        let mut path = vec![downstream, upstream];
        let mut visited = BTreeSet::new();
        visited.insert(downstream);
        visited.insert(upstream);
        while let Some(parent_link) = self.clock_links.get(&cursor) {
            let next_node = parent_link.upstream;
            path.push(next_node);
            if next_node == downstream || !visited.insert(next_node) {
                return Err(PatchbayMatrixError::ClockSyncCycleDetected {
                    domain_id: up_dev.clock_domain,
                    path,
                });
            }
            cursor = next_node;
        }
        self.clock_links.insert(
            downstream,
            ClockSyncLink {
                upstream,
                downstream,
                link_jitter_ps,
            },
        );
        Ok(())
    }

    pub fn add_patch_route(
        &mut self,
        source_device: DeviceId,
        source_channel: u16,
        dest_device: DeviceId,
        dest_channel: u16,
        gain_trim_db: f64,
        polarity: SignalPolarity,
        multicast_group: Option<u16>,
        redundant_protected: bool,
        enabled: bool,
    ) -> Result<PatchRouteId, PatchbayMatrixError> {
        let route_id = PatchRouteId::new(self.next_route_id);
        let next_id = self
            .next_route_id
            .checked_add(1)
            .ok_or(PatchbayMatrixError::RouteIdOverflow)?;

        let candidate = PatchRoute {
            id: route_id,
            source_device,
            source_channel,
            dest_device,
            dest_channel,
            gain_trim_db: normalize_zero(gain_trim_db),
            polarity,
            multicast_group,
            redundant_protected,
            enabled,
        };
        self.validate_route_candidate(&candidate, None)?;

        self.routes.insert(route_id, candidate);
        self.next_route_id = next_id;

        if enabled && let Err(err) = self.check_all_flow_budgets() {
            self.routes.remove(&route_id);
            return Err(err);
        }

        Ok(route_id)
    }

    pub fn set_route_enabled(
        &mut self,
        route_id: PatchRouteId,
        enabled: bool,
    ) -> Result<(), PatchbayMatrixError> {
        let existing = self
            .routes
            .get(&route_id)
            .cloned()
            .ok_or(PatchbayMatrixError::RouteNotFound { route_id })?;
        if existing.enabled == enabled {
            return Ok(());
        }
        let mut updated = existing.clone();
        updated.enabled = enabled;
        if enabled {
            self.validate_route_candidate(&updated, Some(route_id))?;
        }
        self.routes.insert(route_id, updated);
        if enabled && let Err(err) = self.check_all_flow_budgets() {
            self.routes.insert(route_id, existing);
            return Err(err);
        }
        Ok(())
    }

    pub fn build_clock_hierarchy(
        &self,
        domain_id: ClockDomainId,
    ) -> Result<ClockHierarchySummary, PatchbayMatrixError> {
        let domain_devices: BTreeMap<DeviceId, &PatchbayDevice> = self
            .devices
            .iter()
            .filter(|(_, dev)| dev.clock_domain == domain_id)
            .map(|(id, dev)| (*id, dev))
            .collect();

        let masters: Vec<DeviceId> = domain_devices
            .iter()
            .filter_map(|(id, dev)| {
                if dev.clock_role == ClockDomainRole::GrandMaster {
                    Some(*id)
                } else {
                    None
                }
            })
            .collect();

        if masters.is_empty() {
            return Err(PatchbayMatrixError::ClockDomainMissingMaster { domain_id });
        }
        if masters.len() > 1 {
            return Err(PatchbayMatrixError::ClockDomainMultipleMasters { domain_id, masters });
        }
        let grand_master = masters[0];

        let mut nodes = BTreeMap::new();
        let mut max_hops: u16 = 0;
        let mut max_jitter_ps: u32 = 0;

        for (device_id, device) in &domain_devices {
            if *device_id == grand_master {
                let jitter = device.intrinsic_jitter_ps;
                if jitter > MAX_CLOCK_JITTER_PS {
                    return Err(PatchbayMatrixError::ClockJitterBudgetExceeded {
                        domain_id,
                        device_id: *device_id,
                        total_jitter_ps: jitter,
                        limit_ps: MAX_CLOCK_JITTER_PS,
                    });
                }
                max_jitter_ps = max_jitter_ps.max(jitter);
                nodes.insert(
                    *device_id,
                    ClockNodeStatus {
                        device_id: *device_id,
                        role: device.clock_role,
                        source_kind: device.clock_source,
                        hops_from_master: 0,
                        cumulative_jitter_ps: jitter,
                    },
                );
                continue;
            }

            if device.clock_role == ClockDomainRole::FreeRun {
                nodes.insert(
                    *device_id,
                    ClockNodeStatus {
                        device_id: *device_id,
                        role: device.clock_role,
                        source_kind: device.clock_source,
                        hops_from_master: 0,
                        cumulative_jitter_ps: device.intrinsic_jitter_ps,
                    },
                );
                continue;
            }

            let mut cursor = *device_id;
            let mut hops: u16 = 0;
            let mut jitter_sum = device.intrinsic_jitter_ps;
            let mut visited = BTreeSet::new();
            let mut trace = vec![cursor];
            visited.insert(cursor);

            while cursor != grand_master {
                let link = self.clock_links.get(&cursor).ok_or(
                    PatchbayMatrixError::ClockNodeUnreachable {
                        domain_id,
                        device_id: *device_id,
                    },
                )?;
                let parent = link.upstream;
                trace.push(parent);
                if !visited.insert(parent) {
                    return Err(PatchbayMatrixError::ClockSyncCycleDetected {
                        domain_id,
                        path: trace,
                    });
                }
                hops = hops.saturating_add(1);
                jitter_sum = jitter_sum.saturating_add(link.link_jitter_ps);
                if let Some(parent_dev) = domain_devices.get(&parent) {
                    jitter_sum = jitter_sum.saturating_add(parent_dev.intrinsic_jitter_ps);
                }
                cursor = parent;
            }

            if hops > MAX_CLOCK_HOPS {
                return Err(PatchbayMatrixError::ClockHopLimitExceeded {
                    domain_id,
                    device_id: *device_id,
                    hops,
                    limit: MAX_CLOCK_HOPS,
                });
            }
            if jitter_sum > MAX_CLOCK_JITTER_PS {
                return Err(PatchbayMatrixError::ClockJitterBudgetExceeded {
                    domain_id,
                    device_id: *device_id,
                    total_jitter_ps: jitter_sum,
                    limit_ps: MAX_CLOCK_JITTER_PS,
                });
            }

            max_hops = max_hops.max(hops);
            max_jitter_ps = max_jitter_ps.max(jitter_sum);
            nodes.insert(
                *device_id,
                ClockNodeStatus {
                    device_id: *device_id,
                    role: device.clock_role,
                    source_kind: device.clock_source,
                    hops_from_master: hops,
                    cumulative_jitter_ps: jitter_sum,
                },
            );
        }

        let mut backup_pool: Vec<(u8, DeviceId)> = domain_devices
            .iter()
            .filter_map(|(id, dev)| {
                if *id != grand_master && dev.clock_role != ClockDomainRole::FreeRun {
                    Some((dev.clock_priority, *id))
                } else {
                    None
                }
            })
            .collect();
        backup_pool.sort();
        let backup_candidates = backup_pool.into_iter().map(|(_, id)| id).collect();

        Ok(ClockHierarchySummary {
            domain_id,
            grand_master,
            backup_candidates,
            nodes,
            max_hops,
            max_jitter_ps,
        })
    }

    pub fn evaluate_failover_master(
        &self,
        domain_id: ClockDomainId,
        failed_device: DeviceId,
    ) -> Result<FailoverElectionResult, PatchbayMatrixError> {
        let mut candidates: Vec<(u8, DeviceId)> = self
            .devices
            .iter()
            .filter_map(|(id, dev)| {
                if dev.clock_domain == domain_id
                    && *id != failed_device
                    && dev.clock_role != ClockDomainRole::FreeRun
                {
                    Some((dev.clock_priority, *id))
                } else {
                    None
                }
            })
            .collect();
        candidates.sort();
        let Some((priority, elected_master)) = candidates.first().copied() else {
            return Err(PatchbayMatrixError::NoFailoverMasterAvailable { domain_id });
        };
        let summary_zh = format!(
            "{}中{}离线，按优先级{}自动选举{}接管主时钟",
            domain_id, failed_device, priority, elected_master
        );
        Ok(FailoverElectionResult {
            domain_id,
            failed_device,
            elected_master,
            summary_zh,
        })
    }

    pub fn compute_device_flow_usage(&self) -> BTreeMap<DeviceId, DeviceFlowUsage> {
        let mut tx_channels_map: BTreeMap<DeviceId, BTreeSet<u16>> = BTreeMap::new();
        let mut rx_channels_map: BTreeMap<DeviceId, BTreeSet<u16>> = BTreeMap::new();
        let mut tx_unicast_targets: BTreeMap<DeviceId, BTreeSet<DeviceId>> = BTreeMap::new();
        let mut rx_unicast_sources: BTreeMap<DeviceId, BTreeSet<DeviceId>> = BTreeMap::new();
        let mut tx_multicast_groups: BTreeMap<DeviceId, BTreeSet<u16>> = BTreeMap::new();
        let mut rx_multicast_groups: BTreeMap<DeviceId, BTreeSet<u16>> = BTreeMap::new();
        let mut max_latency_map: BTreeMap<DeviceId, u32> = BTreeMap::new();

        for id in self.devices.keys() {
            tx_channels_map.insert(*id, BTreeSet::new());
            rx_channels_map.insert(*id, BTreeSet::new());
            tx_unicast_targets.insert(*id, BTreeSet::new());
            rx_unicast_sources.insert(*id, BTreeSet::new());
            tx_multicast_groups.insert(*id, BTreeSet::new());
            rx_multicast_groups.insert(*id, BTreeSet::new());
            max_latency_map.insert(*id, 0);
        }

        for route in self.routes.values() {
            if !route.enabled {
                continue;
            }
            if let Some(set) = tx_channels_map.get_mut(&route.source_device) {
                set.insert(route.source_channel);
            }
            if let Some(set) = rx_channels_map.get_mut(&route.dest_device) {
                set.insert(route.dest_channel);
            }
            match route.multicast_group {
                Some(group_id) => {
                    if let Some(set) = tx_multicast_groups.get_mut(&route.source_device) {
                        set.insert(group_id);
                    }
                    if let Some(set) = rx_multicast_groups.get_mut(&route.dest_device) {
                        set.insert(group_id);
                    }
                }
                None => {
                    if let Some(set) = tx_unicast_targets.get_mut(&route.source_device) {
                        set.insert(route.dest_device);
                    }
                    if let Some(set) = rx_unicast_sources.get_mut(&route.dest_device) {
                        set.insert(route.source_device);
                    }
                }
            }
            if let (Some(src), Some(dst)) = (
                self.devices.get(&route.source_device),
                self.devices.get(&route.dest_device),
            ) {
                let path_latency = src
                    .nominal_latency_us
                    .saturating_add(dst.nominal_latency_us);
                if let Some(entry) = max_latency_map.get_mut(&route.source_device)
                    && path_latency > *entry
                {
                    *entry = path_latency;
                }
            }
        }

        let mut usage = BTreeMap::new();
        for device_id in self.devices.keys() {
            let used_tx_channels = tx_channels_map.get(device_id).map_or(0, |s| s.len() as u16);
            let used_rx_channels = rx_channels_map.get(device_id).map_or(0, |s| s.len() as u16);
            let tx_uni = tx_unicast_targets
                .get(device_id)
                .map_or(0, |s| s.len() as u16);
            let rx_uni = rx_unicast_sources
                .get(device_id)
                .map_or(0, |s| s.len() as u16);
            let tx_mcast = tx_multicast_groups
                .get(device_id)
                .cloned()
                .unwrap_or_default();
            let rx_mcast_count = rx_multicast_groups
                .get(device_id)
                .map_or(0, |s| s.len() as u16);
            let active_tx_flows = tx_uni.saturating_add(tx_mcast.len() as u16);
            let active_rx_flows = rx_uni.saturating_add(rx_mcast_count);
            let max_outbound_latency_us = max_latency_map.get(device_id).copied().unwrap_or(0);

            usage.insert(
                *device_id,
                DeviceFlowUsage {
                    device_id: *device_id,
                    used_tx_channels,
                    used_rx_channels,
                    active_tx_flows,
                    active_rx_flows,
                    multicast_groups: tx_mcast,
                    max_outbound_latency_us,
                },
            );
        }
        usage
    }

    pub fn validate_matrix(&self) -> Result<MatrixValidationReport, PatchbayMatrixError> {
        for device in self.devices.values() {
            device.validate()?;
        }

        let mut domains = BTreeSet::new();
        for device in self.devices.values() {
            domains.insert(device.clock_domain);
        }

        let mut clock_hierarchies = BTreeMap::new();
        for domain_id in domains {
            let summary = self.build_clock_hierarchy(domain_id)?;
            clock_hierarchies.insert(domain_id, summary);
        }

        for route in self.routes.values() {
            if route.enabled {
                self.validate_route_candidate(route, Some(route.id))?;
            }
        }

        self.check_all_flow_budgets()?;
        let flow_usage = self.compute_device_flow_usage();

        let mut diagnostics = Vec::new();
        let active_route_count = self.routes.values().filter(|r| r.enabled).count();

        for (domain_id, summary) in &clock_hierarchies {
            if summary.backup_candidates.is_empty() {
                diagnostics.push(DiagnosticEntry {
                    severity: DiagnosticSeverity::Warning,
                    message_zh: format!(
                        "{}缺少候补主时钟节点，建议至少配置1台冗余主时钟",
                        domain_id
                    ),
                });
            } else {
                diagnostics.push(DiagnosticEntry {
                    severity: DiagnosticSeverity::Info,
                    message_zh: format!(
                        "{}时钟树已锁定，主时钟{}，最大级联{}跳，最大抖动{}皮秒",
                        domain_id, summary.grand_master, summary.max_hops, summary.max_jitter_ps
                    ),
                });
            }
        }

        for route in self.routes.values() {
            if !route.enabled {
                continue;
            }
            if let (Some(src), Some(dst)) = (
                self.devices.get(&route.source_device),
                self.devices.get(&route.dest_device),
            ) && src.clock_domain != dst.clock_domain
                && dst.asrc_enabled
            {
                diagnostics.push(DiagnosticEntry {
                    severity: DiagnosticSeverity::Warning,
                    message_zh: format!(
                        "{}通过接收端{}的异步重采样跨越不同时钟域，将引入额外缓冲延迟",
                        route.id, dst.id
                    ),
                });
            }
        }

        Ok(MatrixValidationReport {
            schema_version: SPEC_SCHEMA_VERSION,
            device_count: self.devices.len(),
            active_route_count,
            clock_hierarchies,
            flow_usage,
            diagnostics,
        })
    }

    pub fn export_patch_sheet(&self) -> Vec<ChannelMappingRow> {
        let mut rows = Vec::new();
        for route in self.routes.values() {
            if !route.enabled {
                continue;
            }
            let (Some(src), Some(dst)) = (
                self.devices.get(&route.source_device),
                self.devices.get(&route.dest_device),
            ) else {
                continue;
            };
            rows.push(ChannelMappingRow {
                route_id: route.id,
                source_device: route.source_device,
                source_label_zh: format!("{}[{}]", src.name.trim(), src.protocol.label_zh()),
                source_channel: route.source_channel,
                dest_device: route.dest_device,
                dest_label_zh: format!("{}[{}]", dst.name.trim(), dst.protocol.label_zh()),
                dest_channel: route.dest_channel,
                sample_rate_label_zh: src.sample_rate.label_zh(),
                total_latency_us: src
                    .nominal_latency_us
                    .saturating_add(dst.nominal_latency_us),
                gain_trim_db: route.gain_trim_db,
                polarity_label_zh: route.polarity.label_zh(),
                redundant_protected: route.redundant_protected,
                multicast_group: route.multicast_group,
            });
        }
        rows.sort_by(|a, b| {
            (
                a.dest_device,
                a.dest_channel,
                a.source_device,
                a.source_channel,
            )
                .cmp(&(
                    b.dest_device,
                    b.dest_channel,
                    b.source_device,
                    b.source_channel,
                ))
        });
        rows
    }

    pub fn deterministic_digest_fnv1a64(&self) -> u64 {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&SPEC_SCHEMA_VERSION.to_le_bytes());
        for (id, dev) in &self.devices {
            bytes.extend_from_slice(&id.get().to_le_bytes());
            bytes.extend_from_slice(dev.name.trim().as_bytes());
            bytes.push(0);
            bytes.push(dev.protocol as u8);
            bytes.extend_from_slice(&dev.sample_rate.hz().to_le_bytes());
            bytes.extend_from_slice(&dev.tx_channels.to_le_bytes());
            bytes.extend_from_slice(&dev.rx_channels.to_le_bytes());
            bytes.extend_from_slice(&dev.clock_domain.get().to_le_bytes());
            bytes.push(dev.clock_role as u8);
            bytes.push(dev.clock_source as u8);
            bytes.push(dev.clock_priority);
            bytes.extend_from_slice(&dev.intrinsic_jitter_ps.to_le_bytes());
        }
        for (downstream, link) in &self.clock_links {
            bytes.extend_from_slice(&downstream.get().to_le_bytes());
            bytes.extend_from_slice(&link.upstream.get().to_le_bytes());
            bytes.extend_from_slice(&link.link_jitter_ps.to_le_bytes());
        }
        let mut canonical_routes: Vec<&PatchRoute> = self.routes.values().collect();
        canonical_routes.sort_by_key(|r| {
            (
                r.dest_device,
                r.dest_channel,
                r.source_device,
                r.source_channel,
                r.enabled,
            )
        });
        for route in canonical_routes {
            bytes.extend_from_slice(&route.source_device.get().to_le_bytes());
            bytes.extend_from_slice(&route.source_channel.to_le_bytes());
            bytes.extend_from_slice(&route.dest_device.get().to_le_bytes());
            bytes.extend_from_slice(&route.dest_channel.to_le_bytes());
            bytes.extend_from_slice(&normalize_zero(route.gain_trim_db).to_bits().to_le_bytes());
            bytes.push(route.polarity as u8);
            bytes.push(u8::from(route.redundant_protected));
            bytes.push(u8::from(route.enabled));
            if let Some(group) = route.multicast_group {
                bytes.push(1);
                bytes.extend_from_slice(&group.to_le_bytes());
            } else {
                bytes.push(0);
            }
        }
        fnv1a_64(&bytes)
    }

    fn validate_route_candidate(
        &self,
        route: &PatchRoute,
        ignore_route_id: Option<PatchRouteId>,
    ) -> Result<(), PatchbayMatrixError> {
        let src =
            self.devices
                .get(&route.source_device)
                .ok_or(PatchbayMatrixError::DeviceNotFound {
                    device_id: route.source_device,
                })?;
        let dst =
            self.devices
                .get(&route.dest_device)
                .ok_or(PatchbayMatrixError::DeviceNotFound {
                    device_id: route.dest_device,
                })?;

        if route.source_channel == 0 || route.source_channel > src.tx_channels {
            return Err(PatchbayMatrixError::ChannelOutOfRange {
                device_id: src.id,
                direction: "发送",
                channel: route.source_channel,
                capacity: src.tx_channels,
            });
        }
        if route.dest_channel == 0 || route.dest_channel > dst.rx_channels {
            return Err(PatchbayMatrixError::ChannelOutOfRange {
                device_id: dst.id,
                direction: "接收",
                channel: route.dest_channel,
                capacity: dst.rx_channels,
            });
        }
        if route.source_device == route.dest_device && route.source_channel == route.dest_channel {
            return Err(PatchbayMatrixError::SelfLoopbackRejected {
                device_id: route.source_device,
                channel: route.source_channel,
            });
        }
        if !route.gain_trim_db.is_finite()
            || !(MIN_GAIN_TRIM_DB..=MAX_GAIN_TRIM_DB).contains(&route.gain_trim_db)
        {
            return Err(PatchbayMatrixError::InvalidGainTrimDb {
                value: route.gain_trim_db,
            });
        }
        if src.sample_rate != dst.sample_rate {
            return Err(PatchbayMatrixError::SampleRateMismatch {
                source_device: src.id,
                source_rate: src.sample_rate.hz(),
                dest_device: dst.id,
                dest_rate: dst.sample_rate.hz(),
            });
        }
        if src.clock_domain != dst.clock_domain && !dst.asrc_enabled {
            return Err(PatchbayMatrixError::ClockDomainMismatch {
                source_device: src.id,
                source_domain: src.clock_domain,
                dest_device: dst.id,
                dest_domain: dst.clock_domain,
            });
        }
        if route.redundant_protected {
            if !src.redundant_capable {
                return Err(PatchbayMatrixError::RedundancyUnsupported { device_id: src.id });
            }
            if !dst.redundant_capable {
                return Err(PatchbayMatrixError::RedundancyUnsupported { device_id: dst.id });
            }
        }
        if route.multicast_group.is_some() && !src.protocol.supports_multicast() {
            return Err(PatchbayMatrixError::MulticastUnsupportedForProtocol {
                source_device: src.id,
                protocol: src.protocol.label_zh(),
            });
        }
        if route.enabled {
            for existing in self.routes.values() {
                if !existing.enabled || Some(existing.id) == ignore_route_id {
                    continue;
                }
                if existing.dest_device == route.dest_device
                    && existing.dest_channel == route.dest_channel
                {
                    return Err(PatchbayMatrixError::RxChannelConflict {
                        dest_device: route.dest_device,
                        dest_channel: route.dest_channel,
                        existing_route: existing.id,
                    });
                }
            }
        }
        Ok(())
    }

    fn check_all_flow_budgets(&self) -> Result<(), PatchbayMatrixError> {
        let usage = self.compute_device_flow_usage();
        for (device_id, device) in &self.devices {
            if !device.protocol.is_dante_family() {
                continue;
            }
            if let Some(stat) = usage.get(device_id) {
                if stat.active_tx_flows > device.max_tx_flows {
                    return Err(PatchbayMatrixError::DanteFlowBudgetExceeded {
                        device_id: *device_id,
                        active_flows: stat.active_tx_flows,
                        max_flows: device.max_tx_flows,
                    });
                }
                if stat.active_rx_flows > device.max_rx_flows {
                    return Err(PatchbayMatrixError::DanteFlowBudgetExceeded {
                        device_id: *device_id,
                        active_flows: stat.active_rx_flows,
                        max_flows: device.max_rx_flows,
                    });
                }
            }
        }
        Ok(())
    }
}

fn normalize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    const OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0100_0000_01b3;
    let mut hash = OFFSET_BASIS;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(PRIME);
    }
    hash
}

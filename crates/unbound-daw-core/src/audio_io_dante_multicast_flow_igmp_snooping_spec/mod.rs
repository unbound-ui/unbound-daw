use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DANTE_MCAST_OCTET_0: u8 = 239;
const DANTE_MCAST_OCTET_1: u8 = 69;
const MAX_DANTE_CHANNELS_PER_FLOW: u16 = 8;
const DEFAULT_WIRE_OVERHEAD_BYTES: u32 = 46;
const DEFAULT_QUERY_INTERVAL_MS: u64 = 125_000;
const DEFAULT_QUERY_RESPONSE_INTERVAL_MS: u64 = 10_000;
const DEFAULT_ROBUSTNESS_VARIABLE: u32 = 2;
const DEFAULT_LAST_MEMBER_QUERY_INTERVAL_MS: u64 = 1_000;
const DEFAULT_MAX_AUDIT_RECORDS: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DanteMulticastError {
    InvalidSampleRate(u32),
    InvalidBitDepth(u8),
    InvalidSamplesPerPacket(u32),
    InvalidMaxChannelsPerFlow(u16),
    InvalidMulticastAddress([u8; 4]),
    MulticastAddressPoolExhausted,
    EmptyDeviceId,
    EmptyChannelLabel,
    DuplicateChannel { device_id: String, channel_id: u16 },
    InvalidThresholdOrder { promote: usize, demote: usize },
    InvalidRobustnessVariable(u32),
    InvalidQueryTiming,
    ArithmeticOverflow,
    InvalidIpv4Address([u8; 4]),
    DuplicateRouterPort(u16),
    InvalidMaxAuditRecords,
}

impl fmt::Display for DanteMulticastError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate(sr) => write!(f, "不支持的采样率：{sr} Hz"),
            Self::InvalidBitDepth(bits) => write!(f, "不支持的位深：{bits} bit"),
            Self::InvalidSamplesPerPacket(n) => {
                write!(f, "每包采样数无效：{n}，必须在 4 到 64 之间")
            }
            Self::InvalidMaxChannelsPerFlow(ch) => {
                write!(f, "单条组播流最大通道数无效：{ch}，必须在 1 到 8 之间")
            }
            Self::InvalidMulticastAddress(octets) => write!(
                f,
                "非法 Dante 组播地址：{}.{}.{}.{}，必须位于 239.69.0.0/16 网段",
                octets[0], octets[1], octets[2], octets[3]
            ),
            Self::MulticastAddressPoolExhausted => {
                write!(f, "Dante 组播地址池 239.69.0.0/16 已耗尽")
            }
            Self::EmptyDeviceId => write!(f, "设备标识不能为空"),
            Self::EmptyChannelLabel => write!(f, "通道标签不能为空"),
            Self::DuplicateChannel {
                device_id,
                channel_id,
            } => write!(f, "设备 {device_id} 存在重复通道编号：{channel_id}"),
            Self::InvalidThresholdOrder { promote, demote } => write!(
                f,
                "切流阈值顺序无效：升组播阈值 {promote} 必须大于降单播阈值 {demote}"
            ),
            Self::InvalidRobustnessVariable(rv) => {
                write!(f, "IGMPv2 健壮性变量无效：{rv}，必须至少为 1")
            }
            Self::InvalidQueryTiming => {
                write!(f, "IGMPv2 查询时间参数无效，查询间隔必须大于响应间隔")
            }
            Self::ArithmeticOverflow => write!(f, "带宽或时间戳计算发生整数溢出"),
            Self::InvalidIpv4Address(octets) => write!(
                f,
                "非法单播 IPv4 地址：{}.{}.{}.{}",
                octets[0], octets[1], octets[2], octets[3]
            ),
            Self::DuplicateRouterPort(port) => write!(f, "路由器端口 {port} 已注册"),
            Self::InvalidMaxAuditRecords => write!(f, "审计记录容量上限必须大于 0"),
        }
    }
}

impl Error for DanteMulticastError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FlowId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChannelId(pub u16);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PortId(pub u16);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MulticastIpAddr {
    octets: [u8; 4],
}

impl MulticastIpAddr {
    pub fn from_dante_octets(octets: [u8; 4]) -> Result<Self, DanteMulticastError> {
        if octets[0] != DANTE_MCAST_OCTET_0 || octets[1] != DANTE_MCAST_OCTET_1 {
            return Err(DanteMulticastError::InvalidMulticastAddress(octets));
        }
        if octets[2] == 0 && octets[3] == 0 {
            return Err(DanteMulticastError::InvalidMulticastAddress(octets));
        }
        Ok(Self { octets })
    }

    pub fn octets(self) -> [u8; 4] {
        self.octets
    }

    pub fn next_dante(self) -> Result<Self, DanteMulticastError> {
        let host = u16::from_be_bytes([self.octets[2], self.octets[3]]);
        let next_host = host
            .checked_add(1)
            .ok_or(DanteMulticastError::MulticastAddressPoolExhausted)?;
        let bytes = next_host.to_be_bytes();
        Self::from_dante_octets([DANTE_MCAST_OCTET_0, DANTE_MCAST_OCTET_1, bytes[0], bytes[1]])
    }
}

impl fmt::Display for MulticastIpAddr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}.{}.{}.{}",
            self.octets[0], self.octets[1], self.octets[2], self.octets[3]
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SampleRateHz {
    Hz44100,
    Hz48000,
    Hz88200,
    Hz96000,
    Hz176400,
    Hz192000,
}

impl SampleRateHz {
    pub fn from_u32(value: u32) -> Result<Self, DanteMulticastError> {
        match value {
            44_100 => Ok(Self::Hz44100),
            48_000 => Ok(Self::Hz48000),
            88_200 => Ok(Self::Hz88200),
            96_000 => Ok(Self::Hz96000),
            176_400 => Ok(Self::Hz176400),
            192_000 => Ok(Self::Hz192000),
            other => Err(DanteMulticastError::InvalidSampleRate(other)),
        }
    }

    pub fn as_u32(self) -> u32 {
        match self {
            Self::Hz44100 => 44_100,
            Self::Hz48000 => 48_000,
            Self::Hz88200 => 88_200,
            Self::Hz96000 => 96_000,
            Self::Hz176400 => 176_400,
            Self::Hz192000 => 192_000,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BitDepth {
    Bits16,
    Bits24,
    Bits32,
}

impl BitDepth {
    pub fn from_u8(value: u8) -> Result<Self, DanteMulticastError> {
        match value {
            16 => Ok(Self::Bits16),
            24 => Ok(Self::Bits24),
            32 => Ok(Self::Bits32),
            other => Err(DanteMulticastError::InvalidBitDepth(other)),
        }
    }

    pub fn bytes_per_sample(self) -> u32 {
        match self {
            Self::Bits16 => 2,
            Self::Bits24 => 3,
            Self::Bits32 => 4,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlowPacketConfig {
    pub sample_rate: SampleRateHz,
    pub bit_depth: BitDepth,
    pub samples_per_packet: u32,
    pub max_channels_per_flow: u16,
    pub wire_overhead_bytes: u32,
}

impl FlowPacketConfig {
    pub fn new(
        sample_rate: SampleRateHz,
        bit_depth: BitDepth,
        samples_per_packet: u32,
        max_channels_per_flow: u16,
        wire_overhead_bytes: u32,
    ) -> Result<Self, DanteMulticastError> {
        if !(4..=64).contains(&samples_per_packet) {
            return Err(DanteMulticastError::InvalidSamplesPerPacket(
                samples_per_packet,
            ));
        }
        if max_channels_per_flow == 0 || max_channels_per_flow > MAX_DANTE_CHANNELS_PER_FLOW {
            return Err(DanteMulticastError::InvalidMaxChannelsPerFlow(
                max_channels_per_flow,
            ));
        }
        Ok(Self {
            sample_rate,
            bit_depth,
            samples_per_packet,
            max_channels_per_flow,
            wire_overhead_bytes,
        })
    }

    pub fn standard_48k_24bit() -> Self {
        Self {
            sample_rate: SampleRateHz::Hz48000,
            bit_depth: BitDepth::Bits24,
            samples_per_packet: 16,
            max_channels_per_flow: MAX_DANTE_CHANNELS_PER_FLOW,
            wire_overhead_bytes: DEFAULT_WIRE_OVERHEAD_BYTES,
        }
    }

    pub fn payload_bytes_per_packet(&self, channel_count: u16) -> Result<u32, DanteMulticastError> {
        self.bit_depth
            .bytes_per_sample()
            .checked_mul(self.samples_per_packet)
            .and_then(|v| v.checked_mul(u32::from(channel_count)))
            .ok_or(DanteMulticastError::ArithmeticOverflow)
    }

    pub fn wire_bytes_per_packet(&self, channel_count: u16) -> Result<u32, DanteMulticastError> {
        let payload = self.payload_bytes_per_packet(channel_count)?;
        payload
            .checked_add(self.wire_overhead_bytes)
            .ok_or(DanteMulticastError::ArithmeticOverflow)
    }

    pub fn packets_per_second(&self) -> u32 {
        self.sample_rate.as_u32() / self.samples_per_packet
    }

    pub fn flow_bitrate_bps(&self, channel_count: u16) -> Result<u64, DanteMulticastError> {
        let wire_bytes = u64::from(self.wire_bytes_per_packet(channel_count)?);
        let pps = u64::from(self.packets_per_second());
        wire_bytes
            .checked_mul(pps)
            .and_then(|v| v.checked_mul(8))
            .ok_or(DanteMulticastError::ArithmeticOverflow)
    }

    pub fn unicast_fanout_bitrate_bps(
        &self,
        channel_count: u16,
        subscriber_count: usize,
    ) -> Result<u64, DanteMulticastError> {
        let per_flow = self.flow_bitrate_bps(channel_count)?;
        let subs =
            u64::try_from(subscriber_count).map_err(|_| DanteMulticastError::ArithmeticOverflow)?;
        per_flow
            .checked_mul(subs)
            .ok_or(DanteMulticastError::ArithmeticOverflow)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TxChannelDemand {
    pub device_id: String,
    pub channel_id: ChannelId,
    pub label: String,
    pub group_key: String,
    pub subscriber_ids: BTreeSet<String>,
}

impl TxChannelDemand {
    pub fn validate(&self) -> Result<(), DanteMulticastError> {
        if self.device_id.trim().is_empty() {
            return Err(DanteMulticastError::EmptyDeviceId);
        }
        if self.label.trim().is_empty() {
            return Err(DanteMulticastError::EmptyChannelLabel);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackingPolicy {
    pub packet_config: FlowPacketConfig,
    pub unicast_fanout_threshold: usize,
    pub start_multicast_ip: MulticastIpAddr,
    pub base_flow_id: u32,
}

impl PackingPolicy {
    pub fn new(
        packet_config: FlowPacketConfig,
        unicast_fanout_threshold: usize,
        start_multicast_ip: MulticastIpAddr,
        base_flow_id: u32,
    ) -> Result<Self, DanteMulticastError> {
        if unicast_fanout_threshold < 2 {
            return Err(DanteMulticastError::InvalidThresholdOrder {
                promote: unicast_fanout_threshold,
                demote: 0,
            });
        }
        Ok(Self {
            packet_config,
            unicast_fanout_threshold,
            start_multicast_ip,
            base_flow_id,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MulticastFlowPlan {
    pub flow_id: FlowId,
    pub device_id: String,
    pub group_key: String,
    pub multicast_ip: MulticastIpAddr,
    pub channels: Vec<ChannelId>,
    pub subscriber_union: BTreeSet<String>,
    pub multicast_bitrate_bps: u64,
    pub avoided_unicast_bitrate_bps: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnicastChannelPlan {
    pub device_id: String,
    pub channel_id: ChannelId,
    pub subscriber_count: usize,
    pub unicast_bitrate_bps: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlowPackingReport {
    pub multicast_flows: Vec<MulticastFlowPlan>,
    pub unicast_channels: Vec<UnicastChannelPlan>,
    pub total_baseline_unicast_bps: u64,
    pub total_effective_bps: u64,
    pub total_saved_bps: u64,
    pub average_flow_utilization_pct: u32,
}

pub fn pack_multicast_flows(
    demands: &[TxChannelDemand],
    policy: &PackingPolicy,
) -> Result<FlowPackingReport, DanteMulticastError> {
    let mut seen: BTreeSet<(String, u16)> = BTreeSet::new();
    let mut grouped_mcast: BTreeMap<(String, String), Vec<&TxChannelDemand>> = BTreeMap::new();
    let mut unicast_channels: Vec<UnicastChannelPlan> = Vec::new();
    let mut total_baseline_unicast_bps: u64 = 0;
    let mut total_effective_bps: u64 = 0;

    for demand in demands {
        demand.validate()?;
        let key = (demand.device_id.clone(), demand.channel_id.0);
        if !seen.insert(key) {
            return Err(DanteMulticastError::DuplicateChannel {
                device_id: demand.device_id.clone(),
                channel_id: demand.channel_id.0,
            });
        }
        let sub_count = demand.subscriber_ids.len();
        let baseline = policy
            .packet_config
            .unicast_fanout_bitrate_bps(1, sub_count)?;
        total_baseline_unicast_bps = total_baseline_unicast_bps
            .checked_add(baseline)
            .ok_or(DanteMulticastError::ArithmeticOverflow)?;

        if sub_count >= policy.unicast_fanout_threshold {
            grouped_mcast
                .entry((demand.device_id.clone(), demand.group_key.clone()))
                .or_default()
                .push(demand);
        } else {
            total_effective_bps = total_effective_bps
                .checked_add(baseline)
                .ok_or(DanteMulticastError::ArithmeticOverflow)?;
            unicast_channels.push(UnicastChannelPlan {
                device_id: demand.device_id.clone(),
                channel_id: demand.channel_id,
                subscriber_count: sub_count,
                unicast_bitrate_bps: baseline,
            });
        }
    }

    let max_ch = usize::from(policy.packet_config.max_channels_per_flow);
    let mut next_ip = policy.start_multicast_ip;
    let mut next_flow_id = policy.base_flow_id;
    let mut multicast_flows: Vec<MulticastFlowPlan> = Vec::new();
    let mut total_packed_channels: u64 = 0;

    for ((device_id, group_key), mut items) in grouped_mcast {
        items.sort_by_key(|d| d.channel_id.0);
        for chunk in items.chunks(max_ch) {
            let mut channels: Vec<ChannelId> = Vec::with_capacity(chunk.len());
            let mut subscriber_union: BTreeSet<String> = BTreeSet::new();
            let mut avoided_unicast: u64 = 0;

            for item in chunk {
                channels.push(item.channel_id);
                for sub in &item.subscriber_ids {
                    subscriber_union.insert(sub.clone());
                }
                let ch_unicast = policy
                    .packet_config
                    .unicast_fanout_bitrate_bps(1, item.subscriber_ids.len())?;
                avoided_unicast = avoided_unicast
                    .checked_add(ch_unicast)
                    .ok_or(DanteMulticastError::ArithmeticOverflow)?;
            }

            let ch_count = u16::try_from(channels.len())
                .map_err(|_| DanteMulticastError::ArithmeticOverflow)?;
            let mcast_bps = policy.packet_config.flow_bitrate_bps(ch_count)?;
            total_effective_bps = total_effective_bps
                .checked_add(mcast_bps)
                .ok_or(DanteMulticastError::ArithmeticOverflow)?;
            total_packed_channels = total_packed_channels
                .checked_add(u64::from(ch_count))
                .ok_or(DanteMulticastError::ArithmeticOverflow)?;

            let assigned_ip = next_ip;
            next_ip = next_ip.next_dante()?;

            let flow_id = FlowId(next_flow_id);
            next_flow_id = next_flow_id
                .checked_add(1)
                .ok_or(DanteMulticastError::ArithmeticOverflow)?;

            multicast_flows.push(MulticastFlowPlan {
                flow_id,
                device_id: device_id.clone(),
                group_key: group_key.clone(),
                multicast_ip: assigned_ip,
                channels,
                subscriber_union,
                multicast_bitrate_bps: mcast_bps,
                avoided_unicast_bitrate_bps: avoided_unicast,
            });
        }
    }

    let total_saved_bps = total_baseline_unicast_bps.saturating_sub(total_effective_bps);
    let average_flow_utilization_pct = if multicast_flows.is_empty() {
        0
    } else {
        let capacity = (multicast_flows.len() as u64)
            .checked_mul(u64::from(policy.packet_config.max_channels_per_flow))
            .ok_or(DanteMulticastError::ArithmeticOverflow)?;
        let pct = total_packed_channels
            .checked_mul(100)
            .ok_or(DanteMulticastError::ArithmeticOverflow)?
            / capacity;
        u32::try_from(pct).map_err(|_| DanteMulticastError::ArithmeticOverflow)?
    };

    Ok(FlowPackingReport {
        multicast_flows,
        unicast_channels,
        total_baseline_unicast_bps,
        total_effective_bps,
        total_saved_bps,
        average_flow_utilization_pct,
    })
}

fn validate_unicast_ip(octets: [u8; 4]) -> Result<(), DanteMulticastError> {
    if octets[0] == 0 || octets[0] >= 224 {
        return Err(DanteMulticastError::InvalidIpv4Address(octets));
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Igmpv2Config {
    pub local_querier_ip: [u8; 4],
    pub query_interval_ms: u64,
    pub query_response_interval_ms: u64,
    pub robustness_variable: u32,
    pub last_member_query_interval_ms: u64,
    pub fast_leave: bool,
}

impl Igmpv2Config {
    pub fn new(
        local_querier_ip: [u8; 4],
        query_interval_ms: u64,
        query_response_interval_ms: u64,
        robustness_variable: u32,
        last_member_query_interval_ms: u64,
        fast_leave: bool,
    ) -> Result<Self, DanteMulticastError> {
        validate_unicast_ip(local_querier_ip)?;
        if robustness_variable == 0 {
            return Err(DanteMulticastError::InvalidRobustnessVariable(
                robustness_variable,
            ));
        }
        if query_response_interval_ms == 0 || query_interval_ms <= query_response_interval_ms {
            return Err(DanteMulticastError::InvalidQueryTiming);
        }
        if last_member_query_interval_ms == 0 {
            return Err(DanteMulticastError::InvalidQueryTiming);
        }
        Ok(Self {
            local_querier_ip,
            query_interval_ms,
            query_response_interval_ms,
            robustness_variable,
            last_member_query_interval_ms,
            fast_leave,
        })
    }

    pub fn default_for_ip(local_querier_ip: [u8; 4]) -> Result<Self, DanteMulticastError> {
        Self::new(
            local_querier_ip,
            DEFAULT_QUERY_INTERVAL_MS,
            DEFAULT_QUERY_RESPONSE_INTERVAL_MS,
            DEFAULT_ROBUSTNESS_VARIABLE,
            DEFAULT_LAST_MEMBER_QUERY_INTERVAL_MS,
            false,
        )
    }

    pub fn group_membership_interval_ms(&self) -> Result<u64, DanteMulticastError> {
        u64::from(self.robustness_variable)
            .checked_mul(self.query_interval_ms)
            .and_then(|v| v.checked_add(self.query_response_interval_ms))
            .ok_or(DanteMulticastError::ArithmeticOverflow)
    }

    pub fn other_querier_present_interval_ms(&self) -> Result<u64, DanteMulticastError> {
        u64::from(self.robustness_variable)
            .checked_mul(self.query_interval_ms)
            .and_then(|v| v.checked_add(self.query_response_interval_ms / 2))
            .ok_or(DanteMulticastError::ArithmeticOverflow)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct PendingLeaveState {
    remaining_probes: u32,
    next_probe_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct GroupSnoopingEntry {
    member_ports: BTreeMap<PortId, u64>,
    pending_leave: BTreeMap<PortId, PendingLeaveState>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IgmpAction {
    SendPeriodicQuery,
    SendGroupSpecificQuery {
        group: MulticastIpAddr,
        port: PortId,
    },
    PruneGroupPort {
        group: MulticastIpAddr,
        port: PortId,
    },
    ExpireGroup {
        group: MulticastIpAddr,
    },
    AssumeLocalQuerier,
    YieldQuerier {
        new_querier_ip: [u8; 4],
    },
}

#[derive(Debug, Clone)]
pub struct Igmpv2SnoopingTable {
    config: Igmpv2Config,
    active_querier_ip: [u8; 4],
    last_remote_query_ms: Option<u64>,
    next_periodic_query_ms: u64,
    router_ports: BTreeSet<PortId>,
    groups: BTreeMap<MulticastIpAddr, GroupSnoopingEntry>,
}

impl Igmpv2SnoopingTable {
    pub fn new(config: Igmpv2Config, initial_now_ms: u64) -> Result<Self, DanteMulticastError> {
        let next_periodic_query_ms = initial_now_ms
            .checked_add(config.query_interval_ms)
            .ok_or(DanteMulticastError::ArithmeticOverflow)?;
        let active_querier_ip = config.local_querier_ip;
        Ok(Self {
            config,
            active_querier_ip,
            last_remote_query_ms: None,
            next_periodic_query_ms,
            router_ports: BTreeSet::new(),
            groups: BTreeMap::new(),
        })
    }

    pub fn is_local_querier(&self) -> bool {
        self.active_querier_ip == self.config.local_querier_ip
    }

    pub fn active_querier_ip(&self) -> [u8; 4] {
        self.active_querier_ip
    }

    pub fn register_router_port(&mut self, port: PortId) -> Result<(), DanteMulticastError> {
        if !self.router_ports.insert(port) {
            return Err(DanteMulticastError::DuplicateRouterPort(port.0));
        }
        Ok(())
    }

    pub fn receive_remote_query(
        &mut self,
        sender_ip: [u8; 4],
        now_ms: u64,
    ) -> Result<Option<IgmpAction>, DanteMulticastError> {
        validate_unicast_ip(sender_ip)?;
        if sender_ip < self.active_querier_ip {
            self.active_querier_ip = sender_ip;
            self.last_remote_query_ms = Some(now_ms);
            return Ok(Some(IgmpAction::YieldQuerier {
                new_querier_ip: sender_ip,
            }));
        }
        if sender_ip == self.active_querier_ip && sender_ip != self.config.local_querier_ip {
            self.last_remote_query_ms = Some(now_ms);
        }
        Ok(None)
    }

    pub fn handle_membership_report(
        &mut self,
        group: MulticastIpAddr,
        port: PortId,
        now_ms: u64,
    ) -> Result<(), DanteMulticastError> {
        let gmi = self.config.group_membership_interval_ms()?;
        let expires_at = now_ms
            .checked_add(gmi)
            .ok_or(DanteMulticastError::ArithmeticOverflow)?;
        let entry = self
            .groups
            .entry(group)
            .or_insert_with(|| GroupSnoopingEntry {
                member_ports: BTreeMap::new(),
                pending_leave: BTreeMap::new(),
            });
        entry.member_ports.insert(port, expires_at);
        entry.pending_leave.remove(&port);
        Ok(())
    }

    pub fn handle_leave_group(
        &mut self,
        group: MulticastIpAddr,
        port: PortId,
        now_ms: u64,
    ) -> Result<Vec<IgmpAction>, DanteMulticastError> {
        let mut actions: Vec<IgmpAction> = Vec::new();
        let Some(entry) = self.groups.get_mut(&group) else {
            return Ok(actions);
        };
        if !entry.member_ports.contains_key(&port) {
            return Ok(actions);
        }
        if self.config.fast_leave {
            entry.member_ports.remove(&port);
            entry.pending_leave.remove(&port);
            actions.push(IgmpAction::PruneGroupPort { group, port });
            if entry.member_ports.is_empty() {
                self.groups.remove(&group);
                actions.push(IgmpAction::ExpireGroup { group });
            }
            return Ok(actions);
        }
        let next_probe_ms = now_ms
            .checked_add(self.config.last_member_query_interval_ms)
            .ok_or(DanteMulticastError::ArithmeticOverflow)?;
        entry.pending_leave.insert(
            port,
            PendingLeaveState {
                remaining_probes: self.config.robustness_variable.saturating_sub(1),
                next_probe_ms,
            },
        );
        actions.push(IgmpAction::SendGroupSpecificQuery { group, port });
        Ok(actions)
    }

    pub fn forwarding_ports(&self, group: MulticastIpAddr) -> BTreeSet<PortId> {
        let mut ports = self.router_ports.clone();
        if let Some(entry) = self.groups.get(&group) {
            for port in entry.member_ports.keys() {
                ports.insert(*port);
            }
        }
        ports
    }

    pub fn active_group_count(&self) -> usize {
        self.groups.len()
    }

    pub fn tick(&mut self, now_ms: u64) -> Result<Vec<IgmpAction>, DanteMulticastError> {
        let mut actions: Vec<IgmpAction> = Vec::new();

        if !self.is_local_querier()
            && let Some(last_seen) = self.last_remote_query_ms
        {
            let timeout = self.config.other_querier_present_interval_ms()?;
            if now_ms.saturating_sub(last_seen) >= timeout {
                self.active_querier_ip = self.config.local_querier_ip;
                self.last_remote_query_ms = None;
                self.next_periodic_query_ms = now_ms
                    .checked_add(self.config.query_interval_ms)
                    .ok_or(DanteMulticastError::ArithmeticOverflow)?;
                actions.push(IgmpAction::AssumeLocalQuerier);
            }
        }

        if self.is_local_querier() && now_ms >= self.next_periodic_query_ms {
            self.next_periodic_query_ms = now_ms
                .checked_add(self.config.query_interval_ms)
                .ok_or(DanteMulticastError::ArithmeticOverflow)?;
            actions.push(IgmpAction::SendPeriodicQuery);
        }

        let mut empty_groups: Vec<MulticastIpAddr> = Vec::new();
        for (&group, entry) in &mut self.groups {
            let mut ports_to_prune: Vec<PortId> = Vec::new();

            for (&port, &expires_at) in &entry.member_ports {
                if now_ms >= expires_at {
                    ports_to_prune.push(port);
                }
            }

            let mut pending_done: Vec<PortId> = Vec::new();
            for (&port, state) in &mut entry.pending_leave {
                if now_ms >= state.next_probe_ms {
                    if state.remaining_probes > 0 {
                        state.remaining_probes -= 1;
                        state.next_probe_ms = now_ms
                            .checked_add(self.config.last_member_query_interval_ms)
                            .ok_or(DanteMulticastError::ArithmeticOverflow)?;
                        actions.push(IgmpAction::SendGroupSpecificQuery { group, port });
                    } else {
                        pending_done.push(port);
                        if !ports_to_prune.contains(&port) {
                            ports_to_prune.push(port);
                        }
                    }
                }
            }

            for port in pending_done {
                entry.pending_leave.remove(&port);
            }
            for port in ports_to_prune {
                entry.member_ports.remove(&port);
                entry.pending_leave.remove(&port);
                actions.push(IgmpAction::PruneGroupPort { group, port });
            }
            if entry.member_ports.is_empty() {
                empty_groups.push(group);
            }
        }

        for group in empty_groups {
            self.groups.remove(&group);
            actions.push(IgmpAction::ExpireGroup { group });
        }

        Ok(actions)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CutoverPolicy {
    pub multicast_promote_threshold: usize,
    pub unicast_demote_threshold: usize,
    pub promote_hold_ms: u64,
    pub demote_hold_ms: u64,
    pub dual_cast_overlap_ms: u64,
    pub max_audit_records: usize,
}

impl CutoverPolicy {
    pub fn new(
        multicast_promote_threshold: usize,
        unicast_demote_threshold: usize,
        promote_hold_ms: u64,
        demote_hold_ms: u64,
        dual_cast_overlap_ms: u64,
        max_audit_records: usize,
    ) -> Result<Self, DanteMulticastError> {
        if multicast_promote_threshold <= unicast_demote_threshold {
            return Err(DanteMulticastError::InvalidThresholdOrder {
                promote: multicast_promote_threshold,
                demote: unicast_demote_threshold,
            });
        }
        if max_audit_records == 0 {
            return Err(DanteMulticastError::InvalidMaxAuditRecords);
        }
        Ok(Self {
            multicast_promote_threshold,
            unicast_demote_threshold,
            promote_hold_ms,
            demote_hold_ms,
            dual_cast_overlap_ms,
            max_audit_records,
        })
    }

    pub fn standard_daw_live() -> Self {
        Self {
            multicast_promote_threshold: 3,
            unicast_demote_threshold: 1,
            promote_hold_ms: 500,
            demote_hold_ms: 3_000,
            dual_cast_overlap_ms: 250,
            max_audit_records: DEFAULT_MAX_AUDIT_RECORDS,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeliveryMode {
    Unicast,
    PromotePending { since_ms: u64 },
    DualCastPromote { since_ms: u64 },
    Multicast,
    DemotePending { since_ms: u64 },
    DualCastDemote { since_ms: u64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CutoverEvent {
    NoChange,
    PromoteTimerStarted,
    PromoteTimerCancelled,
    StartDualCastForPromote,
    CompletePromoteToMulticast,
    DemoteTimerStarted,
    DemoteTimerCancelled,
    StartDualCastForDemote,
    CompleteDemoteToUnicast,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CutoverAuditRecord {
    pub at_ms: u64,
    pub subscriber_count: usize,
    pub from_state: DeliveryMode,
    pub to_state: DeliveryMode,
    pub event: CutoverEvent,
}

#[derive(Debug, Clone)]
pub struct CutoverStateMachine {
    policy: CutoverPolicy,
    state: DeliveryMode,
    audit_log: Vec<CutoverAuditRecord>,
}

impl CutoverStateMachine {
    pub fn new(policy: CutoverPolicy) -> Self {
        Self {
            policy,
            state: DeliveryMode::Unicast,
            audit_log: Vec::new(),
        }
    }

    pub fn state(&self) -> DeliveryMode {
        self.state
    }

    pub fn is_dual_cast_active(&self) -> bool {
        matches!(
            self.state,
            DeliveryMode::DualCastPromote { .. } | DeliveryMode::DualCastDemote { .. }
        )
    }

    pub fn audit_log(&self) -> &[CutoverAuditRecord] {
        &self.audit_log
    }

    fn record_transition(
        &mut self,
        at_ms: u64,
        subscriber_count: usize,
        from_state: DeliveryMode,
        to_state: DeliveryMode,
        event: CutoverEvent,
    ) {
        if self.audit_log.len() >= self.policy.max_audit_records {
            self.audit_log.remove(0);
        }
        self.audit_log.push(CutoverAuditRecord {
            at_ms,
            subscriber_count,
            from_state,
            to_state,
            event,
        });
    }

    pub fn evaluate(
        &mut self,
        subscriber_count: usize,
        igmp_ready: bool,
        now_ms: u64,
    ) -> CutoverEvent {
        let from_state = self.state;
        let (next_state, event) = match self.state {
            DeliveryMode::Unicast => {
                if subscriber_count >= self.policy.multicast_promote_threshold {
                    (
                        DeliveryMode::PromotePending { since_ms: now_ms },
                        CutoverEvent::PromoteTimerStarted,
                    )
                } else {
                    (DeliveryMode::Unicast, CutoverEvent::NoChange)
                }
            }
            DeliveryMode::PromotePending { since_ms } => {
                if subscriber_count < self.policy.multicast_promote_threshold {
                    (DeliveryMode::Unicast, CutoverEvent::PromoteTimerCancelled)
                } else if now_ms.saturating_sub(since_ms) >= self.policy.promote_hold_ms {
                    (
                        DeliveryMode::DualCastPromote { since_ms: now_ms },
                        CutoverEvent::StartDualCastForPromote,
                    )
                } else {
                    (
                        DeliveryMode::PromotePending { since_ms },
                        CutoverEvent::NoChange,
                    )
                }
            }
            DeliveryMode::DualCastPromote { since_ms } => {
                if subscriber_count < self.policy.multicast_promote_threshold {
                    (DeliveryMode::Unicast, CutoverEvent::PromoteTimerCancelled)
                } else if igmp_ready
                    && now_ms.saturating_sub(since_ms) >= self.policy.dual_cast_overlap_ms
                {
                    (
                        DeliveryMode::Multicast,
                        CutoverEvent::CompletePromoteToMulticast,
                    )
                } else {
                    (
                        DeliveryMode::DualCastPromote { since_ms },
                        CutoverEvent::NoChange,
                    )
                }
            }
            DeliveryMode::Multicast => {
                if subscriber_count <= self.policy.unicast_demote_threshold {
                    (
                        DeliveryMode::DemotePending { since_ms: now_ms },
                        CutoverEvent::DemoteTimerStarted,
                    )
                } else {
                    (DeliveryMode::Multicast, CutoverEvent::NoChange)
                }
            }
            DeliveryMode::DemotePending { since_ms } => {
                if subscriber_count > self.policy.unicast_demote_threshold {
                    (DeliveryMode::Multicast, CutoverEvent::DemoteTimerCancelled)
                } else if now_ms.saturating_sub(since_ms) >= self.policy.demote_hold_ms {
                    (
                        DeliveryMode::DualCastDemote { since_ms: now_ms },
                        CutoverEvent::StartDualCastForDemote,
                    )
                } else {
                    (
                        DeliveryMode::DemotePending { since_ms },
                        CutoverEvent::NoChange,
                    )
                }
            }
            DeliveryMode::DualCastDemote { since_ms } => {
                if subscriber_count > self.policy.unicast_demote_threshold {
                    (DeliveryMode::Multicast, CutoverEvent::DemoteTimerCancelled)
                } else if now_ms.saturating_sub(since_ms) >= self.policy.dual_cast_overlap_ms {
                    (DeliveryMode::Unicast, CutoverEvent::CompleteDemoteToUnicast)
                } else {
                    (
                        DeliveryMode::DualCastDemote { since_ms },
                        CutoverEvent::NoChange,
                    )
                }
            }
        };

        self.state = next_state;
        if event != CutoverEvent::NoChange {
            self.record_transition(now_ms, subscriber_count, from_state, next_state, event);
        }
        event
    }
}

#[cfg(test)]
mod tests;

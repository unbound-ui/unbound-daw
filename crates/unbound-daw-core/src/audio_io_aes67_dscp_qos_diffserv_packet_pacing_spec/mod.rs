use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Aes67QosPacingError {
    InvalidDscp(u8),
    InvalidEcn(u8),
    InvalidQueueIndex(u8),
    InvalidWeightSum(u16),
    DuplicateQueueIndex(u8),
    MissingClassPolicy(DiffServClass),
    EmptyFlowId,
    DuplicateFlowId(String),
    FlowNotFound(String),
    InvalidSampleRate(u32),
    InvalidChannelCount(u16),
    InvalidBytesPerSample(u8),
    InvalidMtu {
        mtu: u16,
        required: usize,
    },
    InvalidLinkRate(u64),
    BandwidthExceeded {
        reserved_bps: u64,
        link_rate_bps: u64,
    },
    InvalidTimeWindow {
        start_ns: u64,
        end_ns: u64,
    },
    TimestampRegression {
        previous_ns: u64,
        current_ns: u64,
    },
    InvalidTokenBucketParameter(&'static str),
    ArithmeticOverflow(&'static str),
    InvalidJitterBudget(u64),
    InvalidPacketTimeAlignment {
        sample_rate_hz: u32,
        interval_ns: u64,
    },
}

impl fmt::Display for Aes67QosPacingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidDscp(v) => write!(f, "DSCP 数值越界: {v}，合法范围为 0..=63"),
            Self::InvalidEcn(v) => write!(f, "ECN 数值越界: {v}，合法范围为 0..=3"),
            Self::InvalidQueueIndex(q) => write!(f, "QoS 队列编号越界: {q}，合法范围为 0..=7"),
            Self::InvalidWeightSum(s) => {
                write!(f, "队列带宽权重总和非法: {s}，必须为 1..=10000 基点")
            }
            Self::DuplicateQueueIndex(q) => write!(f, "QoS 队列编号重复映射: {q}"),
            Self::MissingClassPolicy(c) => write!(f, "策略缺少流量类别配置: {}", c.label()),
            Self::EmptyFlowId => write!(f, "音频流标识符不能为空"),
            Self::DuplicateFlowId(id) => write!(f, "音频流标识符已存在: {id}"),
            Self::FlowNotFound(id) => write!(f, "未找到指定的音频流: {id}"),
            Self::InvalidSampleRate(sr) => write!(f, "不支持的采样率: {sr} Hz"),
            Self::InvalidChannelCount(ch) => write!(f, "通道数非法: {ch}，必须大于 0 且不超过 256"),
            Self::InvalidBytesPerSample(b) => {
                write!(f, "采样位深字节数非法: {b}，仅支持 2、3 或 4 字节")
            }
            Self::InvalidMtu { mtu, required } => {
                write!(
                    f,
                    "MTU 不足以容纳报文: 当前 {mtu} 字节，至少需要 {required} 字节"
                )
            }
            Self::InvalidLinkRate(r) => write!(f, "链路速率非法: {r} bps，必须大于 0"),
            Self::BandwidthExceeded {
                reserved_bps,
                link_rate_bps,
            } => write!(
                f,
                "预留带宽超过链路容量: 需 {reserved_bps} bps，链路仅 {link_rate_bps} bps"
            ),
            Self::InvalidTimeWindow { start_ns, end_ns } => {
                write!(
                    f,
                    "发包整形时间窗非法: 起始 {start_ns} ns 大于结束 {end_ns} ns"
                )
            }
            Self::TimestampRegression {
                previous_ns,
                current_ns,
            } => write!(
                f,
                "时间戳发生回退: 上次 {previous_ns} ns，当前 {current_ns} ns"
            ),
            Self::InvalidTokenBucketParameter(msg) => write!(f, "令牌桶参数非法: {msg}"),
            Self::ArithmeticOverflow(msg) => write!(f, "数值计算溢出: {msg}"),
            Self::InvalidJitterBudget(j) => write!(f, "抖动预算非法: {j} ns，必须大于 0"),
            Self::InvalidPacketTimeAlignment {
                sample_rate_hz,
                interval_ns,
            } => write!(
                f,
                "采样率 {sample_rate_hz} Hz 与包间隔 {interval_ns} ns 无法整除对齐"
            ),
        }
    }
}

impl Error for Aes67QosPacingError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DiffServClass {
    PtpClock,
    AudioMedia,
    ControlSignaling,
    BestEffort,
    Scavenger,
    Custom,
}

impl DiffServClass {
    pub fn label(self) -> &'static str {
        match self {
            Self::PtpClock => "PTP时钟同步",
            Self::AudioMedia => "AES67音频媒体",
            Self::ControlSignaling => "控制信令",
            Self::BestEffort => "尽力而为",
            Self::Scavenger => "低优先级背景",
            Self::Custom => "自定义",
        }
    }

    pub fn required_aes67_classes() -> [Self; 4] {
        [
            Self::PtpClock,
            Self::AudioMedia,
            Self::ControlSignaling,
            Self::BestEffort,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EcnField {
    NotEct,
    Ect1,
    Ect0,
    Ce,
}

impl EcnField {
    pub fn from_bits(bits: u8) -> Result<Self, Aes67QosPacingError> {
        match bits {
            0 => Ok(Self::NotEct),
            1 => Ok(Self::Ect1),
            2 => Ok(Self::Ect0),
            3 => Ok(Self::Ce),
            other => Err(Aes67QosPacingError::InvalidEcn(other)),
        }
    }

    pub fn bits(self) -> u8 {
        match self {
            Self::NotEct => 0,
            Self::Ect1 => 1,
            Self::Ect0 => 2,
            Self::Ce => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct DscpCodepoint(u8);

impl DscpCodepoint {
    pub fn new(value: u8) -> Result<Self, Aes67QosPacingError> {
        if value > 63 {
            return Err(Aes67QosPacingError::InvalidDscp(value));
        }
        Ok(Self(value))
    }

    pub fn ef() -> Self {
        Self(46)
    }

    pub fn cs6() -> Self {
        Self(48)
    }

    pub fn cs4() -> Self {
        Self(32)
    }

    pub fn af41() -> Self {
        Self(34)
    }

    pub fn af21() -> Self {
        Self(18)
    }

    pub fn cs0() -> Self {
        Self(0)
    }

    pub fn cs1() -> Self {
        Self(8)
    }

    pub fn value(self) -> u8 {
        self.0
    }

    pub fn phb_name(self) -> &'static str {
        match self.0 {
            46 => "EF",
            48 => "CS6",
            34 => "AF41",
            32 => "CS4",
            18 => "AF21",
            8 => "CS1",
            0 => "CS0",
            _ => "CUSTOM",
        }
    }

    pub fn default_class(self) -> DiffServClass {
        match self.0 {
            46 | 48 => DiffServClass::PtpClock,
            34 | 32 => DiffServClass::AudioMedia,
            18 => DiffServClass::ControlSignaling,
            0 => DiffServClass::BestEffort,
            8 => DiffServClass::Scavenger,
            _ => DiffServClass::Custom,
        }
    }

    pub fn to_tos_byte(self, ecn: EcnField) -> u8 {
        (self.0 << 2) | (ecn.bits() & 0b11)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiffServHeader {
    pub dscp: DscpCodepoint,
    pub ecn: EcnField,
}

impl DiffServHeader {
    pub fn new(dscp: DscpCodepoint, ecn: EcnField) -> Self {
        Self { dscp, ecn }
    }

    pub fn to_traffic_class_byte(self) -> u8 {
        self.dscp.to_tos_byte(self.ecn)
    }

    pub fn from_traffic_class_byte(byte: u8) -> Result<Self, Aes67QosPacingError> {
        let dscp = DscpCodepoint::new(byte >> 2)?;
        let ecn = EcnField::from_bits(byte & 0b11)?;
        Ok(Self { dscp, ecn })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueuePolicy {
    pub dscp: DscpCodepoint,
    pub queue_index: u8,
    pub strict_priority: bool,
    pub weight_bps: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Aes67QosPolicy {
    pub profile_name: String,
    pub entries: BTreeMap<DiffServClass, QueuePolicy>,
}

impl Aes67QosPolicy {
    pub fn aes67_default() -> Self {
        let mut entries = BTreeMap::new();
        entries.insert(
            DiffServClass::PtpClock,
            QueuePolicy {
                dscp: DscpCodepoint::ef(),
                queue_index: 7,
                strict_priority: true,
                weight_bps: 1500,
            },
        );
        entries.insert(
            DiffServClass::AudioMedia,
            QueuePolicy {
                dscp: DscpCodepoint::af41(),
                queue_index: 6,
                strict_priority: true,
                weight_bps: 6500,
            },
        );
        entries.insert(
            DiffServClass::ControlSignaling,
            QueuePolicy {
                dscp: DscpCodepoint::af21(),
                queue_index: 4,
                strict_priority: false,
                weight_bps: 1200,
            },
        );
        entries.insert(
            DiffServClass::BestEffort,
            QueuePolicy {
                dscp: DscpCodepoint::cs0(),
                queue_index: 1,
                strict_priority: false,
                weight_bps: 800,
            },
        );
        Self {
            profile_name: String::from("aes67-ef-ptp-af41-media"),
            entries,
        }
    }

    pub fn aes67_strict_media() -> Self {
        let mut entries = BTreeMap::new();
        entries.insert(
            DiffServClass::PtpClock,
            QueuePolicy {
                dscp: DscpCodepoint::cs6(),
                queue_index: 7,
                strict_priority: true,
                weight_bps: 1000,
            },
        );
        entries.insert(
            DiffServClass::AudioMedia,
            QueuePolicy {
                dscp: DscpCodepoint::ef(),
                queue_index: 6,
                strict_priority: true,
                weight_bps: 7500,
            },
        );
        entries.insert(
            DiffServClass::ControlSignaling,
            QueuePolicy {
                dscp: DscpCodepoint::cs4(),
                queue_index: 4,
                strict_priority: false,
                weight_bps: 1000,
            },
        );
        entries.insert(
            DiffServClass::BestEffort,
            QueuePolicy {
                dscp: DscpCodepoint::cs0(),
                queue_index: 1,
                strict_priority: false,
                weight_bps: 500,
            },
        );
        Self {
            profile_name: String::from("aes67-cs6-ptp-ef-media"),
            entries,
        }
    }

    pub fn validate(&self) -> Result<(), Aes67QosPacingError> {
        let mut used_queues = BTreeSet::new();
        let mut weight_sum: u32 = 0;

        for class in DiffServClass::required_aes67_classes() {
            if !self.entries.contains_key(&class) {
                return Err(Aes67QosPacingError::MissingClassPolicy(class));
            }
        }

        for policy in self.entries.values() {
            if policy.queue_index > 7 {
                return Err(Aes67QosPacingError::InvalidQueueIndex(policy.queue_index));
            }
            if !used_queues.insert(policy.queue_index) {
                return Err(Aes67QosPacingError::DuplicateQueueIndex(policy.queue_index));
            }
            weight_sum = weight_sum.saturating_add(u32::from(policy.weight_bps));
        }

        if weight_sum == 0 || weight_sum > 10_000 {
            let clamped = weight_sum.min(u32::from(u16::MAX)) as u16;
            return Err(Aes67QosPacingError::InvalidWeightSum(clamped));
        }
        Ok(())
    }

    pub fn policy_for(&self, class: DiffServClass) -> Result<&QueuePolicy, Aes67QosPacingError> {
        self.entries
            .get(&class)
            .ok_or(Aes67QosPacingError::MissingClassPolicy(class))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PacketTimeProfile {
    Us125,
    Us250,
    Us333,
    Us1000,
    Us4000,
}

impl PacketTimeProfile {
    pub fn interval_ns(self) -> u64 {
        match self {
            Self::Us125 => 125_000,
            Self::Us250 => 250_000,
            Self::Us333 => 333_333,
            Self::Us1000 => 1_000_000,
            Self::Us4000 => 4_000_000,
        }
    }

    pub fn packets_per_second(self) -> u64 {
        match self {
            Self::Us125 => 8_000,
            Self::Us250 => 4_000,
            Self::Us333 => 3_000,
            Self::Us1000 => 1_000,
            Self::Us4000 => 250,
        }
    }

    pub fn samples_per_packet(self, sample_rate_hz: u32) -> Result<u32, Aes67QosPacingError> {
        if !matches!(
            sample_rate_hz,
            44_100 | 48_000 | 88_200 | 96_000 | 176_400 | 192_000
        ) {
            return Err(Aes67QosPacingError::InvalidSampleRate(sample_rate_hz));
        }
        let pps = self.packets_per_second();
        let sr = u64::from(sample_rate_hz);
        if sr % pps != 0 {
            return Err(Aes67QosPacingError::InvalidPacketTimeAlignment {
                sample_rate_hz,
                interval_ns: self.interval_ns(),
            });
        }
        Ok((sr / pps) as u32)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlowSpec {
    pub flow_id: String,
    pub traffic_class: DiffServClass,
    pub sample_rate_hz: u32,
    pub channel_count: u16,
    pub bytes_per_sample: u8,
    pub packet_time: PacketTimeProfile,
    pub mtu_bytes: u16,
    pub vlan_tagged: bool,
    pub dscp: DscpCodepoint,
}

impl FlowSpec {
    pub fn validate(&self) -> Result<(), Aes67QosPacingError> {
        if self.flow_id.trim().is_empty() {
            return Err(Aes67QosPacingError::EmptyFlowId);
        }
        if self.channel_count == 0 || self.channel_count > 256 {
            return Err(Aes67QosPacingError::InvalidChannelCount(self.channel_count));
        }
        if !matches!(self.bytes_per_sample, 2 | 3 | 4) {
            return Err(Aes67QosPacingError::InvalidBytesPerSample(
                self.bytes_per_sample,
            ));
        }
        let _ = self.packet_time.samples_per_packet(self.sample_rate_hz)?;
        let required = self.ip_packet_bytes()?;
        if usize::from(self.mtu_bytes) < required {
            return Err(Aes67QosPacingError::InvalidMtu {
                mtu: self.mtu_bytes,
                required,
            });
        }
        Ok(())
    }

    pub fn payload_bytes(&self) -> Result<usize, Aes67QosPacingError> {
        let samples = self.packet_time.samples_per_packet(self.sample_rate_hz)?;
        let bytes = u64::from(samples)
            .checked_mul(u64::from(self.channel_count))
            .and_then(|v| v.checked_mul(u64::from(self.bytes_per_sample)))
            .ok_or(Aes67QosPacingError::ArithmeticOverflow("计算RTP载荷字节数"))?;
        usize::try_from(bytes)
            .map_err(|_| Aes67QosPacingError::ArithmeticOverflow("RTP载荷字节数超出平台范围"))
    }

    pub fn ip_packet_bytes(&self) -> Result<usize, Aes67QosPacingError> {
        let payload = self.payload_bytes()?;
        let ip_udp_rtp: usize = 20 + 8 + 12;
        payload
            .checked_add(ip_udp_rtp)
            .ok_or(Aes67QosPacingError::ArithmeticOverflow("计算IP报文字节数"))
    }

    pub fn wire_frame_bytes(&self) -> Result<usize, Aes67QosPacingError> {
        let ip_bytes = self.ip_packet_bytes()?;
        let eth_overhead: usize = if self.vlan_tagged { 18 + 4 } else { 14 + 4 };
        ip_bytes
            .checked_add(eth_overhead)
            .ok_or(Aes67QosPacingError::ArithmeticOverflow(
                "计算以太网线速帧长",
            ))
    }

    pub fn bit_rate_bps(&self) -> Result<u64, Aes67QosPacingError> {
        let frame_bytes = u64::try_from(self.wire_frame_bytes()?)
            .map_err(|_| Aes67QosPacingError::ArithmeticOverflow("帧字节数转换失败"))?;
        let pps = self.packet_time.packets_per_second();
        frame_bytes
            .checked_mul(8)
            .and_then(|bits| bits.checked_mul(pps))
            .ok_or(Aes67QosPacingError::ArithmeticOverflow("计算流线速比特率"))
    }

    pub fn ideal_interval_ns(&self) -> u64 {
        self.packet_time.interval_ns()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PacingDecision {
    SendNow,
    Delay { wait_ns: u64 },
    Drop { reason: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenBucketPacer {
    pub rate_bps: u64,
    pub burst_bytes: u64,
    pub available_bytes: u64,
    pub last_refill_ns: u64,
    pub sent_packets: u64,
    pub sent_bytes: u64,
    pub delayed_packets: u64,
    pub dropped_packets: u64,
}

impl TokenBucketPacer {
    pub fn new(
        rate_bps: u64,
        burst_bytes: u64,
        start_ns: u64,
    ) -> Result<Self, Aes67QosPacingError> {
        if rate_bps < 8 {
            return Err(Aes67QosPacingError::InvalidTokenBucketParameter(
                "速率必须至少为 8 bps",
            ));
        }
        if burst_bytes == 0 {
            return Err(Aes67QosPacingError::InvalidTokenBucketParameter(
                "突发容量必须大于 0 字节",
            ));
        }
        Ok(Self {
            rate_bps,
            burst_bytes,
            available_bytes: burst_bytes,
            last_refill_ns: start_ns,
            sent_packets: 0,
            sent_bytes: 0,
            delayed_packets: 0,
            dropped_packets: 0,
        })
    }

    pub fn refill(&mut self, now_ns: u64) -> Result<(), Aes67QosPacingError> {
        if now_ns < self.last_refill_ns {
            return Err(Aes67QosPacingError::TimestampRegression {
                previous_ns: self.last_refill_ns,
                current_ns: now_ns,
            });
        }
        let elapsed_ns = u128::from(now_ns - self.last_refill_ns);
        let bytes_per_sec = u128::from(self.rate_bps / 8);
        let added = elapsed_ns.saturating_mul(bytes_per_sec) / 1_000_000_000u128;
        let next_available = u128::from(self.available_bytes).saturating_add(added);
        let cap = u128::from(self.burst_bytes);
        self.available_bytes = next_available.min(cap) as u64;
        self.last_refill_ns = now_ns;
        Ok(())
    }

    pub fn evaluate_packet(
        &mut self,
        now_ns: u64,
        packet_bytes: u64,
        allow_delay: bool,
    ) -> Result<PacingDecision, Aes67QosPacingError> {
        self.refill(now_ns)?;
        if packet_bytes > self.burst_bytes {
            self.dropped_packets = self.dropped_packets.saturating_add(1);
            return Ok(PacingDecision::Drop {
                reason: String::from("单包尺寸超过令牌桶突发上限"),
            });
        }
        if self.available_bytes >= packet_bytes {
            self.available_bytes -= packet_bytes;
            self.sent_packets = self.sent_packets.saturating_add(1);
            self.sent_bytes = self.sent_bytes.saturating_add(packet_bytes);
            return Ok(PacingDecision::SendNow);
        }
        if !allow_delay {
            self.dropped_packets = self.dropped_packets.saturating_add(1);
            return Ok(PacingDecision::Drop {
                reason: String::from("令牌不足且当前策略不允许延迟整形"),
            });
        }
        let deficit = u128::from(packet_bytes - self.available_bytes);
        let bytes_per_sec = u128::from(self.rate_bps / 8);
        let wait_ns_u128 =
            (deficit.saturating_mul(1_000_000_000u128) + bytes_per_sec - 1) / bytes_per_sec;
        let wait_ns = u64::try_from(wait_ns_u128)
            .map_err(|_| Aes67QosPacingError::ArithmeticOverflow("计算整形等待时长"))?;
        self.delayed_packets = self.delayed_packets.saturating_add(1);
        Ok(PacingDecision::Delay { wait_ns })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PacedPacket {
    pub sequence: u64,
    pub flow_id: String,
    pub traffic_class: DiffServClass,
    pub dscp: DscpCodepoint,
    pub tos_byte: u8,
    pub queue_index: u8,
    pub scheduled_ns: u64,
    pub wire_bytes: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PacingJitterReport {
    pub per_flow_max_jitter_ns: BTreeMap<String, u64>,
    pub overall_max_jitter_ns: u64,
    pub total_packets: usize,
    pub total_wire_bytes: u64,
    pub within_budget: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QosAuditSnapshot {
    pub link_rate_bps: u64,
    pub reserved_bps: u64,
    pub utilization_bps: u16,
    pub flow_count: usize,
    pub queue_counts: BTreeMap<u8, usize>,
    pub policy_valid: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Aes67PacingScheduler {
    pub link_rate_bps: u64,
    pub max_jitter_ns: u64,
    pub policy: Aes67QosPolicy,
    flows: BTreeMap<String, FlowSpec>,
    next_release_ns: BTreeMap<String, u64>,
    next_sequence: BTreeMap<String, u64>,
}

impl Aes67PacingScheduler {
    pub fn new(
        link_rate_bps: u64,
        max_jitter_ns: u64,
        policy: Aes67QosPolicy,
    ) -> Result<Self, Aes67QosPacingError> {
        if link_rate_bps == 0 {
            return Err(Aes67QosPacingError::InvalidLinkRate(link_rate_bps));
        }
        if max_jitter_ns == 0 {
            return Err(Aes67QosPacingError::InvalidJitterBudget(max_jitter_ns));
        }
        policy.validate()?;
        Ok(Self {
            link_rate_bps,
            max_jitter_ns,
            policy,
            flows: BTreeMap::new(),
            next_release_ns: BTreeMap::new(),
            next_sequence: BTreeMap::new(),
        })
    }

    pub fn register_flow(
        &mut self,
        spec: FlowSpec,
        start_ns: u64,
    ) -> Result<(), Aes67QosPacingError> {
        spec.validate()?;
        let _ = self.policy.policy_for(spec.traffic_class)?;
        if self.flows.contains_key(&spec.flow_id) {
            return Err(Aes67QosPacingError::DuplicateFlowId(spec.flow_id));
        }
        let current_bps = self.total_reserved_bps()?;
        let added_bps = spec.bit_rate_bps()?;
        let next_bps = current_bps
            .checked_add(added_bps)
            .ok_or(Aes67QosPacingError::ArithmeticOverflow("累加预留带宽"))?;
        if next_bps > self.link_rate_bps {
            return Err(Aes67QosPacingError::BandwidthExceeded {
                reserved_bps: next_bps,
                link_rate_bps: self.link_rate_bps,
            });
        }
        let flow_id = spec.flow_id.clone();
        self.flows.insert(flow_id.clone(), spec);
        self.next_release_ns.insert(flow_id.clone(), start_ns);
        self.next_sequence.insert(flow_id, 0);
        Ok(())
    }

    pub fn remove_flow(&mut self, flow_id: &str) -> Result<FlowSpec, Aes67QosPacingError> {
        let removed = self
            .flows
            .remove(flow_id)
            .ok_or_else(|| Aes67QosPacingError::FlowNotFound(flow_id.to_owned()))?;
        self.next_release_ns.remove(flow_id);
        self.next_sequence.remove(flow_id);
        Ok(removed)
    }

    pub fn flow_count(&self) -> usize {
        self.flows.len()
    }

    pub fn total_reserved_bps(&self) -> Result<u64, Aes67QosPacingError> {
        let mut total: u64 = 0;
        for spec in self.flows.values() {
            let rate = spec.bit_rate_bps()?;
            total = total
                .checked_add(rate)
                .ok_or(Aes67QosPacingError::ArithmeticOverflow("汇总链路预留带宽"))?;
        }
        Ok(total)
    }

    pub fn admission_utilization_bps(&self) -> Result<u16, Aes67QosPacingError> {
        let reserved = self.total_reserved_bps()?;
        let ratio =
            u128::from(reserved).saturating_mul(10_000u128) / u128::from(self.link_rate_bps);
        Ok(ratio.min(10_000u128) as u16)
    }

    pub fn plan_window(
        &mut self,
        window_start_ns: u64,
        window_end_ns: u64,
    ) -> Result<Vec<PacedPacket>, Aes67QosPacingError> {
        if window_start_ns > window_end_ns {
            return Err(Aes67QosPacingError::InvalidTimeWindow {
                start_ns: window_start_ns,
                end_ns: window_end_ns,
            });
        }
        let mut planned = Vec::new();
        let flow_ids: Vec<String> = self.flows.keys().cloned().collect();
        for flow_id in flow_ids {
            let spec = self
                .flows
                .get(&flow_id)
                .ok_or_else(|| Aes67QosPacingError::FlowNotFound(flow_id.clone()))?;
            let queue_policy = self.policy.policy_for(spec.traffic_class)?;
            let wire_bytes = spec.wire_frame_bytes()?;
            let interval_ns = spec.ideal_interval_ns();
            let mut next_ts = self
                .next_release_ns
                .get(&flow_id)
                .copied()
                .unwrap_or(window_start_ns);
            if next_ts < window_start_ns {
                next_ts = window_start_ns;
            }
            let mut seq = self.next_sequence.get(&flow_id).copied().unwrap_or(0);
            while next_ts <= window_end_ns {
                let dscp = spec.dscp;
                let tos_byte = dscp.to_tos_byte(EcnField::NotEct);
                planned.push(PacedPacket {
                    sequence: seq,
                    flow_id: flow_id.clone(),
                    traffic_class: spec.traffic_class,
                    dscp,
                    tos_byte,
                    queue_index: queue_policy.queue_index,
                    scheduled_ns: next_ts,
                    wire_bytes,
                });
                seq = seq.saturating_add(1);
                next_ts = next_ts
                    .checked_add(interval_ns)
                    .ok_or(Aes67QosPacingError::ArithmeticOverflow("推进发包调度时间"))?;
            }
            self.next_release_ns.insert(flow_id.clone(), next_ts);
            self.next_sequence.insert(flow_id, seq);
        }

        planned.sort_by(|a, b| {
            a.scheduled_ns
                .cmp(&b.scheduled_ns)
                .then_with(|| b.queue_index.cmp(&a.queue_index))
                .then_with(|| a.flow_id.cmp(&b.flow_id))
                .then_with(|| a.sequence.cmp(&b.sequence))
        });

        Ok(planned)
    }

    pub fn audit_pacing_jitter(
        &self,
        packets: &[PacedPacket],
    ) -> Result<PacingJitterReport, Aes67QosPacingError> {
        let mut last_ts: BTreeMap<String, u64> = BTreeMap::new();
        let mut per_flow_max_jitter_ns: BTreeMap<String, u64> = BTreeMap::new();
        let mut overall_max: u64 = 0;
        let mut total_wire_bytes: u64 = 0;

        for pkt in packets {
            let spec = self
                .flows
                .get(&pkt.flow_id)
                .ok_or_else(|| Aes67QosPacingError::FlowNotFound(pkt.flow_id.clone()))?;
            let wire_u64 = u64::try_from(pkt.wire_bytes)
                .map_err(|_| Aes67QosPacingError::ArithmeticOverflow("统计报文总字节数"))?;
            total_wire_bytes = total_wire_bytes
                .checked_add(wire_u64)
                .ok_or(Aes67QosPacingError::ArithmeticOverflow("累加报文总字节数"))?;

            if let Some(prev) = last_ts.get(&pkt.flow_id).copied() {
                if pkt.scheduled_ns < prev {
                    return Err(Aes67QosPacingError::TimestampRegression {
                        previous_ns: prev,
                        current_ns: pkt.scheduled_ns,
                    });
                }
                let actual_gap = pkt.scheduled_ns - prev;
                let ideal_gap = spec.ideal_interval_ns();
                let jitter = actual_gap.abs_diff(ideal_gap);
                let entry = per_flow_max_jitter_ns
                    .entry(pkt.flow_id.clone())
                    .or_insert(0);
                if jitter > *entry {
                    *entry = jitter;
                }
                if jitter > overall_max {
                    overall_max = jitter;
                }
            } else {
                per_flow_max_jitter_ns
                    .entry(pkt.flow_id.clone())
                    .or_insert(0);
            }
            last_ts.insert(pkt.flow_id.clone(), pkt.scheduled_ns);
        }

        Ok(PacingJitterReport {
            per_flow_max_jitter_ns,
            overall_max_jitter_ns: overall_max,
            total_packets: packets.len(),
            total_wire_bytes,
            within_budget: overall_max <= self.max_jitter_ns,
        })
    }

    pub fn build_audit_snapshot(&self) -> Result<QosAuditSnapshot, Aes67QosPacingError> {
        let reserved_bps = self.total_reserved_bps()?;
        let utilization_bps = self.admission_utilization_bps()?;
        let mut queue_counts: BTreeMap<u8, usize> = BTreeMap::new();
        for spec in self.flows.values() {
            let qp = self.policy.policy_for(spec.traffic_class)?;
            let count = queue_counts.entry(qp.queue_index).or_insert(0);
            *count += 1;
        }
        let policy_valid = self.policy.validate().is_ok();
        Ok(QosAuditSnapshot {
            link_rate_bps: self.link_rate_bps,
            reserved_bps,
            utilization_bps,
            flow_count: self.flows.len(),
            queue_counts,
            policy_valid,
        })
    }
}

#[cfg(test)]
mod tests;

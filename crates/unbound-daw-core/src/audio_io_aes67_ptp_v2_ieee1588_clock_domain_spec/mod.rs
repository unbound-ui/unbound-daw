use core::cmp::Ordering;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

const MAX_PTP_DOMAIN: u8 = 127;
const NANOSECONDS_PER_SECOND: u128 = 1_000_000_000;
const NANOSECONDS_PER_SECOND_U32: u32 = 1_000_000_000;
const SLAVE_ONLY_CLOCK_CLASS: u8 = 255;
const PRIMARY_REFERENCE_CLOCK_CLASS: u8 = 6;
const MIN_VALID_PORT_NUMBER: u16 = 1;
const MAX_VALID_PORT_NUMBER: u16 = 65_534;
const DEFAULT_MAX_RTP_PAYLOAD_BYTES: usize = 1_440;
const RTP_HEADER_BYTES: usize = 12;
const UDP_HEADER_BYTES: usize = 8;
const IPV4_HEADER_BYTES: usize = 20;
const MIN_DYNAMIC_RTP_PAYLOAD_TYPE: u8 = 96;
const MAX_DYNAMIC_RTP_PAYLOAD_TYPE: u8 = 127;
const MAX_DSCP_VALUE: u8 = 63;
const AES67_RECOMMENDED_DSCP_EF: u8 = 46;
const AES67_RECOMMENDED_DSCP_CS4: u8 = 34;
const AES67_MANDATORY_MAX_CHANNELS: u16 = 8;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClockDomainSpecError {
    InvalidPtpDomain {
        domain: u8,
    },
    InvalidNanoseconds {
        nanoseconds: u32,
    },
    EmptyAnnounceCandidates,
    NoEligibleGrandmaster,
    DuplicatePortIdentity {
        port_number: u16,
    },
    InvalidPortNumber {
        port_number: u16,
    },
    UnsupportedSampleRate {
        sample_rate_hz: u32,
    },
    UnsupportedPacketTime {
        packet_time_us: u32,
    },
    IncompatibleRateAndPacketTime {
        sample_rate_hz: u32,
        packet_time_us: u32,
    },
    InvalidChannelCount {
        channels: u16,
    },
    PayloadExceedsMtuLimit {
        payload_bytes: usize,
        max_bytes: usize,
    },
    InvalidRtpPayloadType {
        payload_type: u8,
    },
    InvalidMulticastAddress {
        octets: [u8; 4],
    },
    InvalidDscp {
        dscp: u8,
    },
    NonPositiveTimeDelta,
    TimestampRangeOverflow,
    InvalidToleranceConfig {
        reason: String,
    },
}

impl fmt::Display for ClockDomainSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPtpDomain { domain } => {
                write!(f, "无效的 PTP 域编号：{domain}，允许范围为 0 至 127")
            }
            Self::InvalidNanoseconds { nanoseconds } => {
                write!(f, "无效的纳秒分量：{nanoseconds}，必须小于 1000000000")
            }
            Self::EmptyAnnounceCandidates => {
                write!(f, "主时钟选举候选集合为空，无法执行最佳主时钟算法")
            }
            Self::NoEligibleGrandmaster => {
                write!(
                    f,
                    "所有候选时钟均不可担任主时钟（仅从时钟、域不匹配或通告超时）"
                )
            }
            Self::DuplicatePortIdentity { port_number } => {
                write!(f, "检测到重复的 PTP 端口标识，端口号：{port_number}")
            }
            Self::InvalidPortNumber { port_number } => {
                write!(f, "无效的 PTP 端口号：{port_number}，有效范围为 1 至 65534")
            }
            Self::UnsupportedSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "不支持的 AES67 采样率：{sample_rate_hz} Hz，仅支持 44100、48000 或 96000 Hz"
                )
            }
            Self::UnsupportedPacketTime { packet_time_us } => {
                write!(
                    f,
                    "不支持的 AES67 封包时长：{packet_time_us} 微秒，仅支持 125、250、333、1000 或 4000 微秒"
                )
            }
            Self::IncompatibleRateAndPacketTime {
                sample_rate_hz,
                packet_time_us,
            } => {
                write!(
                    f,
                    "采样率 {sample_rate_hz} Hz 与封包时长 {packet_time_us} 微秒无法构成整数采样帧"
                )
            }
            Self::InvalidChannelCount { channels } => {
                write!(f, "无效的音频声道数：{channels}，必须大于 0")
            }
            Self::PayloadExceedsMtuLimit {
                payload_bytes,
                max_bytes,
            } => {
                write!(
                    f,
                    "RTP 音频负载 {payload_bytes} 字节超出 AES67 上限 {max_bytes} 字节"
                )
            }
            Self::InvalidRtpPayloadType { payload_type } => {
                write!(
                    f,
                    "无效的 RTP 动态负载类型：{payload_type}，AES67 要求范围为 96 至 127"
                )
            }
            Self::InvalidMulticastAddress { octets } => {
                write!(
                    f,
                    "无效的组播地址：{}.{}.{}.{}，必须位于 224.0.0.0 至 239.255.255.255 范围内",
                    octets[0], octets[1], octets[2], octets[3]
                )
            }
            Self::InvalidDscp { dscp } => {
                write!(f, "无效的 DSCP 代码点：{dscp}，有效范围为 0 至 63")
            }
            Self::NonPositiveTimeDelta => {
                write!(
                    f,
                    "时钟漂移评估要求第二次 PTP 观测时间严格晚于第一次观测时间"
                )
            }
            Self::TimestampRangeOverflow => {
                write!(f, "PTP 与 RTP 采样时间戳换算发生整数溢出")
            }
            Self::InvalidToleranceConfig { reason } => {
                write!(f, "同步容差配置无效：{reason}")
            }
        }
    }
}

impl Error for ClockDomainSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClockIdentity([u8; 8]);

impl ClockIdentity {
    pub fn new(bytes: [u8; 8]) -> Self {
        Self(bytes)
    }

    pub fn as_bytes(&self) -> &[u8; 8] {
        &self.0
    }

    pub fn is_all_zero(&self) -> bool {
        self.0 == [0u8; 8]
    }

    pub fn is_all_ones(&self) -> bool {
        self.0 == [0xFFu8; 8]
    }
}

impl fmt::Display for ClockIdentity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{:02X}-{:02X}-{:02X}-{:02X}-{:02X}-{:02X}-{:02X}-{:02X}",
            self.0[0], self.0[1], self.0[2], self.0[3], self.0[4], self.0[5], self.0[6], self.0[7]
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PortIdentity {
    pub clock_identity: ClockIdentity,
    pub port_number: u16,
}

impl PortIdentity {
    pub fn new(
        clock_identity: ClockIdentity,
        port_number: u16,
    ) -> Result<Self, ClockDomainSpecError> {
        if !(MIN_VALID_PORT_NUMBER..=MAX_VALID_PORT_NUMBER).contains(&port_number) {
            return Err(ClockDomainSpecError::InvalidPortNumber { port_number });
        }
        Ok(Self {
            clock_identity,
            port_number,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClockAccuracyClass {
    Within25Ns,
    Within100Ns,
    Within250Ns,
    Within1Us,
    Within2Point5Us,
    Within10Us,
    Within25Us,
    Within100Us,
    Within250Us,
    Within1Ms,
    Within2Point5Ms,
    Within10Ms,
    Within25Ms,
    Within100Ms,
    Within250Ms,
    Within1S,
    Within10S,
    GreaterThan10S,
    Unknown,
    Reserved(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClockQuality {
    pub clock_class: u8,
    pub clock_accuracy: u8,
    pub offset_scaled_log_variance: u16,
}

impl ClockQuality {
    pub fn new(clock_class: u8, clock_accuracy: u8, offset_scaled_log_variance: u16) -> Self {
        Self {
            clock_class,
            clock_accuracy,
            offset_scaled_log_variance,
        }
    }

    pub fn is_slave_only(&self) -> bool {
        self.clock_class == SLAVE_ONLY_CLOCK_CLASS
    }

    pub fn is_primary_reference(&self) -> bool {
        self.clock_class == PRIMARY_REFERENCE_CLOCK_CLASS
    }

    pub fn accuracy_class(&self) -> ClockAccuracyClass {
        match self.clock_accuracy {
            0x20 => ClockAccuracyClass::Within25Ns,
            0x21 => ClockAccuracyClass::Within100Ns,
            0x22 => ClockAccuracyClass::Within250Ns,
            0x23 => ClockAccuracyClass::Within1Us,
            0x24 => ClockAccuracyClass::Within2Point5Us,
            0x25 => ClockAccuracyClass::Within10Us,
            0x26 => ClockAccuracyClass::Within25Us,
            0x27 => ClockAccuracyClass::Within100Us,
            0x28 => ClockAccuracyClass::Within250Us,
            0x29 => ClockAccuracyClass::Within1Ms,
            0x2A => ClockAccuracyClass::Within2Point5Ms,
            0x2B => ClockAccuracyClass::Within10Ms,
            0x2C => ClockAccuracyClass::Within25Ms,
            0x2D => ClockAccuracyClass::Within100Ms,
            0x2E => ClockAccuracyClass::Within250Ms,
            0x2F => ClockAccuracyClass::Within1S,
            0x30 => ClockAccuracyClass::Within10S,
            0x31 => ClockAccuracyClass::GreaterThan10S,
            0xFE => ClockAccuracyClass::Unknown,
            other => ClockAccuracyClass::Reserved(other),
        }
    }
}

impl Ord for ClockQuality {
    fn cmp(&self, other: &Self) -> Ordering {
        (
            self.clock_class,
            self.clock_accuracy,
            self.offset_scaled_log_variance,
        )
            .cmp(&(
                other.clock_class,
                other.clock_accuracy,
                other.offset_scaled_log_variance,
            ))
    }
}

impl PartialOrd for ClockQuality {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GrandmasterDataset {
    pub priority1: u8,
    pub clock_quality: ClockQuality,
    pub priority2: u8,
    pub grandmaster_identity: ClockIdentity,
}

impl GrandmasterDataset {
    pub fn new(
        priority1: u8,
        clock_quality: ClockQuality,
        priority2: u8,
        grandmaster_identity: ClockIdentity,
    ) -> Self {
        Self {
            priority1,
            clock_quality,
            priority2,
            grandmaster_identity,
        }
    }
}

impl Ord for GrandmasterDataset {
    fn cmp(&self, other: &Self) -> Ordering {
        (
            self.priority1,
            self.clock_quality,
            self.priority2,
            self.grandmaster_identity,
        )
            .cmp(&(
                other.priority1,
                other.clock_quality,
                other.priority2,
                other.grandmaster_identity,
            ))
    }
}

impl PartialOrd for GrandmasterDataset {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PtpAnnounceDataset {
    pub domain_number: u8,
    pub grandmaster: GrandmasterDataset,
    pub steps_removed: u16,
    pub sender_port_identity: PortIdentity,
    pub receiver_port_number: u16,
    pub log_announce_interval: i8,
    pub announce_receipt_timeout: u8,
    pub last_announce_rx_ns: u128,
    pub current_utc_offset_secs: i16,
    pub utc_offset_valid: bool,
    pub ptp_timescale: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BmcaDecisionFactor {
    Priority1,
    ClockClass,
    ClockAccuracy,
    OffsetScaledLogVariance,
    Priority2,
    GrandmasterIdentity,
    StepsRemoved,
    SenderPortIdentity,
    ReceiverPortNumber,
    Identical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BmcaComparisonOutcome {
    FirstBetter {
        factor: BmcaDecisionFactor,
        by_topology: bool,
    },
    SecondBetter {
        factor: BmcaDecisionFactor,
        by_topology: bool,
    },
    Equivalent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PtpPortState {
    Master,
    Slave,
    Passive,
    Listening,
    Faulty,
    Disabled,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BmcaElectionEntry {
    pub node_id: String,
    pub dataset: PtpAnnounceDataset,
    pub port_state: PtpPortState,
    pub winning_factor_over_next: Option<BmcaDecisionFactor>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BmcaElectionReport {
    pub domain_number: u8,
    pub grandmaster_node_id: String,
    pub grandmaster: GrandmasterDataset,
    pub ranked_candidates: Vec<BmcaElectionEntry>,
    pub excluded_nodes: BTreeMap<String, String>,
}

pub fn default_aes67_ptp_domain() -> u8 {
    0
}

pub fn default_max_rtp_payload_bytes() -> usize {
    DEFAULT_MAX_RTP_PAYLOAD_BYTES
}

pub fn compare_grandmaster_datasets(
    first: &GrandmasterDataset,
    second: &GrandmasterDataset,
) -> BmcaComparisonOutcome {
    match first.priority1.cmp(&second.priority1) {
        Ordering::Less => {
            return BmcaComparisonOutcome::FirstBetter {
                factor: BmcaDecisionFactor::Priority1,
                by_topology: false,
            };
        }
        Ordering::Greater => {
            return BmcaComparisonOutcome::SecondBetter {
                factor: BmcaDecisionFactor::Priority1,
                by_topology: false,
            };
        }
        Ordering::Equal => {}
    }

    match first
        .clock_quality
        .clock_class
        .cmp(&second.clock_quality.clock_class)
    {
        Ordering::Less => {
            return BmcaComparisonOutcome::FirstBetter {
                factor: BmcaDecisionFactor::ClockClass,
                by_topology: false,
            };
        }
        Ordering::Greater => {
            return BmcaComparisonOutcome::SecondBetter {
                factor: BmcaDecisionFactor::ClockClass,
                by_topology: false,
            };
        }
        Ordering::Equal => {}
    }

    match first
        .clock_quality
        .clock_accuracy
        .cmp(&second.clock_quality.clock_accuracy)
    {
        Ordering::Less => {
            return BmcaComparisonOutcome::FirstBetter {
                factor: BmcaDecisionFactor::ClockAccuracy,
                by_topology: false,
            };
        }
        Ordering::Greater => {
            return BmcaComparisonOutcome::SecondBetter {
                factor: BmcaDecisionFactor::ClockAccuracy,
                by_topology: false,
            };
        }
        Ordering::Equal => {}
    }

    match first
        .clock_quality
        .offset_scaled_log_variance
        .cmp(&second.clock_quality.offset_scaled_log_variance)
    {
        Ordering::Less => {
            return BmcaComparisonOutcome::FirstBetter {
                factor: BmcaDecisionFactor::OffsetScaledLogVariance,
                by_topology: false,
            };
        }
        Ordering::Greater => {
            return BmcaComparisonOutcome::SecondBetter {
                factor: BmcaDecisionFactor::OffsetScaledLogVariance,
                by_topology: false,
            };
        }
        Ordering::Equal => {}
    }

    match first.priority2.cmp(&second.priority2) {
        Ordering::Less => {
            return BmcaComparisonOutcome::FirstBetter {
                factor: BmcaDecisionFactor::Priority2,
                by_topology: false,
            };
        }
        Ordering::Greater => {
            return BmcaComparisonOutcome::SecondBetter {
                factor: BmcaDecisionFactor::Priority2,
                by_topology: false,
            };
        }
        Ordering::Equal => {}
    }

    match first.grandmaster_identity.cmp(&second.grandmaster_identity) {
        Ordering::Less => BmcaComparisonOutcome::FirstBetter {
            factor: BmcaDecisionFactor::GrandmasterIdentity,
            by_topology: false,
        },
        Ordering::Greater => BmcaComparisonOutcome::SecondBetter {
            factor: BmcaDecisionFactor::GrandmasterIdentity,
            by_topology: false,
        },
        Ordering::Equal => BmcaComparisonOutcome::Equivalent,
    }
}

pub fn compare_announce_datasets(
    first: &PtpAnnounceDataset,
    second: &PtpAnnounceDataset,
) -> BmcaComparisonOutcome {
    if first.grandmaster.grandmaster_identity != second.grandmaster.grandmaster_identity {
        return compare_grandmaster_datasets(&first.grandmaster, &second.grandmaster);
    }

    let gm_outcome = compare_grandmaster_datasets(&first.grandmaster, &second.grandmaster);
    if gm_outcome != BmcaComparisonOutcome::Equivalent {
        return gm_outcome;
    }

    match first.steps_removed.cmp(&second.steps_removed) {
        Ordering::Less => {
            return BmcaComparisonOutcome::FirstBetter {
                factor: BmcaDecisionFactor::StepsRemoved,
                by_topology: true,
            };
        }
        Ordering::Greater => {
            return BmcaComparisonOutcome::SecondBetter {
                factor: BmcaDecisionFactor::StepsRemoved,
                by_topology: true,
            };
        }
        Ordering::Equal => {}
    }

    match first.sender_port_identity.cmp(&second.sender_port_identity) {
        Ordering::Less => {
            return BmcaComparisonOutcome::FirstBetter {
                factor: BmcaDecisionFactor::SenderPortIdentity,
                by_topology: true,
            };
        }
        Ordering::Greater => {
            return BmcaComparisonOutcome::SecondBetter {
                factor: BmcaDecisionFactor::SenderPortIdentity,
                by_topology: true,
            };
        }
        Ordering::Equal => {}
    }

    match first.receiver_port_number.cmp(&second.receiver_port_number) {
        Ordering::Less => BmcaComparisonOutcome::FirstBetter {
            factor: BmcaDecisionFactor::ReceiverPortNumber,
            by_topology: true,
        },
        Ordering::Greater => BmcaComparisonOutcome::SecondBetter {
            factor: BmcaDecisionFactor::ReceiverPortNumber,
            by_topology: true,
        },
        Ordering::Equal => BmcaComparisonOutcome::Equivalent,
    }
}

pub fn announce_timeout_ns(log_announce_interval: i8, receipt_timeout: u8) -> u128 {
    let clamped_log = log_announce_interval.clamp(-7, 16);
    let interval_ns = if clamped_log >= 0 {
        NANOSECONDS_PER_SECOND << (clamped_log as u32)
    } else {
        NANOSECONDS_PER_SECOND >> ((-clamped_log) as u32)
    };
    interval_ns.saturating_mul(u128::from(receipt_timeout.max(1)))
}

pub fn is_announce_expired(dataset: &PtpAnnounceDataset, now_ns: u128) -> bool {
    let timeout = announce_timeout_ns(
        dataset.log_announce_interval,
        dataset.announce_receipt_timeout,
    );
    now_ns.saturating_sub(dataset.last_announce_rx_ns) > timeout
}

pub fn elect_best_master_clock(
    domain_number: u8,
    now_ns: u128,
    candidates: &BTreeMap<String, PtpAnnounceDataset>,
) -> Result<BmcaElectionReport, ClockDomainSpecError> {
    if domain_number > MAX_PTP_DOMAIN {
        return Err(ClockDomainSpecError::InvalidPtpDomain {
            domain: domain_number,
        });
    }
    if candidates.is_empty() {
        return Err(ClockDomainSpecError::EmptyAnnounceCandidates);
    }

    let mut seen_ports = BTreeSet::new();
    let mut eligible: Vec<(String, PtpAnnounceDataset)> = Vec::new();
    let mut excluded_nodes: BTreeMap<String, String> = BTreeMap::new();

    for (node_id, dataset) in candidates {
        if !(MIN_VALID_PORT_NUMBER..=MAX_VALID_PORT_NUMBER)
            .contains(&dataset.sender_port_identity.port_number)
        {
            return Err(ClockDomainSpecError::InvalidPortNumber {
                port_number: dataset.sender_port_identity.port_number,
            });
        }
        if !(MIN_VALID_PORT_NUMBER..=MAX_VALID_PORT_NUMBER).contains(&dataset.receiver_port_number)
        {
            return Err(ClockDomainSpecError::InvalidPortNumber {
                port_number: dataset.receiver_port_number,
            });
        }
        if !seen_ports.insert((dataset.sender_port_identity, dataset.receiver_port_number)) {
            return Err(ClockDomainSpecError::DuplicatePortIdentity {
                port_number: dataset.sender_port_identity.port_number,
            });
        }

        if dataset.domain_number != domain_number {
            excluded_nodes.insert(
                node_id.clone(),
                format!(
                    "PTP 域不匹配：候选域 {} 与目标域 {} 不一致",
                    dataset.domain_number, domain_number
                ),
            );
            continue;
        }
        if dataset.grandmaster.clock_quality.is_slave_only() {
            excluded_nodes.insert(
                node_id.clone(),
                String::from("时钟等级为 255（仅从时钟），不可参选主时钟"),
            );
            continue;
        }
        if is_announce_expired(dataset, now_ns) {
            excluded_nodes.insert(
                node_id.clone(),
                String::from("通告报文已超过接收超时窗口，已排除主时钟选举"),
            );
            continue;
        }

        eligible.push((node_id.clone(), *dataset));
    }

    if eligible.is_empty() {
        return Err(ClockDomainSpecError::NoEligibleGrandmaster);
    }

    eligible.sort_by(
        |left, right| match compare_announce_datasets(&left.1, &right.1) {
            BmcaComparisonOutcome::FirstBetter { .. } => Ordering::Less,
            BmcaComparisonOutcome::SecondBetter { .. } => Ordering::Greater,
            BmcaComparisonOutcome::Equivalent => left.0.cmp(&right.0),
        },
    );

    let winner_node_id = eligible[0].0.clone();
    let winner_dataset = eligible[0].1;

    let mut ranked_candidates = Vec::with_capacity(eligible.len());
    for index in 0..eligible.len() {
        let (ref node_id, dataset) = eligible[index];
        let port_state = if index == 0 {
            PtpPortState::Master
        } else if dataset.grandmaster.grandmaster_identity
            == winner_dataset.grandmaster.grandmaster_identity
        {
            PtpPortState::Passive
        } else {
            PtpPortState::Slave
        };

        let winning_factor_over_next = if index + 1 < eligible.len() {
            match compare_announce_datasets(&dataset, &eligible[index + 1].1) {
                BmcaComparisonOutcome::FirstBetter { factor, .. } => Some(factor),
                BmcaComparisonOutcome::SecondBetter { factor, .. } => Some(factor),
                BmcaComparisonOutcome::Equivalent => Some(BmcaDecisionFactor::Identical),
            }
        } else {
            None
        };

        ranked_candidates.push(BmcaElectionEntry {
            node_id: node_id.clone(),
            dataset,
            port_state,
            winning_factor_over_next,
        });
    }

    Ok(BmcaElectionReport {
        domain_number,
        grandmaster_node_id: winner_node_id,
        grandmaster: winner_dataset.grandmaster,
        ranked_candidates,
        excluded_nodes,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Aes67Encoding {
    L16,
    L24,
}

impl Aes67Encoding {
    pub fn bytes_per_sample(&self) -> usize {
        match self {
            Self::L16 => 2,
            Self::L24 => 3,
        }
    }

    pub fn sdp_encoding_name(&self) -> &'static str {
        match self {
            Self::L16 => "L16",
            Self::L24 => "L24",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Aes67SampleRate {
    Hz44100,
    Hz48000,
    Hz96000,
}

impl Aes67SampleRate {
    pub fn from_hz(sample_rate_hz: u32) -> Result<Self, ClockDomainSpecError> {
        match sample_rate_hz {
            44_100 => Ok(Self::Hz44100),
            48_000 => Ok(Self::Hz48000),
            96_000 => Ok(Self::Hz96000),
            other => Err(ClockDomainSpecError::UnsupportedSampleRate {
                sample_rate_hz: other,
            }),
        }
    }

    pub fn as_hz(&self) -> u32 {
        match self {
            Self::Hz44100 => 44_100,
            Self::Hz48000 => 48_000,
            Self::Hz96000 => 96_000,
        }
    }

    pub fn is_mandatory_aes67(&self) -> bool {
        matches!(self, Self::Hz48000)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Aes67PacketTime {
    Us125,
    Us250,
    Us333,
    Us1000,
    Us4000,
}

impl Aes67PacketTime {
    pub fn from_us(packet_time_us: u32) -> Result<Self, ClockDomainSpecError> {
        match packet_time_us {
            125 => Ok(Self::Us125),
            250 => Ok(Self::Us250),
            333 => Ok(Self::Us333),
            1_000 => Ok(Self::Us1000),
            4_000 => Ok(Self::Us4000),
            other => Err(ClockDomainSpecError::UnsupportedPacketTime {
                packet_time_us: other,
            }),
        }
    }

    pub fn as_us(&self) -> u32 {
        match self {
            Self::Us125 => 125,
            Self::Us250 => 250,
            Self::Us333 => 333,
            Self::Us1000 => 1_000,
            Self::Us4000 => 4_000,
        }
    }

    pub fn is_mandatory_aes67(&self) -> bool {
        matches!(self, Self::Us1000)
    }

    pub fn packets_per_second(&self) -> u32 {
        match self {
            Self::Us125 => 8_000,
            Self::Us250 => 4_000,
            Self::Us333 => 3_000,
            Self::Us1000 => 1_000,
            Self::Us4000 => 250,
        }
    }

    pub fn samples_per_channel(&self, rate: Aes67SampleRate) -> Result<u32, ClockDomainSpecError> {
        match (rate, self) {
            (Aes67SampleRate::Hz48000, Self::Us125) => Ok(6),
            (Aes67SampleRate::Hz48000, Self::Us250) => Ok(12),
            (Aes67SampleRate::Hz48000, Self::Us333) => Ok(16),
            (Aes67SampleRate::Hz48000, Self::Us1000) => Ok(48),
            (Aes67SampleRate::Hz48000, Self::Us4000) => Ok(192),
            (Aes67SampleRate::Hz96000, Self::Us125) => Ok(12),
            (Aes67SampleRate::Hz96000, Self::Us250) => Ok(24),
            (Aes67SampleRate::Hz96000, Self::Us333) => Ok(32),
            (Aes67SampleRate::Hz96000, Self::Us1000) => Ok(96),
            (Aes67SampleRate::Hz96000, Self::Us4000) => Ok(384),
            (Aes67SampleRate::Hz44100, Self::Us1000) => Ok(44),
            (Aes67SampleRate::Hz44100, Self::Us4000) => Ok(176),
            (other_rate, other_ptime) => Err(ClockDomainSpecError::IncompatibleRateAndPacketTime {
                sample_rate_hz: other_rate.as_hz(),
                packet_time_us: other_ptime.as_us(),
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Aes67ComplianceTier {
    MandatoryCore,
    OptionalLowLatency,
    OptionalExtended,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Aes67StreamProfile {
    pub sample_rate: Aes67SampleRate,
    pub encoding: Aes67Encoding,
    pub packet_time: Aes67PacketTime,
    pub channel_count: u16,
    pub rtp_payload_type: u8,
    pub multicast_ipv4: [u8; 4],
    pub dscp_media: u8,
    pub dscp_ptp: u8,
    pub max_rtp_payload_bytes: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Aes67ProfileValidationReport {
    pub compliance_tier: Aes67ComplianceTier,
    pub samples_per_channel_per_packet: u32,
    pub rtp_payload_bytes: usize,
    pub udp_payload_bytes: usize,
    pub ip_packet_bytes: usize,
    pub packets_per_second: u32,
    pub audio_bitrate_bps: u64,
    pub wire_bitrate_bps: u64,
    pub warnings: Vec<String>,
}

pub fn validate_aes67_stream_profile(
    profile: &Aes67StreamProfile,
) -> Result<Aes67ProfileValidationReport, ClockDomainSpecError> {
    if profile.channel_count == 0 {
        return Err(ClockDomainSpecError::InvalidChannelCount { channels: 0 });
    }
    if !(MIN_DYNAMIC_RTP_PAYLOAD_TYPE..=MAX_DYNAMIC_RTP_PAYLOAD_TYPE)
        .contains(&profile.rtp_payload_type)
    {
        return Err(ClockDomainSpecError::InvalidRtpPayloadType {
            payload_type: profile.rtp_payload_type,
        });
    }
    if !(224..=239).contains(&profile.multicast_ipv4[0]) {
        return Err(ClockDomainSpecError::InvalidMulticastAddress {
            octets: profile.multicast_ipv4,
        });
    }
    if profile.dscp_media > MAX_DSCP_VALUE {
        return Err(ClockDomainSpecError::InvalidDscp {
            dscp: profile.dscp_media,
        });
    }
    if profile.dscp_ptp > MAX_DSCP_VALUE {
        return Err(ClockDomainSpecError::InvalidDscp {
            dscp: profile.dscp_ptp,
        });
    }

    let samples_per_channel = profile
        .packet_time
        .samples_per_channel(profile.sample_rate)?;
    let bytes_per_sample = profile.encoding.bytes_per_sample();
    let max_bytes = if profile.max_rtp_payload_bytes == 0 {
        DEFAULT_MAX_RTP_PAYLOAD_BYTES
    } else {
        profile.max_rtp_payload_bytes
    };

    let rtp_payload_bytes = (samples_per_channel as usize)
        .checked_mul(usize::from(profile.channel_count))
        .and_then(|v| v.checked_mul(bytes_per_sample))
        .ok_or(ClockDomainSpecError::TimestampRangeOverflow)?;

    if rtp_payload_bytes > max_bytes {
        return Err(ClockDomainSpecError::PayloadExceedsMtuLimit {
            payload_bytes: rtp_payload_bytes,
            max_bytes,
        });
    }

    let udp_payload_bytes = rtp_payload_bytes + RTP_HEADER_BYTES;
    let ip_packet_bytes = udp_payload_bytes + UDP_HEADER_BYTES + IPV4_HEADER_BYTES;
    let packets_per_second = profile.packet_time.packets_per_second();

    let audio_bitrate_bps = (rtp_payload_bytes as u64)
        .saturating_mul(8)
        .saturating_mul(u64::from(packets_per_second));
    let wire_bitrate_bps = (ip_packet_bytes as u64)
        .saturating_mul(8)
        .saturating_mul(u64::from(packets_per_second));

    let mut warnings = Vec::new();
    if profile.channel_count > AES67_MANDATORY_MAX_CHANNELS {
        warnings.push(format!(
            "声道数 {} 超过 AES67 强制互通上限 {}，需确认接收端支持扩展声道配置",
            profile.channel_count, AES67_MANDATORY_MAX_CHANNELS
        ));
    }
    if profile.multicast_ipv4[0] != 239 {
        warnings.push(String::from(
            "组播地址不在 239.0.0.0/8 管理作用域段内，建议优先使用 239.69.x.x 段",
        ));
    }
    if profile.dscp_media != AES67_RECOMMENDED_DSCP_EF
        && profile.dscp_media != AES67_RECOMMENDED_DSCP_CS4
    {
        warnings.push(format!(
            "媒体流 DSCP={} 偏离 AES67 推荐值（EF=46 或 CS4=34）",
            profile.dscp_media
        ));
    }
    if profile.dscp_ptp != AES67_RECOMMENDED_DSCP_EF {
        warnings.push(format!(
            "PTP 时钟报文 DSCP={} 偏离 AES67 推荐值（EF=46）",
            profile.dscp_ptp
        ));
    }

    let compliance_tier = if profile.sample_rate.is_mandatory_aes67()
        && profile.packet_time.is_mandatory_aes67()
        && profile.channel_count <= AES67_MANDATORY_MAX_CHANNELS
    {
        Aes67ComplianceTier::MandatoryCore
    } else if matches!(
        profile.packet_time,
        Aes67PacketTime::Us125 | Aes67PacketTime::Us250 | Aes67PacketTime::Us333
    ) {
        Aes67ComplianceTier::OptionalLowLatency
    } else {
        Aes67ComplianceTier::OptionalExtended
    };

    Ok(Aes67ProfileValidationReport {
        compliance_tier,
        samples_per_channel_per_packet: samples_per_channel,
        rtp_payload_bytes,
        udp_payload_bytes,
        ip_packet_bytes,
        packets_per_second,
        audio_bitrate_bps,
        wire_bitrate_bps,
        warnings,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PtpTimestamp {
    pub seconds: u64,
    pub nanoseconds: u32,
}

impl PtpTimestamp {
    pub fn new(seconds: u64, nanoseconds: u32) -> Result<Self, ClockDomainSpecError> {
        if nanoseconds >= NANOSECONDS_PER_SECOND_U32 {
            return Err(ClockDomainSpecError::InvalidNanoseconds { nanoseconds });
        }
        Ok(Self {
            seconds,
            nanoseconds,
        })
    }

    pub fn to_total_nanoseconds(&self) -> u128 {
        u128::from(self.seconds) * NANOSECONDS_PER_SECOND + u128::from(self.nanoseconds)
    }

    pub fn from_total_nanoseconds(total_ns: u128) -> Result<Self, ClockDomainSpecError> {
        let secs = total_ns / NANOSECONDS_PER_SECOND;
        let nanos = (total_ns % NANOSECONDS_PER_SECOND) as u32;
        let seconds =
            u64::try_from(secs).map_err(|_| ClockDomainSpecError::TimestampRangeOverflow)?;
        Ok(Self {
            seconds,
            nanoseconds: nanos,
        })
    }

    pub fn to_utc_seconds(&self, current_utc_offset_secs: i16) -> i128 {
        i128::from(self.seconds) - i128::from(current_utc_offset_secs)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RtpAlignmentConfig {
    pub sample_rate: Aes67SampleRate,
    pub media_clock_offset: u32,
    pub link_offset_samples: i32,
    pub warn_phase_error_ns: u64,
    pub max_phase_error_ns: u64,
    pub max_drift_ppm: u32,
}

impl RtpAlignmentConfig {
    pub fn validate(&self) -> Result<(), ClockDomainSpecError> {
        if self.max_phase_error_ns == 0 {
            return Err(ClockDomainSpecError::InvalidToleranceConfig {
                reason: String::from("最大允许相位误差阈值必须大于 0 纳秒"),
            });
        }
        if self.warn_phase_error_ns > self.max_phase_error_ns {
            return Err(ClockDomainSpecError::InvalidToleranceConfig {
                reason: String::from("预警相位误差阈值不得大于最大允许相位误差阈值"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RtpAlignmentStatus {
    Locked,
    WithinToleranceWithWarning,
    OutOfTolerance,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RtpTimestampAlignmentReport {
    pub ptp_timestamp: PtpTimestamp,
    pub reference_rtp_timestamp: u32,
    pub observed_rtp_timestamp: u32,
    pub offset_samples: i32,
    pub offset_nanoseconds: i64,
    pub wrap_around_cycles: u64,
    pub status: RtpAlignmentStatus,
    pub diagnostic: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RtpClockDriftReport {
    pub elapsed_ptp_ns: u128,
    pub nominal_delta_samples: u64,
    pub observed_delta_samples: u32,
    pub sample_slip: i64,
    pub drift_milli_ppm: i64,
    pub within_limit: bool,
    pub diagnostic: String,
}

pub fn compute_reference_rtp_timestamp(
    ptp_ts: PtpTimestamp,
    sample_rate: Aes67SampleRate,
    media_clock_offset: u32,
    link_offset_samples: i32,
) -> Result<(u32, u64), ClockDomainSpecError> {
    if ptp_ts.nanoseconds >= NANOSECONDS_PER_SECOND_U32 {
        return Err(ClockDomainSpecError::InvalidNanoseconds {
            nanoseconds: ptp_ts.nanoseconds,
        });
    }

    let rate_u128 = u128::from(sample_rate.as_hz());
    let whole_sec_samples = u128::from(ptp_ts.seconds)
        .checked_mul(rate_u128)
        .ok_or(ClockDomainSpecError::TimestampRangeOverflow)?;
    let sub_sec_samples = (u128::from(ptp_ts.nanoseconds) * rate_u128) / NANOSECONDS_PER_SECOND;
    let total_samples = whole_sec_samples
        .checked_add(sub_sec_samples)
        .ok_or(ClockDomainSpecError::TimestampRangeOverflow)?;

    let wrap_around_cycles = u64::try_from(total_samples >> 32)
        .map_err(|_| ClockDomainSpecError::TimestampRangeOverflow)?;
    let base_rtp = (total_samples & 0xFFFF_FFFF) as u32;
    let with_media_offset = base_rtp.wrapping_add(media_clock_offset);
    let reference_rtp = if link_offset_samples >= 0 {
        with_media_offset.wrapping_add(link_offset_samples as u32)
    } else {
        with_media_offset.wrapping_sub(link_offset_samples.unsigned_abs())
    };

    Ok((reference_rtp, wrap_around_cycles))
}

pub fn verify_rtp_timestamp_alignment(
    ptp_ts: PtpTimestamp,
    observed_rtp_timestamp: u32,
    config: &RtpAlignmentConfig,
) -> Result<RtpTimestampAlignmentReport, ClockDomainSpecError> {
    config.validate()?;
    let (reference_rtp_timestamp, wrap_around_cycles) = compute_reference_rtp_timestamp(
        ptp_ts,
        config.sample_rate,
        config.media_clock_offset,
        config.link_offset_samples,
    )?;

    let offset_samples = observed_rtp_timestamp.wrapping_sub(reference_rtp_timestamp) as i32;
    let rate_i128 = i128::from(config.sample_rate.as_hz());
    let offset_ns_i128 =
        (i128::from(offset_samples) * (NANOSECONDS_PER_SECOND as i128)) / rate_i128;
    let offset_nanoseconds =
        i64::try_from(offset_ns_i128).map_err(|_| ClockDomainSpecError::TimestampRangeOverflow)?;
    let abs_offset_ns = offset_nanoseconds.unsigned_abs();

    let (status, diagnostic) = if abs_offset_ns <= config.warn_phase_error_ns {
        (
            RtpAlignmentStatus::Locked,
            format!(
                "RTP 时间戳与 PTP 纪元已锁定对齐：偏移 {offset_samples} 采样点（{offset_nanoseconds} 纳秒）"
            ),
        )
    } else if abs_offset_ns <= config.max_phase_error_ns {
        (
            RtpAlignmentStatus::WithinToleranceWithWarning,
            format!(
                "RTP 时间戳处于容差预警区间：偏移 {offset_samples} 采样点（{offset_nanoseconds} 纳秒），预警阈值 {} 纳秒",
                config.warn_phase_error_ns
            ),
        )
    } else {
        (
            RtpAlignmentStatus::OutOfTolerance,
            format!(
                "RTP 时间戳偏移超限：偏移 {offset_samples} 采样点（{offset_nanoseconds} 纳秒），超过最大允许阈值 {} 纳秒",
                config.max_phase_error_ns
            ),
        )
    };

    Ok(RtpTimestampAlignmentReport {
        ptp_timestamp: ptp_ts,
        reference_rtp_timestamp,
        observed_rtp_timestamp,
        offset_samples,
        offset_nanoseconds,
        wrap_around_cycles,
        status,
        diagnostic,
    })
}

pub fn evaluate_rtp_clock_drift(
    first_ptp: PtpTimestamp,
    first_rtp: u32,
    second_ptp: PtpTimestamp,
    second_rtp: u32,
    config: &RtpAlignmentConfig,
) -> Result<RtpClockDriftReport, ClockDomainSpecError> {
    config.validate()?;
    if first_ptp.nanoseconds >= NANOSECONDS_PER_SECOND_U32 {
        return Err(ClockDomainSpecError::InvalidNanoseconds {
            nanoseconds: first_ptp.nanoseconds,
        });
    }
    if second_ptp.nanoseconds >= NANOSECONDS_PER_SECOND_U32 {
        return Err(ClockDomainSpecError::InvalidNanoseconds {
            nanoseconds: second_ptp.nanoseconds,
        });
    }

    let t1 = first_ptp.to_total_nanoseconds();
    let t2 = second_ptp.to_total_nanoseconds();
    if t2 <= t1 {
        return Err(ClockDomainSpecError::NonPositiveTimeDelta);
    }

    let elapsed_ptp_ns = t2 - t1;
    let rate_u128 = u128::from(config.sample_rate.as_hz());
    let nominal_delta_u128 = elapsed_ptp_ns
        .checked_mul(rate_u128)
        .map(|v| (v + (NANOSECONDS_PER_SECOND / 2)) / NANOSECONDS_PER_SECOND)
        .ok_or(ClockDomainSpecError::TimestampRangeOverflow)?;
    let nominal_delta_samples = u64::try_from(nominal_delta_u128)
        .map_err(|_| ClockDomainSpecError::TimestampRangeOverflow)?;

    let observed_delta_samples = second_rtp.wrapping_sub(first_rtp);
    let sample_slip = i64::from(observed_delta_samples) - (nominal_delta_samples as i64);

    let drift_milli_ppm = if nominal_delta_samples == 0 {
        0
    } else {
        let scaled = i128::from(sample_slip)
            .checked_mul(1_000_000_000)
            .ok_or(ClockDomainSpecError::TimestampRangeOverflow)?
            / i128::from(nominal_delta_samples);
        i64::try_from(scaled).map_err(|_| ClockDomainSpecError::TimestampRangeOverflow)?
    };

    let limit_milli_ppm = u64::from(config.max_drift_ppm).saturating_mul(1_000);
    let within_limit = drift_milli_ppm.unsigned_abs() <= limit_milli_ppm;
    let diagnostic = if within_limit {
        format!(
            "时钟漂移在允许范围内：采样滑移 {sample_slip} 点，漂移率 {drift_milli_ppm} 毫 ppm（上限 {limit_milli_ppm} 毫 ppm）"
        )
    } else {
        format!(
            "时钟漂移超出上限：采样滑移 {sample_slip} 点，漂移率 {drift_milli_ppm} 毫 ppm，超过上限 {limit_milli_ppm} 毫 ppm"
        )
    };

    Ok(RtpClockDriftReport {
        elapsed_ptp_ns,
        nominal_delta_samples,
        observed_delta_samples,
        sample_slip,
        drift_milli_ppm,
        within_limit,
        diagnostic,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Aes67ClockDomainVerificationSummary {
    pub bmca: BmcaElectionReport,
    pub media_profile: Aes67ProfileValidationReport,
    pub rtp_alignment: RtpTimestampAlignmentReport,
    pub is_synchronized_ready: bool,
}

pub fn verify_aes67_clock_domain_snapshot(
    domain_number: u8,
    now_ns: u128,
    candidates: &BTreeMap<String, PtpAnnounceDataset>,
    stream_profile: &Aes67StreamProfile,
    ptp_timestamp: PtpTimestamp,
    observed_rtp_timestamp: u32,
    alignment_config: &RtpAlignmentConfig,
) -> Result<Aes67ClockDomainVerificationSummary, ClockDomainSpecError> {
    let bmca = elect_best_master_clock(domain_number, now_ns, candidates)?;
    let media_profile = validate_aes67_stream_profile(stream_profile)?;
    let rtp_alignment =
        verify_rtp_timestamp_alignment(ptp_timestamp, observed_rtp_timestamp, alignment_config)?;
    let is_synchronized_ready = !matches!(rtp_alignment.status, RtpAlignmentStatus::OutOfTolerance);

    Ok(Aes67ClockDomainVerificationSummary {
        bmca,
        media_profile,
        rtp_alignment,
        is_synchronized_ready,
    })
}

#[cfg(test)]
mod tests;

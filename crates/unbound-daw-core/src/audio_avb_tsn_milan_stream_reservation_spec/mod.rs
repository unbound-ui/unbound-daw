use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const DEFAULT_LINK_SPEED_BPS: u64 = 1_000_000_000;
const DEFAULT_MAX_SR_BANDWIDTH_PERCENT: u8 = 75;
const MAX_ALLOWED_SR_BANDWIDTH_PERCENT: u8 = 75;
const CLASS_A_MAX_TRANSIT_TIME_US: u32 = 2_000;
const CLASS_A_OBSERVATION_INTERVAL_US: u32 = 125;
const CLASS_A_PACKETS_PER_SECOND: u32 = 8_000;
const CLASS_A_DEFAULT_PCP: u8 = 3;
const CLASS_B_MAX_TRANSIT_TIME_US: u32 = 50_000;
const CLASS_B_OBSERVATION_INTERVAL_US: u32 = 250;
const CLASS_B_PACKETS_PER_SECOND: u32 = 4_000;
const CLASS_B_DEFAULT_PCP: u8 = 2;
const ETHERNET_L2_VLAN_HEADER_BYTES: u32 = 18;
const ETHERNET_FCS_BYTES: u32 = 4;
const ETHERNET_L1_PREAMBLE_IFG_BYTES: u32 = 20;
const ETHERNET_MIN_L2_FRAME_BYTES: u32 = 64;
const AVTP_AAF_HEADER_BYTES: u32 = 24;
const DEFAULT_MAX_ETH_PAYLOAD_BYTES: u32 = 1_500;
const MAX_CHANNELS_PER_STREAM: u16 = 64;
const MIN_VLAN_ID: u16 = 1;
const MAX_VLAN_ID: u16 = 4_094;
const DEFAULT_GPTP_DOMAIN: u8 = 0;
const DEFAULT_MAX_PHASE_OFFSET_NS: u64 = 1_000;
const DEFAULT_MAX_FREQUENCY_OFFSET_PPB: u32 = 100;
const DEFAULT_MAX_PATH_DELAY_NS: u64 = 800;
const DEFAULT_MAX_MISSED_SYNCS: u32 = 3;
const DEFAULT_MAX_PRESENTATION_OVERHEAD_NS: u64 = 2_000_000;
const DEFAULT_MAX_RECONNECT_ATTEMPTS: u32 = 5;
const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_64_PRIME: u64 = 0x00000100000001b3;

pub fn default_link_speed_bps() -> u64 {
    DEFAULT_LINK_SPEED_BPS
}

pub fn default_max_sr_bandwidth_percent() -> u8 {
    DEFAULT_MAX_SR_BANDWIDTH_PERCENT
}

pub fn class_a_max_transit_time_us() -> u32 {
    CLASS_A_MAX_TRANSIT_TIME_US
}

pub fn class_b_max_transit_time_us() -> u32 {
    CLASS_B_MAX_TRANSIT_TIME_US
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StreamId {
    mac: [u8; 6],
    unique_id: u16,
}

impl StreamId {
    pub fn from_mac_and_unique_id(mac: [u8; 6], unique_id: u16) -> Result<Self, ReservationError> {
        if mac == [0; 6] {
            return Err(ReservationError::InvalidStreamId(
                "流标识中的网卡地址不能全为零".to_string(),
            ));
        }
        if (mac[0] & 0x01) != 0 {
            return Err(ReservationError::InvalidStreamId(
                "流标识的源网卡地址不能为组播地址".to_string(),
            ));
        }
        Ok(Self { mac, unique_id })
    }

    pub fn from_u64(raw: u64) -> Result<Self, ReservationError> {
        let bytes = raw.to_be_bytes();
        let mac = [bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5]];
        let unique_id = u16::from_be_bytes([bytes[6], bytes[7]]);
        Self::from_mac_and_unique_id(mac, unique_id)
    }

    pub fn to_u64(&self) -> u64 {
        let mut bytes = [0u8; 8];
        bytes[0..6].copy_from_slice(&self.mac);
        let uid = self.unique_id.to_be_bytes();
        bytes[6] = uid[0];
        bytes[7] = uid[1];
        u64::from_be_bytes(bytes)
    }

    pub fn mac_address(&self) -> [u8; 6] {
        self.mac
    }

    pub fn unique_id(&self) -> u16 {
        self.unique_id
    }

    pub fn format_canonical(&self) -> String {
        format!(
            "{:02X}:{:02X}:{:02X}:{:02X}:{:02X}:{:02X}:{:04X}",
            self.mac[0],
            self.mac[1],
            self.mac[2],
            self.mac[3],
            self.mac[4],
            self.mac[5],
            self.unique_id
        )
    }
}

impl fmt::Display for StreamId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.format_canonical())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AafSampleRate {
    Hz44100,
    Hz48000,
    Hz88200,
    Hz96000,
    Hz176400,
    Hz192000,
}

impl AafSampleRate {
    pub fn hz(&self) -> u32 {
        match self {
            Self::Hz44100 => 44_100,
            Self::Hz48000 => 48_000,
            Self::Hz88200 => 88_200,
            Self::Hz96000 => 96_000,
            Self::Hz176400 => 176_400,
            Self::Hz192000 => 192_000,
        }
    }

    pub fn from_hz(hz: u32) -> Result<Self, ReservationError> {
        match hz {
            44_100 => Ok(Self::Hz44100),
            48_000 => Ok(Self::Hz48000),
            88_200 => Ok(Self::Hz88200),
            96_000 => Ok(Self::Hz96000),
            176_400 => Ok(Self::Hz176400),
            192_000 => Ok(Self::Hz192000),
            _ => Err(ReservationError::InvalidAafFormat(format!(
                "不支持的音频采样率：{} Hz",
                hz
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AafSampleFormat {
    Pcm24Bit,
    Float32,
}

impl AafSampleFormat {
    pub fn bit_depth(&self) -> u8 {
        match self {
            Self::Pcm24Bit => 24,
            Self::Float32 => 32,
        }
    }

    pub fn container_bytes_per_sample(&self) -> u32 {
        match self {
            Self::Pcm24Bit => 4,
            Self::Float32 => 4,
        }
    }

    pub fn aaf_format_code(&self) -> u8 {
        match self {
            Self::Float32 => 0x01,
            Self::Pcm24Bit => 0x02,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SrClass {
    ClassA,
    ClassB,
}

impl SrClass {
    pub fn max_transit_time_us(&self) -> u32 {
        match self {
            Self::ClassA => CLASS_A_MAX_TRANSIT_TIME_US,
            Self::ClassB => CLASS_B_MAX_TRANSIT_TIME_US,
        }
    }

    pub fn observation_interval_us(&self) -> u32 {
        match self {
            Self::ClassA => CLASS_A_OBSERVATION_INTERVAL_US,
            Self::ClassB => CLASS_B_OBSERVATION_INTERVAL_US,
        }
    }

    pub fn packets_per_second(&self) -> u32 {
        match self {
            Self::ClassA => CLASS_A_PACKETS_PER_SECOND,
            Self::ClassB => CLASS_B_PACKETS_PER_SECOND,
        }
    }

    pub fn default_pcp(&self) -> u8 {
        match self {
            Self::ClassA => CLASS_A_DEFAULT_PCP,
            Self::ClassB => CLASS_B_DEFAULT_PCP,
        }
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::ClassA => "A 类流（2ms / 8kHz）",
            Self::ClassB => "B 类流（50ms / 4kHz）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LatencyBudget {
    pub sr_class: SrClass,
    pub hop_count: u8,
    pub max_transit_time_us: u32,
    pub observation_interval_us: u32,
    pub packetization_latency_us: u32,
    pub per_hop_budget_us: u32,
    pub total_budget_us: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AafStreamFormat {
    pub sample_rate: AafSampleRate,
    pub sample_format: AafSampleFormat,
    pub channels: u16,
    pub samples_per_frame: u16,
    pub sr_class: SrClass,
}

impl AafStreamFormat {
    pub fn recommended_samples_per_frame(sample_rate: AafSampleRate, sr_class: SrClass) -> u16 {
        let fps = sr_class.packets_per_second();
        let hz = sample_rate.hz();
        let exact = hz / fps;
        if hz % fps == 0 {
            exact as u16
        } else {
            (exact + 1) as u16
        }
    }

    pub fn validate(&self, max_eth_payload_bytes: u32) -> Result<(), ReservationError> {
        if self.channels == 0 || self.channels > MAX_CHANNELS_PER_STREAM {
            return Err(ReservationError::InvalidAafFormat(format!(
                "音频通道数无效：{}，允许范围为 1 至 {}",
                self.channels, MAX_CHANNELS_PER_STREAM
            )));
        }
        if self.samples_per_frame == 0 {
            return Err(ReservationError::InvalidAafFormat(
                "每包采样数不能为零".to_string(),
            ));
        }
        let target_samples = Self::recommended_samples_per_frame(self.sample_rate, self.sr_class);
        if self.samples_per_frame != target_samples {
            return Err(ReservationError::InvalidAafFormat(format!(
                "每包采样数 {} 与 {} 在 {} Hz 下的标准值 {} 不匹配",
                self.samples_per_frame,
                self.sr_class.label_zh(),
                self.sample_rate.hz(),
                target_samples
            )));
        }
        let eth_payload = self.avtp_payload_total_bytes();
        if eth_payload > max_eth_payload_bytes {
            return Err(ReservationError::FrameSizeExceeded {
                actual_bytes: eth_payload,
                limit_bytes: max_eth_payload_bytes,
            });
        }
        Ok(())
    }

    pub fn audio_payload_bytes(&self) -> u32 {
        u32::from(self.channels)
            * u32::from(self.samples_per_frame)
            * self.sample_format.container_bytes_per_sample()
    }

    pub fn avtp_payload_total_bytes(&self) -> u32 {
        AVTP_AAF_HEADER_BYTES + self.audio_payload_bytes()
    }

    pub fn l2_frame_bytes(&self) -> u32 {
        let raw =
            ETHERNET_L2_VLAN_HEADER_BYTES + self.avtp_payload_total_bytes() + ETHERNET_FCS_BYTES;
        if raw < ETHERNET_MIN_L2_FRAME_BYTES {
            ETHERNET_MIN_L2_FRAME_BYTES
        } else {
            raw
        }
    }

    pub fn wire_frame_bytes(&self) -> u32 {
        self.l2_frame_bytes() + ETHERNET_L1_PREAMBLE_IFG_BYTES
    }

    pub fn frames_per_second(&self) -> u32 {
        self.sr_class.packets_per_second()
    }

    pub fn bandwidth_bps(&self) -> u64 {
        u64::from(self.wire_frame_bytes()) * 8 * u64::from(self.frames_per_second())
    }

    pub fn latency_budget(&self, hop_count: u8) -> Result<LatencyBudget, ReservationError> {
        if hop_count == 0 {
            return Err(ReservationError::InvalidConfiguration(
                "网络跳数必须大于零".to_string(),
            ));
        }
        let max_transit_time_us = self.sr_class.max_transit_time_us();
        let observation_interval_us = self.sr_class.observation_interval_us();
        let packetization_latency_us = ((u64::from(self.samples_per_frame) * 1_000_000)
            / u64::from(self.sample_rate.hz())) as u32;
        let per_hop_budget_us = max_transit_time_us / u32::from(hop_count);
        let total_budget_us = max_transit_time_us + packetization_latency_us;
        Ok(LatencyBudget {
            sr_class: self.sr_class,
            hop_count,
            max_transit_time_us,
            observation_interval_us,
            packetization_latency_us,
            per_hop_budget_us,
            total_budget_us,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NetworkPlane {
    Primary,
    Secondary,
}

impl NetworkPlane {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Primary => "主网平面",
            Self::Secondary => "备网平面",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ReservationState {
    Idle,
    TalkerAdvertise,
    ListenerAskingFailed,
    ListenerReady,
    ReservationActive,
    ReservationFailed,
    Disconnected,
    Reconnecting,
}

impl ReservationState {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Idle => "空闲",
            Self::TalkerAdvertise => "发送端通告中",
            Self::ListenerAskingFailed => "接收端请求失败",
            Self::ListenerReady => "接收端就绪",
            Self::ReservationActive => "预留已生效",
            Self::ReservationFailed => "预留失败",
            Self::Disconnected => "链路已断开",
            Self::Reconnecting => "重连恢复中",
        }
    }

    pub fn is_operational(&self) -> bool {
        matches!(self, Self::ReservationActive)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MsrpEvent {
    AdvertiseTalker,
    AttachListenerReady,
    AttachListenerAskingFailed,
    ConfirmReservation,
    RejectReservation,
    LinkLost,
    BeginReconnect,
    ReconnectSucceeded,
    Teardown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkAdmissionConfig {
    pub link_speed_bps: u64,
    pub max_sr_bandwidth_percent: u8,
    pub max_class_a_percent: u8,
    pub max_class_b_percent: u8,
    pub max_eth_payload_bytes: u32,
    pub max_reconnect_attempts: u32,
}

impl Default for LinkAdmissionConfig {
    fn default() -> Self {
        Self {
            link_speed_bps: DEFAULT_LINK_SPEED_BPS,
            max_sr_bandwidth_percent: DEFAULT_MAX_SR_BANDWIDTH_PERCENT,
            max_class_a_percent: DEFAULT_MAX_SR_BANDWIDTH_PERCENT,
            max_class_b_percent: DEFAULT_MAX_SR_BANDWIDTH_PERCENT,
            max_eth_payload_bytes: DEFAULT_MAX_ETH_PAYLOAD_BYTES,
            max_reconnect_attempts: DEFAULT_MAX_RECONNECT_ATTEMPTS,
        }
    }
}

impl LinkAdmissionConfig {
    pub fn validate(&self) -> Result<(), ReservationError> {
        if self.link_speed_bps == 0 {
            return Err(ReservationError::InvalidConfiguration(
                "链路总带宽不能为零".to_string(),
            ));
        }
        if self.max_sr_bandwidth_percent == 0
            || self.max_sr_bandwidth_percent > MAX_ALLOWED_SR_BANDWIDTH_PERCENT
        {
            return Err(ReservationError::InvalidConfiguration(format!(
                "流预留总占比上限 {}% 超出规范允许范围（1% 至 {}%）",
                self.max_sr_bandwidth_percent, MAX_ALLOWED_SR_BANDWIDTH_PERCENT
            )));
        }
        if self.max_class_a_percent == 0 || self.max_class_a_percent > self.max_sr_bandwidth_percent
        {
            return Err(ReservationError::InvalidConfiguration(format!(
                "A 类流预留占比上限 {}% 必须位于 1% 至总上限 {}% 之间",
                self.max_class_a_percent, self.max_sr_bandwidth_percent
            )));
        }
        if self.max_class_b_percent == 0 || self.max_class_b_percent > self.max_sr_bandwidth_percent
        {
            return Err(ReservationError::InvalidConfiguration(format!(
                "B 类流预留占比上限 {}% 必须位于 1% 至总上限 {}% 之间",
                self.max_class_b_percent, self.max_sr_bandwidth_percent
            )));
        }
        if self.max_eth_payload_bytes < AVTP_AAF_HEADER_BYTES + 4
            || self.max_eth_payload_bytes > DEFAULT_MAX_ETH_PAYLOAD_BYTES
        {
            return Err(ReservationError::InvalidConfiguration(format!(
                "单帧负载上限 {} 字节不在有效以太网范围内",
                self.max_eth_payload_bytes
            )));
        }
        if self.max_reconnect_attempts == 0 {
            return Err(ReservationError::InvalidConfiguration(
                "最大重连尝试次数必须大于零".to_string(),
            ));
        }
        Ok(())
    }

    pub fn max_sr_bandwidth_bps(&self) -> u64 {
        (self.link_speed_bps / 100) * u64::from(self.max_sr_bandwidth_percent)
    }

    pub fn max_class_bandwidth_bps(&self, sr_class: SrClass) -> u64 {
        let pct = match sr_class {
            SrClass::ClassA => self.max_class_a_percent,
            SrClass::ClassB => self.max_class_b_percent,
        };
        (self.link_speed_bps / 100) * u64::from(pct)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamReservationSpec {
    pub stream_id: StreamId,
    pub stream_name: String,
    pub format: AafStreamFormat,
    pub vlan_id: u16,
    pub priority_code_point: u8,
    pub presentation_time_offset_ns: u64,
    pub network_plane: NetworkPlane,
}

impl StreamReservationSpec {
    pub fn validate(&self, max_eth_payload_bytes: u32) -> Result<(), ReservationError> {
        if self.stream_name.trim().is_empty() {
            return Err(ReservationError::InvalidConfiguration(
                "音频流名称不能为空".to_string(),
            ));
        }
        if self.vlan_id < MIN_VLAN_ID || self.vlan_id > MAX_VLAN_ID {
            return Err(ReservationError::InvalidConfiguration(format!(
                "虚拟局域网编号 {} 无效，必须在 {} 至 {} 之间",
                self.vlan_id, MIN_VLAN_ID, MAX_VLAN_ID
            )));
        }
        let target_pcp = self.format.sr_class.default_pcp();
        if self.priority_code_point != target_pcp {
            return Err(ReservationError::InvalidConfiguration(format!(
                "流优先级代码点 {} 与 {} 要求的优先级 {} 不一致",
                self.priority_code_point,
                self.format.sr_class.label_zh(),
                target_pcp
            )));
        }
        self.format.validate(max_eth_payload_bytes)?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReservedStreamRecord {
    pub spec: StreamReservationSpec,
    pub state: ReservationState,
    pub bandwidth_bps: u64,
    pub wire_frame_bytes: u32,
    pub frames_per_second: u32,
    pub reconnect_attempts: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BandwidthAllocationSummary {
    pub link_speed_bps: u64,
    pub max_sr_bandwidth_bps: u64,
    pub class_a_reserved_bps: u64,
    pub class_b_reserved_bps: u64,
    pub total_reserved_bps: u64,
    pub remaining_sr_bandwidth_bps: u64,
    pub utilization_basis_points: u32,
    pub active_stream_count: usize,
    pub total_stream_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RedundantStreamPair {
    pub pair_id: String,
    pub primary_stream_id: StreamId,
    pub secondary_stream_id: StreamId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RedundancyHealth {
    BothActive,
    DegradedPrimaryOnly,
    DegradedSecondaryOnly,
    BothDown,
}

impl RedundancyHealth {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::BothActive => "双网全冗余正常",
            Self::DegradedPrimaryOnly => "降级运行（仅主网在线）",
            Self::DegradedSecondaryOnly => "降级运行（仅备网在线）",
            Self::BothDown => "双网冗余全部中断",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RedundantPairAudit {
    pub pair_id: String,
    pub primary_stream_id: StreamId,
    pub secondary_stream_id: StreamId,
    pub health: RedundancyHealth,
    pub presentation_offset_delta_ns: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GptpClockStatus {
    pub domain_number: u8,
    pub grandmaster_id: u64,
    pub phase_offset_ns: i64,
    pub frequency_offset_ppb: i32,
    pub path_delay_ns: u64,
    pub as_capable: bool,
    pub sync_locked: bool,
    pub consecutive_missed_syncs: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GptpAuditPolicy {
    pub target_domain_number: u8,
    pub max_phase_offset_ns: u64,
    pub max_frequency_offset_ppb: u32,
    pub max_path_delay_ns: u64,
    pub max_missed_syncs: u32,
    pub max_presentation_overhead_ns: u64,
    pub max_redundant_presentation_delta_ns: u64,
}

impl Default for GptpAuditPolicy {
    fn default() -> Self {
        Self {
            target_domain_number: DEFAULT_GPTP_DOMAIN,
            max_phase_offset_ns: DEFAULT_MAX_PHASE_OFFSET_NS,
            max_frequency_offset_ppb: DEFAULT_MAX_FREQUENCY_OFFSET_PPB,
            max_path_delay_ns: DEFAULT_MAX_PATH_DELAY_NS,
            max_missed_syncs: DEFAULT_MAX_MISSED_SYNCS,
            max_presentation_overhead_ns: DEFAULT_MAX_PRESENTATION_OVERHEAD_NS,
            max_redundant_presentation_delta_ns: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GptpHealthLevel {
    LockedHealthy,
    DegradedWarning,
    UnlockedFault,
}

impl GptpHealthLevel {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::LockedHealthy => "锁相健康",
            Self::DegradedWarning => "同步降级告警",
            Self::UnlockedFault => "时钟失锁故障",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GptpAuditResult {
    pub health: GptpHealthLevel,
    pub issues: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamReservationAuditReport {
    pub bandwidth: BandwidthAllocationSummary,
    pub stream_states: BTreeMap<StreamId, ReservationState>,
    pub redundant_pairs: BTreeMap<String, RedundantPairAudit>,
    pub gptp_audit: GptpAuditResult,
    pub presentation_time_issues: BTreeMap<StreamId, String>,
    pub fnv1a_64_digest: u64,
    pub digest_hex: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReservationError {
    InvalidStreamId(String),
    InvalidAafFormat(String),
    InvalidConfiguration(String),
    FrameSizeExceeded {
        actual_bytes: u32,
        limit_bytes: u32,
    },
    DuplicateStreamId(StreamId),
    StreamNotFound(StreamId),
    BandwidthExceeded {
        stream_id: StreamId,
        requested_bps: u64,
        available_bps: u64,
        scope: String,
    },
    InvalidStateTransition {
        stream_id: StreamId,
        from: ReservationState,
        event: String,
    },
    ReconnectLimitExceeded {
        stream_id: StreamId,
        attempts: u32,
        limit: u32,
    },
    RedundancyPairingError(String),
}

impl fmt::Display for ReservationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidStreamId(msg) => write!(f, "流标识校验失败：{}", msg),
            Self::InvalidAafFormat(msg) => write!(f, "音频流格式校验失败：{}", msg),
            Self::InvalidConfiguration(msg) => write!(f, "预留配置参数无效：{}", msg),
            Self::FrameSizeExceeded {
                actual_bytes,
                limit_bytes,
            } => write!(
                f,
                "单帧负载 {} 字节超出以太网最大负载上限 {} 字节",
                actual_bytes, limit_bytes
            ),
            Self::DuplicateStreamId(id) => write!(f, "检测到重复流标识冲突：{}", id),
            Self::StreamNotFound(id) => write!(f, "未找到指定音频流：{}", id),
            Self::BandwidthExceeded {
                stream_id,
                requested_bps,
                available_bps,
                scope,
            } => write!(
                f,
                "流 {} 申请带宽 {} bps 超出{}剩余可用额度 {} bps",
                stream_id, requested_bps, scope, available_bps
            ),
            Self::InvalidStateTransition {
                stream_id,
                from,
                event,
            } => write!(
                f,
                "流 {} 当前处于「{}」状态，不允许执行事件「{}」",
                stream_id,
                from.label_zh(),
                event
            ),
            Self::ReconnectLimitExceeded {
                stream_id,
                attempts,
                limit,
            } => write!(
                f,
                "流 {} 重连次数（{} 次）已达上限（{} 次），拒绝继续重连",
                stream_id, attempts, limit
            ),
            Self::RedundancyPairingError(msg) => write!(f, "双网冗余配对校验失败：{}", msg),
        }
    }
}

impl std::error::Error for ReservationError {}

pub struct MsrpAdmissionController {
    config: LinkAdmissionConfig,
    streams: BTreeMap<StreamId, ReservedStreamRecord>,
    redundant_pairs: BTreeMap<String, RedundantStreamPair>,
    paired_streams: BTreeSet<StreamId>,
    rejected_reservation_count: u64,
}

impl MsrpAdmissionController {
    pub fn new(config: LinkAdmissionConfig) -> Result<Self, ReservationError> {
        config.validate()?;
        Ok(Self {
            config,
            streams: BTreeMap::new(),
            redundant_pairs: BTreeMap::new(),
            paired_streams: BTreeSet::new(),
            rejected_reservation_count: 0,
        })
    }

    pub fn config(&self) -> &LinkAdmissionConfig {
        &self.config
    }

    pub fn rejected_reservation_count(&self) -> u64 {
        self.rejected_reservation_count
    }

    pub fn stream(&self, stream_id: StreamId) -> Option<&ReservedStreamRecord> {
        self.streams.get(&stream_id)
    }

    pub fn streams(&self) -> &BTreeMap<StreamId, ReservedStreamRecord> {
        &self.streams
    }

    pub fn register_stream(
        &mut self,
        spec: StreamReservationSpec,
    ) -> Result<&ReservedStreamRecord, ReservationError> {
        if self.streams.contains_key(&spec.stream_id) {
            return Err(ReservationError::DuplicateStreamId(spec.stream_id));
        }
        spec.validate(self.config.max_eth_payload_bytes)?;

        let requested_bps = spec.format.bandwidth_bps();
        let summary = self.bandwidth_summary();
        let class_limit_bps = self.config.max_class_bandwidth_bps(spec.format.sr_class);
        let class_used_bps = match spec.format.sr_class {
            SrClass::ClassA => summary.class_a_reserved_bps,
            SrClass::ClassB => summary.class_b_reserved_bps,
        };
        if class_used_bps.saturating_add(requested_bps) > class_limit_bps {
            self.rejected_reservation_count += 1;
            return Err(ReservationError::BandwidthExceeded {
                stream_id: spec.stream_id,
                requested_bps,
                available_bps: class_limit_bps.saturating_sub(class_used_bps),
                scope: spec.format.sr_class.label_zh().to_string(),
            });
        }
        if summary.total_reserved_bps.saturating_add(requested_bps) > summary.max_sr_bandwidth_bps {
            self.rejected_reservation_count += 1;
            return Err(ReservationError::BandwidthExceeded {
                stream_id: spec.stream_id,
                requested_bps,
                available_bps: summary.remaining_sr_bandwidth_bps,
                scope: "流预留总带宽池".to_string(),
            });
        }

        let stream_id = spec.stream_id;
        let wire_frame_bytes = spec.format.wire_frame_bytes();
        let frames_per_second = spec.format.frames_per_second();
        let record = ReservedStreamRecord {
            spec,
            state: ReservationState::TalkerAdvertise,
            bandwidth_bps: requested_bps,
            wire_frame_bytes,
            frames_per_second,
            reconnect_attempts: 0,
        };
        self.streams.insert(stream_id, record);
        self.streams
            .get(&stream_id)
            .ok_or(ReservationError::StreamNotFound(stream_id))
    }

    pub fn transition_stream(
        &mut self,
        stream_id: StreamId,
        event: MsrpEvent,
    ) -> Result<ReservationState, ReservationError> {
        let max_attempts = self.config.max_reconnect_attempts;
        let record = self
            .streams
            .get_mut(&stream_id)
            .ok_or(ReservationError::StreamNotFound(stream_id))?;

        let next_state = match (record.state, event) {
            (ReservationState::Idle, MsrpEvent::AdvertiseTalker) => {
                ReservationState::TalkerAdvertise
            }
            (ReservationState::TalkerAdvertise, MsrpEvent::AttachListenerReady) => {
                ReservationState::ListenerReady
            }
            (ReservationState::TalkerAdvertise, MsrpEvent::AttachListenerAskingFailed) => {
                ReservationState::ListenerAskingFailed
            }
            (ReservationState::TalkerAdvertise, MsrpEvent::RejectReservation)
            | (ReservationState::ListenerReady, MsrpEvent::RejectReservation)
            | (ReservationState::ListenerAskingFailed, MsrpEvent::RejectReservation) => {
                ReservationState::ReservationFailed
            }
            (ReservationState::ListenerReady, MsrpEvent::ConfirmReservation) => {
                record.reconnect_attempts = 0;
                ReservationState::ReservationActive
            }
            (ReservationState::ReservationActive, MsrpEvent::LinkLost)
            | (ReservationState::ListenerReady, MsrpEvent::LinkLost) => {
                ReservationState::Disconnected
            }
            (ReservationState::Disconnected, MsrpEvent::BeginReconnect) => {
                if record.reconnect_attempts >= max_attempts {
                    return Err(ReservationError::ReconnectLimitExceeded {
                        stream_id,
                        attempts: record.reconnect_attempts,
                        limit: max_attempts,
                    });
                }
                record.reconnect_attempts += 1;
                ReservationState::Reconnecting
            }
            (ReservationState::Reconnecting, MsrpEvent::ReconnectSucceeded) => {
                ReservationState::ReservationActive
            }
            (ReservationState::Reconnecting, MsrpEvent::LinkLost) => ReservationState::Disconnected,
            (ReservationState::Reconnecting, MsrpEvent::RejectReservation) => {
                ReservationState::ReservationFailed
            }
            (ReservationState::ReservationFailed, MsrpEvent::AdvertiseTalker)
            | (ReservationState::ListenerAskingFailed, MsrpEvent::AdvertiseTalker) => {
                ReservationState::TalkerAdvertise
            }
            (_, MsrpEvent::Teardown) => {
                record.reconnect_attempts = 0;
                ReservationState::Idle
            }
            (from, ev) => {
                return Err(ReservationError::InvalidStateTransition {
                    stream_id,
                    from,
                    event: event_label_zh(ev).to_string(),
                });
            }
        };

        record.state = next_state;
        Ok(next_state)
    }

    pub fn release_stream(
        &mut self,
        stream_id: StreamId,
    ) -> Result<ReservedStreamRecord, ReservationError> {
        if self.paired_streams.contains(&stream_id) {
            return Err(ReservationError::RedundancyPairingError(format!(
                "流 {} 仍绑定在双网冗余配对中，请先解除配对后再释放",
                stream_id
            )));
        }
        self.streams
            .remove(&stream_id)
            .ok_or(ReservationError::StreamNotFound(stream_id))
    }

    pub fn bandwidth_summary(&self) -> BandwidthAllocationSummary {
        let mut class_a_reserved_bps = 0u64;
        let mut class_b_reserved_bps = 0u64;
        let mut active_stream_count = 0usize;

        for record in self.streams.values() {
            if matches!(
                record.state,
                ReservationState::Idle | ReservationState::ReservationFailed
            ) {
                continue;
            }
            match record.spec.format.sr_class {
                SrClass::ClassA => {
                    class_a_reserved_bps = class_a_reserved_bps.saturating_add(record.bandwidth_bps)
                }
                SrClass::ClassB => {
                    class_b_reserved_bps = class_b_reserved_bps.saturating_add(record.bandwidth_bps)
                }
            }
            if record.state.is_operational() {
                active_stream_count += 1;
            }
        }

        let total_reserved_bps = class_a_reserved_bps.saturating_add(class_b_reserved_bps);
        let max_sr_bandwidth_bps = self.config.max_sr_bandwidth_bps();
        let remaining_sr_bandwidth_bps = max_sr_bandwidth_bps.saturating_sub(total_reserved_bps);
        let utilization_basis_points = if self.config.link_speed_bps == 0 {
            0
        } else {
            ((u128::from(total_reserved_bps) * 10_000) / u128::from(self.config.link_speed_bps))
                as u32
        };

        BandwidthAllocationSummary {
            link_speed_bps: self.config.link_speed_bps,
            max_sr_bandwidth_bps,
            class_a_reserved_bps,
            class_b_reserved_bps,
            total_reserved_bps,
            remaining_sr_bandwidth_bps,
            utilization_basis_points,
            active_stream_count,
            total_stream_count: self.streams.len(),
        }
    }

    pub fn register_redundant_pair(
        &mut self,
        pair: RedundantStreamPair,
        max_presentation_delta_ns: u64,
    ) -> Result<(), ReservationError> {
        if pair.pair_id.trim().is_empty() {
            return Err(ReservationError::RedundancyPairingError(
                "冗余配对标识不能为空".to_string(),
            ));
        }
        if self.redundant_pairs.contains_key(&pair.pair_id) {
            return Err(ReservationError::RedundancyPairingError(format!(
                "冗余配对标识「{}」已存在",
                pair.pair_id
            )));
        }
        if pair.primary_stream_id == pair.secondary_stream_id {
            return Err(ReservationError::RedundancyPairingError(
                "主网流与备网流不能使用相同的流标识".to_string(),
            ));
        }
        if self.paired_streams.contains(&pair.primary_stream_id)
            || self.paired_streams.contains(&pair.secondary_stream_id)
        {
            return Err(ReservationError::RedundancyPairingError(
                "指定音频流已被其他冗余配对占用".to_string(),
            ));
        }

        let primary = self
            .streams
            .get(&pair.primary_stream_id)
            .ok_or(ReservationError::StreamNotFound(pair.primary_stream_id))?;
        let secondary = self
            .streams
            .get(&pair.secondary_stream_id)
            .ok_or(ReservationError::StreamNotFound(pair.secondary_stream_id))?;

        if primary.spec.network_plane != NetworkPlane::Primary {
            return Err(ReservationError::RedundancyPairingError(format!(
                "主网流 {} 所在平面为「{}」，必须位于主网平面",
                pair.primary_stream_id,
                primary.spec.network_plane.label_zh()
            )));
        }
        if secondary.spec.network_plane != NetworkPlane::Secondary {
            return Err(ReservationError::RedundancyPairingError(format!(
                "备网流 {} 所在平面为「{}」，必须位于备网平面",
                pair.secondary_stream_id,
                secondary.spec.network_plane.label_zh()
            )));
        }
        if primary.spec.format != secondary.spec.format {
            return Err(ReservationError::RedundancyPairingError(
                "主备冗余流的音频格式参数（采样率、位深、通道数、每包采样数与流类别）必须完全一致"
                    .to_string(),
            ));
        }
        let delta_ns = primary
            .spec
            .presentation_time_offset_ns
            .abs_diff(secondary.spec.presentation_time_offset_ns);
        if delta_ns > max_presentation_delta_ns {
            return Err(ReservationError::RedundancyPairingError(format!(
                "主备冗余流的呈现时间偏移差值 {} ns 超出允许阈值 {} ns",
                delta_ns, max_presentation_delta_ns
            )));
        }

        self.paired_streams.insert(pair.primary_stream_id);
        self.paired_streams.insert(pair.secondary_stream_id);
        self.redundant_pairs.insert(pair.pair_id.clone(), pair);
        Ok(())
    }

    pub fn unregister_redundant_pair(
        &mut self,
        pair_id: &str,
    ) -> Result<RedundantStreamPair, ReservationError> {
        let removed = self.redundant_pairs.remove(pair_id).ok_or_else(|| {
            ReservationError::RedundancyPairingError(format!("未找到冗余配对「{}」", pair_id))
        })?;
        self.paired_streams.remove(&removed.primary_stream_id);
        self.paired_streams.remove(&removed.secondary_stream_id);
        Ok(removed)
    }

    pub fn audit_gptp(&self, clock: &GptpClockStatus, policy: &GptpAuditPolicy) -> GptpAuditResult {
        let mut issues = Vec::new();
        let mut unlocked_fault = false;
        let mut degraded_warning = false;

        if clock.domain_number != policy.target_domain_number {
            unlocked_fault = true;
            issues.push(format!(
                "精确时钟域编号不匹配：当前为域 {}，预期为域 {}",
                clock.domain_number, policy.target_domain_number
            ));
        }
        if clock.grandmaster_id == 0 {
            unlocked_fault = true;
            issues.push("未选举出有效的主时钟标识（主时钟标识为零）".to_string());
        }
        if !clock.as_capable {
            unlocked_fault = true;
            issues.push("端口尚未进入精确时间同步就绪状态".to_string());
        }
        if !clock.sync_locked {
            unlocked_fault = true;
            issues.push("时钟锁相环处于失锁状态".to_string());
        }
        if clock.consecutive_missed_syncs > policy.max_missed_syncs {
            unlocked_fault = true;
            issues.push(format!(
                "连续丢失同步报文 {} 次，超出容忍上限 {} 次",
                clock.consecutive_missed_syncs, policy.max_missed_syncs
            ));
        } else if clock.consecutive_missed_syncs > 0 {
            degraded_warning = true;
            issues.push(format!(
                "检测到轻微同步报文丢包：连续丢失 {} 次",
                clock.consecutive_missed_syncs
            ));
        }

        let abs_phase = clock.phase_offset_ns.unsigned_abs();
        if abs_phase > policy.max_phase_offset_ns {
            unlocked_fault = true;
            issues.push(format!(
                "相位偏差 {} ns 超出锁相阈值 {} ns",
                abs_phase, policy.max_phase_offset_ns
            ));
        } else if abs_phase * 2 > policy.max_phase_offset_ns {
            degraded_warning = true;
            issues.push(format!(
                "相位偏差 {} ns 已超过预警线（阈值 {} ns 的一半）",
                abs_phase, policy.max_phase_offset_ns
            ));
        }

        let abs_freq = clock.frequency_offset_ppb.unsigned_abs();
        if abs_freq > policy.max_frequency_offset_ppb {
            unlocked_fault = true;
            issues.push(format!(
                "频率偏差 {} ppb 超出锁相阈值 {} ppb",
                abs_freq, policy.max_frequency_offset_ppb
            ));
        }

        if clock.path_delay_ns > policy.max_path_delay_ns {
            degraded_warning = true;
            issues.push(format!(
                "相邻链路传播延迟 {} ns 超出建议阈值 {} ns",
                clock.path_delay_ns, policy.max_path_delay_ns
            ));
        }

        let health = if unlocked_fault {
            GptpHealthLevel::UnlockedFault
        } else if degraded_warning {
            GptpHealthLevel::DegradedWarning
        } else {
            GptpHealthLevel::LockedHealthy
        };

        GptpAuditResult { health, issues }
    }

    pub fn build_audit_report(
        &self,
        clock: &GptpClockStatus,
        policy: &GptpAuditPolicy,
    ) -> StreamReservationAuditReport {
        let bandwidth = self.bandwidth_summary();
        let gptp_audit = self.audit_gptp(clock, policy);

        let mut stream_states = BTreeMap::new();
        let mut presentation_time_issues = BTreeMap::new();

        for (&stream_id, record) in &self.streams {
            stream_states.insert(stream_id, record.state);
            let min_offset_ns =
                u64::from(record.spec.format.sr_class.max_transit_time_us()) * 1_000;
            let max_offset_ns = min_offset_ns.saturating_add(policy.max_presentation_overhead_ns);
            let actual = record.spec.presentation_time_offset_ns;
            if actual < min_offset_ns {
                presentation_time_issues.insert(
                    stream_id,
                    format!(
                        "呈现时间偏移 {} ns 低于 {} 最低传输预算 {} ns，存在欠载风险",
                        actual,
                        record.spec.format.sr_class.label_zh(),
                        min_offset_ns
                    ),
                );
            } else if actual > max_offset_ns {
                presentation_time_issues.insert(
                    stream_id,
                    format!(
                        "呈现时间偏移 {} ns 超出允许上限 {} ns，延迟过大",
                        actual, max_offset_ns
                    ),
                );
            }
        }

        let mut redundant_pairs = BTreeMap::new();
        for (pair_id, pair) in &self.redundant_pairs {
            let primary_rec = self.streams.get(&pair.primary_stream_id);
            let secondary_rec = self.streams.get(&pair.secondary_stream_id);
            let primary_ok = matches!(primary_rec, Some(r) if r.state.is_operational());
            let secondary_ok = matches!(secondary_rec, Some(r) if r.state.is_operational());
            let health = match (primary_ok, secondary_ok) {
                (true, true) => RedundancyHealth::BothActive,
                (true, false) => RedundancyHealth::DegradedPrimaryOnly,
                (false, true) => RedundancyHealth::DegradedSecondaryOnly,
                (false, false) => RedundancyHealth::BothDown,
            };
            let delta_ns = match (primary_rec, secondary_rec) {
                (Some(p), Some(s)) => p
                    .spec
                    .presentation_time_offset_ns
                    .abs_diff(s.spec.presentation_time_offset_ns),
                _ => 0,
            };
            redundant_pairs.insert(
                pair_id.clone(),
                RedundantPairAudit {
                    pair_id: pair_id.clone(),
                    primary_stream_id: pair.primary_stream_id,
                    secondary_stream_id: pair.secondary_stream_id,
                    health,
                    presentation_offset_delta_ns: delta_ns,
                },
            );
        }

        let digest = compute_report_fnv1a_64(
            &bandwidth,
            &stream_states,
            &redundant_pairs,
            &gptp_audit,
            &presentation_time_issues,
        );
        let digest_hex = format!("{:016x}", digest);

        StreamReservationAuditReport {
            bandwidth,
            stream_states,
            redundant_pairs,
            gptp_audit,
            presentation_time_issues,
            fnv1a_64_digest: digest,
            digest_hex,
        }
    }
}

fn event_label_zh(event: MsrpEvent) -> &'static str {
    match event {
        MsrpEvent::AdvertiseTalker => "发送端通告",
        MsrpEvent::AttachListenerReady => "接收端就绪接入",
        MsrpEvent::AttachListenerAskingFailed => "接收端请求失败",
        MsrpEvent::ConfirmReservation => "确认预留生效",
        MsrpEvent::RejectReservation => "拒绝流预留",
        MsrpEvent::LinkLost => "链路断开",
        MsrpEvent::BeginReconnect => "启动断线重连",
        MsrpEvent::ReconnectSucceeded => "重连恢复成功",
        MsrpEvent::Teardown => "拆除流预留",
    }
}

pub fn fnv1a_64_bytes(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
}

fn compute_report_fnv1a_64(
    bandwidth: &BandwidthAllocationSummary,
    stream_states: &BTreeMap<StreamId, ReservationState>,
    redundant_pairs: &BTreeMap<String, RedundantPairAudit>,
    gptp_audit: &GptpAuditResult,
    presentation_time_issues: &BTreeMap<StreamId, String>,
) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    fnv1a_update(&mut hash, &bandwidth.link_speed_bps.to_le_bytes());
    fnv1a_update(&mut hash, &bandwidth.max_sr_bandwidth_bps.to_le_bytes());
    fnv1a_update(&mut hash, &bandwidth.class_a_reserved_bps.to_le_bytes());
    fnv1a_update(&mut hash, &bandwidth.class_b_reserved_bps.to_le_bytes());
    fnv1a_update(&mut hash, &bandwidth.total_reserved_bps.to_le_bytes());
    fnv1a_update(
        &mut hash,
        &bandwidth.remaining_sr_bandwidth_bps.to_le_bytes(),
    );
    fnv1a_update(&mut hash, &bandwidth.utilization_basis_points.to_le_bytes());
    fnv1a_update(
        &mut hash,
        &(bandwidth.active_stream_count as u64).to_le_bytes(),
    );
    fnv1a_update(
        &mut hash,
        &(bandwidth.total_stream_count as u64).to_le_bytes(),
    );

    for (stream_id, state) in stream_states {
        fnv1a_update(&mut hash, &stream_id.to_u64().to_le_bytes());
        fnv1a_update(&mut hash, state.label_zh().as_bytes());
    }

    for (pair_id, audit) in redundant_pairs {
        fnv1a_update(&mut hash, pair_id.as_bytes());
        fnv1a_update(&mut hash, &audit.primary_stream_id.to_u64().to_le_bytes());
        fnv1a_update(&mut hash, &audit.secondary_stream_id.to_u64().to_le_bytes());
        fnv1a_update(&mut hash, audit.health.label_zh().as_bytes());
        fnv1a_update(&mut hash, &audit.presentation_offset_delta_ns.to_le_bytes());
    }

    fnv1a_update(&mut hash, gptp_audit.health.label_zh().as_bytes());
    for issue in &gptp_audit.issues {
        fnv1a_update(&mut hash, issue.as_bytes());
    }

    for (stream_id, issue) in presentation_time_issues {
        fnv1a_update(&mut hash, &stream_id.to_u64().to_le_bytes());
        fnv1a_update(&mut hash, issue.as_bytes());
    }

    hash
}

#[cfg(test)]
mod tests;

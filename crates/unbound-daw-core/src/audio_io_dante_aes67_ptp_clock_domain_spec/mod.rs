use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MAX_PTP_DOMAIN: u8 = 127;
const STANDARD_ETHERNET_MTU_BYTES: u16 = 1500;
const IP_UDP_RTP_HEADER_BYTES: u16 = 40;
const ETHERNET_OVERHEAD_BYTES: u32 = 14 + 4;
const MIN_DYNAMIC_PAYLOAD_TYPE: u8 = 96;
const MAX_DYNAMIC_PAYLOAD_TYPE: u8 = 127;
const MIN_MULTICAST_PORT: u16 = 1024;
const DEFAULT_AES67_TTL: u8 = 32;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PtpAudioError {
    InvalidDomainNumber {
        domain: u8,
    },
    EmptyParticipantSet,
    DuplicateClockIdentity {
        clock_id: u64,
    },
    NoGrandmasterEligible,
    DomainMismatch {
        target_domain: u8,
        actual: u8,
        clock_id: u64,
    },
    UnsupportedSampleRate {
        sample_rate_hz: u32,
    },
    InvalidPacketTimeUs {
        packet_time_us: u32,
    },
    ChannelCountZero,
    InvalidMtu {
        mtu_bytes: u16,
    },
    ChannelLimitExceeded {
        sample_rate_hz: u32,
        packet_time_us: u32,
        channels: u16,
        max_channels: u16,
    },
    MulticastIpOutOfRange {
        ip: [u8; 4],
    },
    MulticastPortInvalid {
        port: u16,
    },
    MulticastAddressCollision {
        ip: [u8; 4],
        port: u16,
    },
    SdpPayloadTypeMismatch {
        payload_type: u8,
    },
    InvalidSdpField {
        field: &'static str,
        detail: String,
    },
    InvalidJitterBudget {
        detail: String,
    },
    SessionNotFound {
        session_id: String,
    },
    InvalidThresholdConfig {
        detail: String,
    },
    InvalidClockTransition {
        from: String,
        to: String,
    },
}

impl fmt::Display for PtpAudioError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidDomainNumber { domain } => {
                write!(f, "PTPv2 时钟域编号无效：{domain}，允许范围为 0 至 127")
            }
            Self::EmptyParticipantSet => write!(f, "BMCA 候选主时钟集合不能为空"),
            Self::DuplicateClockIdentity { clock_id } => {
                write!(f, "检测到重复的 PTP 时钟标识：0x{clock_id:016x}")
            }
            Self::NoGrandmasterEligible => {
                write!(f, "当前时钟域内不存在具备主时钟竞选资格的节点")
            }
            Self::DomainMismatch {
                target_domain,
                actual,
                clock_id,
            } => write!(
                f,
                "时钟节点 0x{clock_id:016x} 域编号不匹配：期望 {target_domain}，实际 {actual}"
            ),
            Self::UnsupportedSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "不支持的音频采样率：{sample_rate_hz} Hz，仅支持 48000 或 96000 Hz"
                )
            }
            Self::InvalidPacketTimeUs { packet_time_us } => write!(
                f,
                "不支持的打包时长：{packet_time_us} us，仅支持 125、250、333 或 1000 us"
            ),
            Self::ChannelCountZero => write!(f, "音频流通道数必须大于 0"),
            Self::InvalidMtu { mtu_bytes } => {
                write!(f, "网络 MTU 无效：{mtu_bytes} 字节，必须大于 100 字节")
            }
            Self::ChannelLimitExceeded {
                sample_rate_hz,
                packet_time_us,
                channels,
                max_channels,
            } => write!(
                f,
                "通道数超出上限：采样率 {sample_rate_hz} Hz、打包时长 {packet_time_us} us 下请求 {channels} 通道，上限为 {max_channels} 通道"
            ),
            Self::MulticastIpOutOfRange { ip } => write!(
                f,
                "多播组地址超出 AES67 管理作用域范围：{}.{}.{}.{}，须位于 239.0.0.0 至 239.255.255.255",
                ip[0], ip[1], ip[2], ip[3]
            ),
            Self::MulticastPortInvalid { port } => {
                write!(f, "多播 RTP 端口无效：{port}，须为不小于 1024 的偶数端口")
            }
            Self::MulticastAddressCollision { ip, port } => write!(
                f,
                "多播地址与端口冲突：{}.{}.{}.{}:{}",
                ip[0], ip[1], ip[2], ip[3], port
            ),
            Self::SdpPayloadTypeMismatch { payload_type } => {
                write!(
                    f,
                    "SDP 动态负载类型无效：{payload_type}，允许范围为 96 至 127"
                )
            }
            Self::InvalidSdpField { field, detail } => {
                write!(f, "SDP 字段 {field} 校验失败：{detail}")
            }
            Self::InvalidJitterBudget { detail } => {
                write!(f, "抖动缓冲预算参数无效：{detail}")
            }
            Self::SessionNotFound { session_id } => {
                write!(f, "未找到指定的 SDP 会话：{session_id}")
            }
            Self::InvalidThresholdConfig { detail } => {
                write!(f, "时钟失步告警阈值配置无效：{detail}")
            }
            Self::InvalidClockTransition { from, to } => {
                write!(f, "非法的时钟同步状态转换：从 {from} 到 {to}")
            }
        }
    }
}

impl std::error::Error for PtpAudioError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClockProfile {
    DantePtpV1Compat,
    Aes67PtpV2Default,
    SmpteSt2059,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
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
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PtpAnnounceCandidate {
    pub clock_id: u64,
    pub domain: u8,
    pub priority1: u8,
    pub quality: ClockQuality,
    pub priority2: u8,
    pub steps_removed: u16,
    pub port_number: u16,
    pub preferred_master: bool,
    pub gm_capable: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PtpPortRole {
    Master,
    Passive,
    Slave,
    Disabled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BmcaTieBreaker {
    SingleCandidate,
    Priority1,
    ClockClass,
    ClockAccuracy,
    OffsetScaledLogVariance,
    Priority2,
    StepsRemoved,
    ClockIdentity,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BmcaDecision {
    pub domain: u8,
    pub grandmaster_id: u64,
    pub backup_master_id: Option<u64>,
    pub tie_breaker: BmcaTieBreaker,
    pub roles: BTreeMap<u64, PtpPortRole>,
}

fn bmca_sort_key(c: &PtpAnnounceCandidate) -> (u8, u8, u8, u16, u8, u16, u64) {
    (
        c.priority1,
        c.quality.clock_class,
        c.quality.clock_accuracy,
        c.quality.offset_scaled_log_variance,
        c.priority2,
        c.steps_removed,
        c.clock_id,
    )
}

fn determine_tie_breaker(
    winner: &PtpAnnounceCandidate,
    runner_up: Option<&PtpAnnounceCandidate>,
) -> BmcaTieBreaker {
    let Some(second) = runner_up else {
        return BmcaTieBreaker::SingleCandidate;
    };
    if winner.priority1 != second.priority1 {
        BmcaTieBreaker::Priority1
    } else if winner.quality.clock_class != second.quality.clock_class {
        BmcaTieBreaker::ClockClass
    } else if winner.quality.clock_accuracy != second.quality.clock_accuracy {
        BmcaTieBreaker::ClockAccuracy
    } else if winner.quality.offset_scaled_log_variance != second.quality.offset_scaled_log_variance
    {
        BmcaTieBreaker::OffsetScaledLogVariance
    } else if winner.priority2 != second.priority2 {
        BmcaTieBreaker::Priority2
    } else if winner.steps_removed != second.steps_removed {
        BmcaTieBreaker::StepsRemoved
    } else {
        BmcaTieBreaker::ClockIdentity
    }
}

pub fn evaluate_bmca(
    domain: u8,
    candidates: &[PtpAnnounceCandidate],
) -> Result<BmcaDecision, PtpAudioError> {
    if domain > MAX_PTP_DOMAIN {
        return Err(PtpAudioError::InvalidDomainNumber { domain });
    }
    if candidates.is_empty() {
        return Err(PtpAudioError::EmptyParticipantSet);
    }

    let mut seen_ids = BTreeSet::new();
    let mut eligible: Vec<&PtpAnnounceCandidate> = Vec::new();
    for candidate in candidates {
        if !seen_ids.insert(candidate.clock_id) {
            return Err(PtpAudioError::DuplicateClockIdentity {
                clock_id: candidate.clock_id,
            });
        }
        if candidate.domain != domain {
            return Err(PtpAudioError::DomainMismatch {
                target_domain: domain,
                actual: candidate.domain,
                clock_id: candidate.clock_id,
            });
        }
        if candidate.gm_capable {
            eligible.push(candidate);
        }
    }

    if eligible.is_empty() {
        return Err(PtpAudioError::NoGrandmasterEligible);
    }

    eligible.sort_by_key(|c| {
        let preferred_rank = if c.preferred_master { 0u8 } else { 1u8 };
        (preferred_rank, bmca_sort_key(c))
    });

    let winner = eligible[0];
    let runner_up = eligible.get(1).copied();
    let tie_breaker = if let Some(second) = runner_up {
        if winner.preferred_master && !second.preferred_master {
            BmcaTieBreaker::Priority1
        } else {
            determine_tie_breaker(winner, Some(second))
        }
    } else {
        BmcaTieBreaker::SingleCandidate
    };

    let mut roles = BTreeMap::new();
    for candidate in candidates {
        let role = if candidate.clock_id == winner.clock_id {
            PtpPortRole::Master
        } else if runner_up.map(|r| r.clock_id) == Some(candidate.clock_id) {
            PtpPortRole::Passive
        } else {
            PtpPortRole::Slave
        };
        roles.insert(candidate.clock_id, role);
    }

    Ok(BmcaDecision {
        domain,
        grandmaster_id: winner.clock_id,
        backup_master_id: runner_up.map(|r| r.clock_id),
        tie_breaker,
        roles,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AudioSampleRate {
    Rate48kHz,
    Rate96kHz,
}

impl AudioSampleRate {
    pub fn hz(self) -> u32 {
        match self {
            Self::Rate48kHz => 48_000,
            Self::Rate96kHz => 96_000,
        }
    }

    pub fn from_hz(sample_rate_hz: u32) -> Result<Self, PtpAudioError> {
        match sample_rate_hz {
            48_000 => Ok(Self::Rate48kHz),
            96_000 => Ok(Self::Rate96kHz),
            _ => Err(PtpAudioError::UnsupportedSampleRate { sample_rate_hz }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AudioEncoding {
    L16,
    L24,
}

impl AudioEncoding {
    pub fn bytes_per_sample(self) -> u16 {
        match self {
            Self::L16 => 2,
            Self::L24 => 3,
        }
    }

    pub fn sdp_name(self) -> &'static str {
        match self {
            Self::L16 => "L16",
            Self::L24 => "L24",
        }
    }

    pub fn from_sdp_name(name: &str) -> Result<Self, PtpAudioError> {
        match name {
            "L16" => Ok(Self::L16),
            "L24" => Ok(Self::L24),
            other => Err(PtpAudioError::InvalidSdpField {
                field: "rtpmap",
                detail: format!("不支持的音频编码格式：{other}"),
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PacketTimeUs {
    Us125,
    Us250,
    Us333,
    Us1000,
}

impl PacketTimeUs {
    pub fn micros(self) -> u32 {
        match self {
            Self::Us125 => 125,
            Self::Us250 => 250,
            Self::Us333 => 333,
            Self::Us1000 => 1000,
        }
    }

    pub fn from_micros(packet_time_us: u32) -> Result<Self, PtpAudioError> {
        match packet_time_us {
            125 => Ok(Self::Us125),
            250 => Ok(Self::Us250),
            333 => Ok(Self::Us333),
            1000 => Ok(Self::Us1000),
            _ => Err(PtpAudioError::InvalidPacketTimeUs { packet_time_us }),
        }
    }

    pub fn samples_per_channel(self, sample_rate: AudioSampleRate) -> u32 {
        match (sample_rate, self) {
            (AudioSampleRate::Rate48kHz, Self::Us125) => 6,
            (AudioSampleRate::Rate48kHz, Self::Us250) => 12,
            (AudioSampleRate::Rate48kHz, Self::Us333) => 16,
            (AudioSampleRate::Rate48kHz, Self::Us1000) => 48,
            (AudioSampleRate::Rate96kHz, Self::Us125) => 12,
            (AudioSampleRate::Rate96kHz, Self::Us250) => 24,
            (AudioSampleRate::Rate96kHz, Self::Us333) => 32,
            (AudioSampleRate::Rate96kHz, Self::Us1000) => 96,
        }
    }

    pub fn packets_per_second(self, sample_rate: AudioSampleRate) -> u32 {
        let spc = self.samples_per_channel(sample_rate);
        sample_rate.hz() / spc
    }

    pub fn profile_channel_cap(self, sample_rate: AudioSampleRate) -> u16 {
        match (sample_rate, self) {
            (AudioSampleRate::Rate48kHz, Self::Us125) => 64,
            (AudioSampleRate::Rate48kHz, Self::Us250) => 32,
            (AudioSampleRate::Rate48kHz, Self::Us333) => 24,
            (AudioSampleRate::Rate48kHz, Self::Us1000) => 8,
            (AudioSampleRate::Rate96kHz, Self::Us125) => 32,
            (AudioSampleRate::Rate96kHz, Self::Us250) => 16,
            (AudioSampleRate::Rate96kHz, Self::Us333) => 12,
            (AudioSampleRate::Rate96kHz, Self::Us1000) => 4,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PacketStreamSpec {
    pub sample_rate: AudioSampleRate,
    pub encoding: AudioEncoding,
    pub packet_time: PacketTimeUs,
    pub channels: u16,
    pub mtu_bytes: u16,
}

impl PacketStreamSpec {
    pub fn standard(
        sample_rate: AudioSampleRate,
        encoding: AudioEncoding,
        packet_time: PacketTimeUs,
        channels: u16,
    ) -> Self {
        Self {
            sample_rate,
            encoding,
            packet_time,
            channels,
            mtu_bytes: STANDARD_ETHERNET_MTU_BYTES,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PacketBudgetReport {
    pub samples_per_channel_per_packet: u32,
    pub bytes_per_packet_payload: u32,
    pub bytes_per_packet_wire: u32,
    pub max_channels_for_mtu: u16,
    pub max_channels_for_profile: u16,
    pub effective_max_channels: u16,
    pub packets_per_second: u32,
    pub bandwidth_kbps: u64,
}

pub fn validate_packet_stream_budget(
    spec: &PacketStreamSpec,
) -> Result<PacketBudgetReport, PtpAudioError> {
    if spec.channels == 0 {
        return Err(PtpAudioError::ChannelCountZero);
    }
    if spec.mtu_bytes <= 100 {
        return Err(PtpAudioError::InvalidMtu {
            mtu_bytes: spec.mtu_bytes,
        });
    }

    let spc = spec.packet_time.samples_per_channel(spec.sample_rate);
    let bytes_per_channel_packet = spc * u32::from(spec.encoding.bytes_per_sample());
    let max_payload = u32::from(spec.mtu_bytes.saturating_sub(IP_UDP_RTP_HEADER_BYTES));
    let mtu_cap = (max_payload / bytes_per_channel_packet).min(u32::from(u16::MAX)) as u16;
    let profile_cap = spec.packet_time.profile_channel_cap(spec.sample_rate);
    let effective_max = mtu_cap.min(profile_cap);

    if spec.channels > effective_max {
        return Err(PtpAudioError::ChannelLimitExceeded {
            sample_rate_hz: spec.sample_rate.hz(),
            packet_time_us: spec.packet_time.micros(),
            channels: spec.channels,
            max_channels: effective_max,
        });
    }

    let payload_bytes = bytes_per_channel_packet * u32::from(spec.channels);
    let wire_bytes = payload_bytes + u32::from(IP_UDP_RTP_HEADER_BYTES) + ETHERNET_OVERHEAD_BYTES;
    let pps = spec.packet_time.packets_per_second(spec.sample_rate);
    let bits_per_sec = u64::from(wire_bytes) * u64::from(pps) * 8;
    let bandwidth_kbps = (bits_per_sec + 999) / 1000;

    Ok(PacketBudgetReport {
        samples_per_channel_per_packet: spc,
        bytes_per_packet_payload: payload_bytes,
        bytes_per_packet_wire: wire_bytes,
        max_channels_for_mtu: mtu_cap,
        max_channels_for_profile: profile_cap,
        effective_max_channels: effective_max,
        packets_per_second: pps,
        bandwidth_kbps,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct MulticastEndpoint {
    pub ip: [u8; 4],
    pub port: u16,
}

impl MulticastEndpoint {
    pub fn validate(&self) -> Result<(), PtpAudioError> {
        if self.ip[0] != 239 {
            return Err(PtpAudioError::MulticastIpOutOfRange { ip: self.ip });
        }
        if self.port < MIN_MULTICAST_PORT || self.port % 2 != 0 {
            return Err(PtpAudioError::MulticastPortInvalid { port: self.port });
        }
        Ok(())
    }

    pub fn format_ipv4(&self) -> String {
        format!(
            "{}.{}.{}.{}",
            self.ip[0], self.ip[1], self.ip[2], self.ip[3]
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SdpStreamSession {
    pub session_id: String,
    pub session_name: String,
    pub origin_ip: [u8; 4],
    pub endpoint: MulticastEndpoint,
    pub payload_type: u8,
    pub encoding: AudioEncoding,
    pub sample_rate: AudioSampleRate,
    pub channels: u16,
    pub packet_time: PacketTimeUs,
    pub ptp_domain: u8,
    pub gm_clock_id: u64,
    pub mediaclk_direct: u64,
    pub ttl: u8,
}

impl SdpStreamSession {
    pub fn validate(&self) -> Result<(), PtpAudioError> {
        if self.session_id.trim().is_empty() {
            return Err(PtpAudioError::InvalidSdpField {
                field: "o",
                detail: "会话标识不能为空".to_string(),
            });
        }
        if self.session_name.trim().is_empty() {
            return Err(PtpAudioError::InvalidSdpField {
                field: "s",
                detail: "会话名称不能为空".to_string(),
            });
        }
        self.endpoint.validate()?;
        if self.payload_type < MIN_DYNAMIC_PAYLOAD_TYPE
            || self.payload_type > MAX_DYNAMIC_PAYLOAD_TYPE
        {
            return Err(PtpAudioError::SdpPayloadTypeMismatch {
                payload_type: self.payload_type,
            });
        }
        if self.ptp_domain > MAX_PTP_DOMAIN {
            return Err(PtpAudioError::InvalidDomainNumber {
                domain: self.ptp_domain,
            });
        }
        if self.ttl == 0 {
            return Err(PtpAudioError::InvalidSdpField {
                field: "c",
                detail: "多播 TTL 必须大于 0".to_string(),
            });
        }
        let spec = PacketStreamSpec::standard(
            self.sample_rate,
            self.encoding,
            self.packet_time,
            self.channels,
        );
        validate_packet_stream_budget(&spec)?;
        Ok(())
    }

    pub fn format_gm_clock_id(&self) -> String {
        let bytes = self.gm_clock_id.to_be_bytes();
        format!(
            "{:02X}-{:02X}-{:02X}-{:02X}-{:02X}-{:02X}-{:02X}-{:02X}",
            bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7]
        )
    }

    pub fn render_sdp(&self) -> Result<String, PtpAudioError> {
        self.validate()?;
        let ptime_ms = match self.packet_time {
            PacketTimeUs::Us125 => "0.125",
            PacketTimeUs::Us250 => "0.25",
            PacketTimeUs::Us333 => "0.333",
            PacketTimeUs::Us1000 => "1",
        };
        let origin = format!(
            "{}.{}.{}.{}",
            self.origin_ip[0], self.origin_ip[1], self.origin_ip[2], self.origin_ip[3]
        );
        let ttl = if self.ttl == 0 {
            DEFAULT_AES67_TTL
        } else {
            self.ttl
        };
        Ok(format!(
            "v=0\no=- {} 1 IN IP4 {}\ns={}\nc=IN IP4 {}/{}\nt=0 0\na=clock-domain:PTPv2 {}\nm=audio {} RTP/AVP {}\na=rtpmap:{} {}/{}/{}\na=ptime:{}\na=ts-refclk:ptp=IEEE1588-2008:{}:{}\na=mediaclk:direct={}\n",
            self.session_id,
            origin,
            self.session_name,
            self.endpoint.format_ipv4(),
            ttl,
            self.ptp_domain,
            self.endpoint.port,
            self.payload_type,
            self.payload_type,
            self.encoding.sdp_name(),
            self.sample_rate.hz(),
            self.channels,
            ptime_ms,
            self.format_gm_clock_id(),
            self.ptp_domain,
            self.mediaclk_direct,
        ))
    }
}

#[derive(Debug, Default, Clone)]
pub struct SdpRegistry {
    sessions: BTreeMap<String, SdpStreamSession>,
    endpoints: BTreeSet<MulticastEndpoint>,
}

impl SdpRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, session: SdpStreamSession) -> Result<(), PtpAudioError> {
        session.validate()?;
        if self.sessions.contains_key(&session.session_id) {
            return Err(PtpAudioError::InvalidSdpField {
                field: "o",
                detail: format!("会话标识已存在：{}", session.session_id),
            });
        }
        if self.endpoints.contains(&session.endpoint) {
            return Err(PtpAudioError::MulticastAddressCollision {
                ip: session.endpoint.ip,
                port: session.endpoint.port,
            });
        }
        self.endpoints.insert(session.endpoint);
        self.sessions.insert(session.session_id.clone(), session);
        Ok(())
    }

    pub fn remove(&mut self, session_id: &str) -> Result<SdpStreamSession, PtpAudioError> {
        let Some(removed) = self.sessions.remove(session_id) else {
            return Err(PtpAudioError::SessionNotFound {
                session_id: session_id.to_string(),
            });
        };
        self.endpoints.remove(&removed.endpoint);
        Ok(removed)
    }

    pub fn get(&self, session_id: &str) -> Option<&SdpStreamSession> {
        self.sessions.get(session_id)
    }

    pub fn len(&self) -> usize {
        self.sessions.len()
    }

    pub fn is_empty(&self) -> bool {
        self.sessions.is_empty()
    }

    pub fn render_sdp(&self, session_id: &str) -> Result<String, PtpAudioError> {
        let Some(session) = self.sessions.get(session_id) else {
            return Err(PtpAudioError::SessionNotFound {
                session_id: session_id.to_string(),
            });
        };
        session.render_sdp()
    }
}

fn parse_ipv4(text: &str, field: &'static str) -> Result<[u8; 4], PtpAudioError> {
    let parts: Vec<&str> = text.split('.').collect();
    if parts.len() != 4 {
        return Err(PtpAudioError::InvalidSdpField {
            field,
            detail: format!("IPv4 地址格式无效：{text}"),
        });
    }
    let mut out = [0u8; 4];
    for (idx, part) in parts.iter().enumerate() {
        out[idx] = part
            .parse::<u8>()
            .map_err(|_| PtpAudioError::InvalidSdpField {
                field,
                detail: format!("IPv4 地址分段无效：{part}"),
            })?;
    }
    Ok(out)
}

fn parse_clock_id_hex(text: &str) -> Result<u64, PtpAudioError> {
    let cleaned: String = text.chars().filter(|c| *c != '-').collect();
    if cleaned.len() != 16 {
        return Err(PtpAudioError::InvalidSdpField {
            field: "ts-refclk",
            detail: format!("PTPv2 主时钟标识长度无效：{text}"),
        });
    }
    u64::from_str_radix(&cleaned, 16).map_err(|_| PtpAudioError::InvalidSdpField {
        field: "ts-refclk",
        detail: format!("PTPv2 主时钟标识非有效十六进制：{text}"),
    })
}

pub fn parse_and_validate_sdp(raw: &str) -> Result<SdpStreamSession, PtpAudioError> {
    let mut session_id: Option<String> = None;
    let mut origin_ip: Option<[u8; 4]> = None;
    let mut session_name: Option<String> = None;
    let mut multicast_ip: Option<[u8; 4]> = None;
    let mut ttl: Option<u8> = None;
    let mut port: Option<u16> = None;
    let mut payload_type: Option<u8> = None;
    let mut encoding: Option<AudioEncoding> = None;
    let mut sample_rate: Option<AudioSampleRate> = None;
    let mut channels: Option<u16> = None;
    let mut packet_time: Option<PacketTimeUs> = None;
    let mut ptp_domain: Option<u8> = None;
    let mut gm_clock_id: Option<u64> = None;
    let mut mediaclk_direct: u64 = 0;

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("o=") {
            let toks: Vec<&str> = rest.split_whitespace().collect();
            if toks.len() < 6 {
                return Err(PtpAudioError::InvalidSdpField {
                    field: "o",
                    detail: "源地址行字段数量不足".to_string(),
                });
            }
            session_id = Some(toks[1].to_string());
            origin_ip = Some(parse_ipv4(toks[5], "o")?);
        } else if let Some(rest) = trimmed.strip_prefix("s=") {
            session_name = Some(rest.to_string());
        } else if let Some(rest) = trimmed.strip_prefix("c=IN IP4 ") {
            let mut segs = rest.split('/');
            let ip_str = segs.next().ok_or_else(|| PtpAudioError::InvalidSdpField {
                field: "c",
                detail: "缺少多播组地址".to_string(),
            })?;
            multicast_ip = Some(parse_ipv4(ip_str, "c")?);
            let ttl_str = segs.next().ok_or_else(|| PtpAudioError::InvalidSdpField {
                field: "c",
                detail: "缺少多播 TTL 字段".to_string(),
            })?;
            ttl = Some(
                ttl_str
                    .parse::<u8>()
                    .map_err(|_| PtpAudioError::InvalidSdpField {
                        field: "c",
                        detail: format!("TTL 数值无效：{ttl_str}"),
                    })?,
            );
        } else if let Some(rest) = trimmed.strip_prefix("m=audio ") {
            let toks: Vec<&str> = rest.split_whitespace().collect();
            if toks.len() < 3 {
                return Err(PtpAudioError::InvalidSdpField {
                    field: "m",
                    detail: "媒体行字段数量不足".to_string(),
                });
            }
            port = Some(
                toks[0]
                    .parse::<u16>()
                    .map_err(|_| PtpAudioError::InvalidSdpField {
                        field: "m",
                        detail: format!("音频端口无效：{}", toks[0]),
                    })?,
            );
            payload_type =
                Some(
                    toks[2]
                        .parse::<u8>()
                        .map_err(|_| PtpAudioError::InvalidSdpField {
                            field: "m",
                            detail: format!("负载类型无效：{}", toks[2]),
                        })?,
                );
        } else if let Some(rest) = trimmed.strip_prefix("a=rtpmap:") {
            let mut parts = rest.split_whitespace();
            let _pt = parts.next();
            let codec = parts.next().ok_or_else(|| PtpAudioError::InvalidSdpField {
                field: "rtpmap",
                detail: "缺少编码参数".to_string(),
            })?;
            let cparts: Vec<&str> = codec.split('/').collect();
            if cparts.len() != 3 {
                return Err(PtpAudioError::InvalidSdpField {
                    field: "rtpmap",
                    detail: format!("编码参数格式无效：{codec}"),
                });
            }
            encoding = Some(AudioEncoding::from_sdp_name(cparts[0])?);
            let sr = cparts[1]
                .parse::<u32>()
                .map_err(|_| PtpAudioError::InvalidSdpField {
                    field: "rtpmap",
                    detail: format!("采样率数值无效：{}", cparts[1]),
                })?;
            sample_rate = Some(AudioSampleRate::from_hz(sr)?);
            channels =
                Some(
                    cparts[2]
                        .parse::<u16>()
                        .map_err(|_| PtpAudioError::InvalidSdpField {
                            field: "rtpmap",
                            detail: format!("通道数无效：{}", cparts[2]),
                        })?,
                );
        } else if let Some(rest) = trimmed.strip_prefix("a=ptime:") {
            let pt_us = match rest {
                "0.125" => 125,
                "0.25" | "0.250" => 250,
                "0.333" => 333,
                "1" | "1.0" | "1.000" => 1000,
                other => {
                    return Err(PtpAudioError::InvalidSdpField {
                        field: "ptime",
                        detail: format!("不支持的打包时长标识：{other}"),
                    });
                }
            };
            packet_time = Some(PacketTimeUs::from_micros(pt_us)?);
        } else if let Some(rest) = trimmed.strip_prefix("a=clock-domain:PTPv2 ") {
            ptp_domain = Some(
                rest.parse::<u8>()
                    .map_err(|_| PtpAudioError::InvalidSdpField {
                        field: "clock-domain",
                        detail: format!("PTPv2 域编号无效：{rest}"),
                    })?,
            );
        } else if let Some(rest) = trimmed.strip_prefix("a=ts-refclk:ptp=IEEE1588-2008:") {
            let mut segs = rest.split(':');
            let cid = segs.next().ok_or_else(|| PtpAudioError::InvalidSdpField {
                field: "ts-refclk",
                detail: "缺少主时钟标识".to_string(),
            })?;
            gm_clock_id = Some(parse_clock_id_hex(cid)?);
            if let Some(dom_str) = segs.next() {
                let dom = dom_str
                    .parse::<u8>()
                    .map_err(|_| PtpAudioError::InvalidSdpField {
                        field: "ts-refclk",
                        detail: format!("参考时钟域编号无效：{dom_str}"),
                    })?;
                if let Some(existing) = ptp_domain {
                    if existing != dom {
                        return Err(PtpAudioError::DomainMismatch {
                            target_domain: existing,
                            actual: dom,
                            clock_id: match gm_clock_id {
                                Some(v) => v,
                                None => 0,
                            },
                        });
                    }
                } else {
                    ptp_domain = Some(dom);
                }
            }
        } else if let Some(rest) = trimmed.strip_prefix("a=mediaclk:direct=") {
            mediaclk_direct = rest
                .parse::<u64>()
                .map_err(|_| PtpAudioError::InvalidSdpField {
                    field: "mediaclk",
                    detail: format!("媒体时钟偏移无效：{rest}"),
                })?;
        }
    }

    let session = SdpStreamSession {
        session_id: session_id.ok_or_else(|| PtpAudioError::InvalidSdpField {
            field: "o",
            detail: "缺少 SDP 源地址行".to_string(),
        })?,
        session_name: session_name.ok_or_else(|| PtpAudioError::InvalidSdpField {
            field: "s",
            detail: "缺少 SDP 会话名称行".to_string(),
        })?,
        origin_ip: origin_ip.ok_or_else(|| PtpAudioError::InvalidSdpField {
            field: "o",
            detail: "缺少源 IPv4 地址".to_string(),
        })?,
        endpoint: MulticastEndpoint {
            ip: multicast_ip.ok_or_else(|| PtpAudioError::InvalidSdpField {
                field: "c",
                detail: "缺少多播连接地址".to_string(),
            })?,
            port: port.ok_or_else(|| PtpAudioError::InvalidSdpField {
                field: "m",
                detail: "缺少音频端口".to_string(),
            })?,
        },
        payload_type: payload_type.ok_or_else(|| PtpAudioError::InvalidSdpField {
            field: "m",
            detail: "缺少动态负载类型".to_string(),
        })?,
        encoding: encoding.ok_or_else(|| PtpAudioError::InvalidSdpField {
            field: "rtpmap",
            detail: "缺少音频编码定义".to_string(),
        })?,
        sample_rate: sample_rate.ok_or_else(|| PtpAudioError::InvalidSdpField {
            field: "rtpmap",
            detail: "缺少采样率定义".to_string(),
        })?,
        channels: channels.ok_or_else(|| PtpAudioError::InvalidSdpField {
            field: "rtpmap",
            detail: "缺少通道数定义".to_string(),
        })?,
        packet_time: packet_time.ok_or_else(|| PtpAudioError::InvalidSdpField {
            field: "ptime",
            detail: "缺少打包时长定义".to_string(),
        })?,
        ptp_domain: ptp_domain.ok_or_else(|| PtpAudioError::InvalidSdpField {
            field: "clock-domain",
            detail: "缺少 PTPv2 时钟域声明".to_string(),
        })?,
        gm_clock_id: gm_clock_id.ok_or_else(|| PtpAudioError::InvalidSdpField {
            field: "ts-refclk",
            detail: "缺少主时钟参考标识".to_string(),
        })?,
        mediaclk_direct,
        ttl: ttl.ok_or_else(|| PtpAudioError::InvalidSdpField {
            field: "c",
            detail: "缺少多播 TTL".to_string(),
        })?,
    };
    session.validate()?;
    Ok(session)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JitterBufferConfig {
    pub packet_time: PacketTimeUs,
    pub network_jitter_us: u32,
    pub switch_hops: u8,
    pub per_hop_latency_us: u32,
    pub safety_factor_permille: u32,
    pub min_depth_us: u32,
    pub max_depth_us: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JitterBufferBudget {
    pub recommended_depth_us: u32,
    pub packet_slots: u32,
    pub samples_per_channel: u32,
    pub total_memory_bytes: u64,
    pub one_way_network_latency_us: u32,
    pub within_limits: bool,
}

pub fn compute_jitter_buffer_budget(
    config: &JitterBufferConfig,
    sample_rate: AudioSampleRate,
    encoding: AudioEncoding,
    channels: u16,
) -> Result<JitterBufferBudget, PtpAudioError> {
    if channels == 0 {
        return Err(PtpAudioError::ChannelCountZero);
    }
    if config.safety_factor_permille < 1000 {
        return Err(PtpAudioError::InvalidJitterBudget {
            detail: "安全系数必须不小于 1000 千分比".to_string(),
        });
    }
    if config.min_depth_us == 0 || config.max_depth_us < config.min_depth_us {
        return Err(PtpAudioError::InvalidJitterBudget {
            detail: "抖动缓冲上下限配置无效".to_string(),
        });
    }

    let ptime_us = config.packet_time.micros();
    let hop_latency_us = u32::from(config.switch_hops) * config.per_hop_latency_us;
    let base_us = ptime_us.saturating_add(config.network_jitter_us);
    let scaled_us = ((u64::from(base_us) * u64::from(config.safety_factor_permille) + 999) / 1000)
        .min(u64::from(u32::MAX)) as u32;
    let packet_slots = ((scaled_us + ptime_us - 1) / ptime_us).max(1);
    let aligned_us = packet_slots * ptime_us;
    let recommended_depth_us = aligned_us.max(config.min_depth_us);
    let within_limits = recommended_depth_us <= config.max_depth_us;
    let clamped_slots = ((recommended_depth_us + ptime_us - 1) / ptime_us).max(1);
    let spc = clamped_slots * config.packet_time.samples_per_channel(sample_rate);
    let total_memory_bytes =
        u64::from(spc) * u64::from(channels) * u64::from(encoding.bytes_per_sample());

    Ok(JitterBufferBudget {
        recommended_depth_us,
        packet_slots: clamped_slots,
        samples_per_channel: spc,
        total_memory_bytes,
        one_way_network_latency_us: hop_latency_us.saturating_add(recommended_depth_us),
        within_limits,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClockSyncState {
    Locked,
    Holdover,
    Degraded,
    LostSync,
    Recovering,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlertSeverity {
    Info,
    Warning,
    Critical,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DomainAlert {
    pub code: &'static str,
    pub severity: AlertSeverity,
    pub message: String,
    pub offset_ns: i64,
    pub timestamp_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncThresholds {
    pub locked_offset_ns: i64,
    pub warning_offset_ns: i64,
    pub degraded_offset_ns: i64,
    pub lost_sync_timeout_ms: u64,
    pub recovery_stable_samples: u32,
}

impl SyncThresholds {
    pub fn validate(&self) -> Result<(), PtpAudioError> {
        if self.locked_offset_ns <= 0
            || self.warning_offset_ns <= self.locked_offset_ns
            || self.degraded_offset_ns <= self.warning_offset_ns
        {
            return Err(PtpAudioError::InvalidThresholdConfig {
                detail: "偏移阈值须满足 0 < 锁定阈值 < 告警阈值 < 降级阈值".to_string(),
            });
        }
        if self.lost_sync_timeout_ms == 0 || self.recovery_stable_samples == 0 {
            return Err(PtpAudioError::InvalidThresholdConfig {
                detail: "失步超时与恢复稳定采样次数必须大于 0".to_string(),
            });
        }
        Ok(())
    }

    pub fn aes67_default() -> Self {
        Self {
            locked_offset_ns: 1_000,
            warning_offset_ns: 5_000,
            degraded_offset_ns: 25_000,
            lost_sync_timeout_ms: 2_000,
            recovery_stable_samples: 5,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ClockDomainMonitor {
    domain: u8,
    profile: ClockProfile,
    state: ClockSyncState,
    active_gm_id: u64,
    last_announce_ms: u64,
    consecutive_stable: u32,
    thresholds: SyncThresholds,
    alerts: Vec<DomainAlert>,
    transition_log: Vec<(ClockSyncState, ClockSyncState, u64)>,
}

impl ClockDomainMonitor {
    pub fn new(
        domain: u8,
        profile: ClockProfile,
        initial_gm_id: u64,
        thresholds: SyncThresholds,
        now_ms: u64,
    ) -> Result<Self, PtpAudioError> {
        if domain > MAX_PTP_DOMAIN {
            return Err(PtpAudioError::InvalidDomainNumber { domain });
        }
        thresholds.validate()?;
        Ok(Self {
            domain,
            profile,
            state: ClockSyncState::Locked,
            active_gm_id: initial_gm_id,
            last_announce_ms: now_ms,
            consecutive_stable: 0,
            thresholds,
            alerts: Vec::new(),
            transition_log: Vec::new(),
        })
    }

    pub fn domain(&self) -> u8 {
        self.domain
    }

    pub fn profile(&self) -> ClockProfile {
        self.profile
    }

    pub fn state(&self) -> ClockSyncState {
        self.state
    }

    pub fn active_gm_id(&self) -> u64 {
        self.active_gm_id
    }

    pub fn is_audio_muted(&self) -> bool {
        self.state == ClockSyncState::LostSync
    }

    pub fn alerts(&self) -> &[DomainAlert] {
        &self.alerts
    }

    pub fn transition_log(&self) -> &[(ClockSyncState, ClockSyncState, u64)] {
        &self.transition_log
    }

    pub fn clear_alerts(&mut self) {
        self.alerts.clear();
    }

    fn set_state(&mut self, next: ClockSyncState, now_ms: u64) {
        if self.state != next {
            self.transition_log.push((self.state, next, now_ms));
            self.state = next;
        }
    }

    pub fn record_telemetry(
        &mut self,
        gm_id: u64,
        offset_ns: i64,
        announce_age_ms: u64,
        now_ms: u64,
    ) -> ClockSyncState {
        let abs_offset = offset_ns.unsigned_abs() as i64;
        if announce_age_ms >= self.thresholds.lost_sync_timeout_ms {
            self.consecutive_stable = 0;
            self.alerts.push(DomainAlert {
                code: "PTP_ANNOUNCE_TIMEOUT",
                severity: AlertSeverity::Critical,
                message: format!("域 {} 主时钟通告超时：{} ms", self.domain, announce_age_ms),
                offset_ns,
                timestamp_ms: now_ms,
            });
            self.set_state(ClockSyncState::LostSync, now_ms);
            return self.state;
        }

        self.last_announce_ms = now_ms;
        if gm_id != self.active_gm_id {
            self.active_gm_id = gm_id;
            self.consecutive_stable = 0;
            self.alerts.push(DomainAlert {
                code: "PTP_GM_CHANGED",
                severity: AlertSeverity::Warning,
                message: format!("域 {} 主时钟发生切换：0x{:016x}", self.domain, gm_id),
                offset_ns,
                timestamp_ms: now_ms,
            });
            self.set_state(ClockSyncState::Holdover, now_ms);
            return self.state;
        }

        if abs_offset >= self.thresholds.degraded_offset_ns {
            self.consecutive_stable = 0;
            self.alerts.push(DomainAlert {
                code: "PTP_OFFSET_DEGRADED",
                severity: AlertSeverity::Critical,
                message: format!("域 {} 时钟偏移超出降级阈值：{} ns", self.domain, offset_ns),
                offset_ns,
                timestamp_ms: now_ms,
            });
            self.set_state(ClockSyncState::Degraded, now_ms);
        } else if abs_offset >= self.thresholds.warning_offset_ns {
            self.consecutive_stable = 0;
            self.alerts.push(DomainAlert {
                code: "PTP_OFFSET_WARNING",
                severity: AlertSeverity::Warning,
                message: format!("域 {} 时钟偏移超出告警阈值：{} ns", self.domain, offset_ns),
                offset_ns,
                timestamp_ms: now_ms,
            });
            self.set_state(ClockSyncState::Holdover, now_ms);
        } else if abs_offset <= self.thresholds.locked_offset_ns {
            match self.state {
                ClockSyncState::Locked => {
                    self.consecutive_stable = self.consecutive_stable.saturating_add(1);
                }
                ClockSyncState::Holdover | ClockSyncState::Degraded | ClockSyncState::LostSync => {
                    self.consecutive_stable = 1;
                    self.set_state(ClockSyncState::Recovering, now_ms);
                }
                ClockSyncState::Recovering => {
                    self.consecutive_stable = self.consecutive_stable.saturating_add(1);
                    if self.consecutive_stable >= self.thresholds.recovery_stable_samples {
                        self.alerts.push(DomainAlert {
                            code: "PTP_SYNC_RECOVERED",
                            severity: AlertSeverity::Info,
                            message: format!("域 {} 时钟同步已恢复锁定", self.domain),
                            offset_ns,
                            timestamp_ms: now_ms,
                        });
                        self.set_state(ClockSyncState::Locked, now_ms);
                    }
                }
            }
        }
        self.state
    }

    pub fn trigger_failover(
        &mut self,
        new_gm_id: u64,
        now_ms: u64,
    ) -> Result<ClockSyncState, PtpAudioError> {
        if new_gm_id == self.active_gm_id {
            return Err(PtpAudioError::InvalidClockTransition {
                from: format!("0x{:016x}", self.active_gm_id),
                to: format!("0x{:016x}", new_gm_id),
            });
        }
        self.active_gm_id = new_gm_id;
        self.consecutive_stable = 0;
        self.last_announce_ms = now_ms;
        self.alerts.push(DomainAlert {
            code: "PTP_FAILOVER_TRIGGERED",
            severity: AlertSeverity::Warning,
            message: format!(
                "域 {} 已触发主备倒换至节点 0x{:016x}",
                self.domain, new_gm_id
            ),
            offset_ns: 0,
            timestamp_ms: now_ms,
        });
        self.set_state(ClockSyncState::Holdover, now_ms);
        Ok(self.state)
    }
}

#[cfg(test)]
mod tests;

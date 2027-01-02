use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::net::Ipv4Addr;

const AES67_SDP_VERSION: u32 = 0;
const AES67_MIN_DYNAMIC_PT: u8 = 96;
const AES67_MAX_DYNAMIC_PT: u8 = 127;
const AES67_RTP_PORT_MIN: u16 = 1024;
const AES67_RTP_PORT_MAX: u16 = 65534;
const AES67_MIN_MULTICAST_TTL: u8 = 1;
const AES67_MAX_MULTICAST_TTL: u8 = 255;
const AES67_MAX_PTP_DOMAIN: u8 = 127;
const AES67_SAP_VERSION: u8 = 1;
const AES67_SAP_MCAST_PORT: u16 = 9875;
const AES67_MIN_CHANNELS: u16 = 1;
const AES67_MAX_CHANNELS: u16 = 64;
const AES67_DEFAULT_SESSION_TIMEOUT_SECS: u64 = 300;
const AES67_DEFAULT_TTL: u8 = 32;
const AES67_SAP_PAYLOAD_TYPE: &str = "application/sdp";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Aes67SdpError {
    EmptyDocument,
    InvalidLineFormat {
        line: usize,
        detail: String,
    },
    MissingMandatoryField {
        field: char,
    },
    InvalidVersion {
        raw: String,
    },
    InvalidOrigin {
        raw: String,
    },
    InvalidConnectionAddress {
        raw: String,
    },
    NotMulticastAddress {
        ip: Ipv4Addr,
    },
    InvalidMulticastTtl {
        ttl: u8,
    },
    InvalidAudioMediaLine {
        raw: String,
    },
    InvalidPort {
        raw: String,
    },
    OddRtpPort {
        port: u16,
    },
    PortOutOfRange {
        port: u16,
    },
    InvalidPayloadType {
        raw: String,
    },
    UnsupportedCodec {
        codec: String,
    },
    UnsupportedSampleRate {
        sample_rate_hz: u32,
    },
    InvalidChannelCount {
        channels: u16,
    },
    InvalidPacketTimeUs {
        ptime_us: u32,
    },
    InvalidMediaClock {
        raw: String,
    },
    InvalidPtpClockRef {
        raw: String,
    },
    InvalidPtpDomain {
        domain: u8,
    },
    InvalidPtpGrandmasterId {
        raw: String,
    },
    InvalidTiming {
        raw: String,
    },
    InvalidSapHeader {
        detail: String,
    },
    SessionNotFound {
        key: String,
    },
    PortConflict {
        address: Ipv4Addr,
        port: u16,
        existing_session: String,
    },
    ClockDomainMismatch {
        expected_domain: u8,
        actual_domain: u8,
    },
}

impl fmt::Display for Aes67SdpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyDocument => write!(f, "SDP 会话描述为空"),
            Self::InvalidLineFormat { line, detail } => {
                write!(f, "SDP 第 {} 行格式无效：{}", line, detail)
            }
            Self::MissingMandatoryField { field } => {
                write!(f, "缺少必填 SDP 字段：{}=...", field)
            }
            Self::InvalidVersion { raw } => {
                write!(f, "不支持的 SDP 协议版本：{}", raw)
            }
            Self::InvalidOrigin { raw } => {
                write!(f, "无效的 SDP 源字段 o=：{}", raw)
            }
            Self::InvalidConnectionAddress { raw } => {
                write!(f, "无效的 SDP 连接地址 c=：{}", raw)
            }
            Self::NotMulticastAddress { ip } => {
                write!(f, "目标地址 {} 不是合法的 IPv4 多播地址", ip)
            }
            Self::InvalidMulticastTtl { ttl } => {
                write!(f, "多播 TTL 超出合法范围（1..=255）：{}", ttl)
            }
            Self::InvalidAudioMediaLine { raw } => {
                write!(f, "无效的音频媒体行 m=：{}", raw)
            }
            Self::InvalidPort { raw } => {
                write!(f, "无效的端口号：{}", raw)
            }
            Self::OddRtpPort { port } => {
                write!(f, "RTP 多播端口必须为偶数：{}", port)
            }
            Self::PortOutOfRange { port } => {
                write!(f, "RTP 多播端口超出允许范围（1024..=65534）：{}", port)
            }
            Self::InvalidPayloadType { raw } => {
                write!(f, "动态 RTP 载荷类型超出范围（96..=127）：{}", raw)
            }
            Self::UnsupportedCodec { codec } => {
                write!(f, "不支持的 AES67 音频编码格式：{}", codec)
            }
            Self::UnsupportedSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "不支持的 AES67 采样率（仅允许 44100/48000/96000 Hz）：{} Hz",
                    sample_rate_hz
                )
            }
            Self::InvalidChannelCount { channels } => {
                write!(f, "声道数超出 AES67 允许范围（1..=64）：{}", channels)
            }
            Self::InvalidPacketTimeUs { ptime_us } => {
                write!(f, "不支持的打包时长 ptime（微秒）：{}", ptime_us)
            }
            Self::InvalidMediaClock { raw } => {
                write!(f, "无效的媒体时钟属性 a=mediaclk：{}", raw)
            }
            Self::InvalidPtpClockRef { raw } => {
                write!(f, "无效的 PTP 参考时钟属性 a=ts-refclk：{}", raw)
            }
            Self::InvalidPtpDomain { domain } => {
                write!(f, "PTP 域号超出 IEEE 1588 合法范围（0..=127）：{}", domain)
            }
            Self::InvalidPtpGrandmasterId { raw } => {
                write!(f, "无效的 PTP 主时钟标识（应为 8 字节十六进制）：{}", raw)
            }
            Self::InvalidTiming { raw } => {
                write!(f, "无效的 SDP 时间字段 t=：{}", raw)
            }
            Self::InvalidSapHeader { detail } => {
                write!(f, "无效的 SAP 报文头：{}", detail)
            }
            Self::SessionNotFound { key } => {
                write!(f, "未找到指定的 AES67 会话：{}", key)
            }
            Self::PortConflict {
                address,
                port,
                existing_session,
            } => {
                write!(
                    f,
                    "多播端点 {}:{} 已被会话 {} 占用",
                    address, port, existing_session
                )
            }
            Self::ClockDomainMismatch {
                expected_domain,
                actual_domain,
            } => {
                write!(
                    f,
                    "PTP 时钟域不匹配：期望域 {}，实际域 {}",
                    expected_domain, actual_domain
                )
            }
        }
    }
}

impl std::error::Error for Aes67SdpError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Aes67Encoding {
    L16,
    L24,
}

impl Aes67Encoding {
    pub fn parse_token(raw: &str) -> Result<Self, Aes67SdpError> {
        match raw.trim().to_ascii_uppercase().as_str() {
            "L16" => Ok(Self::L16),
            "L24" => Ok(Self::L24),
            _ => Err(Aes67SdpError::UnsupportedCodec {
                codec: raw.trim().to_string(),
            }),
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::L16 => "L16",
            Self::L24 => "L24",
        }
    }

    pub fn bytes_per_sample(&self) -> usize {
        match self {
            Self::L16 => 2,
            Self::L24 => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PtpGrandmasterId {
    octets: [u8; 8],
}

impl PtpGrandmasterId {
    pub fn from_octets(octets: [u8; 8]) -> Self {
        Self { octets }
    }

    pub fn parse(raw: &str) -> Result<Self, Aes67SdpError> {
        let trimmed = raw.trim();
        let parts: Vec<&str> = trimmed.split('-').collect();
        if parts.len() != 8 {
            return Err(Aes67SdpError::InvalidPtpGrandmasterId {
                raw: trimmed.to_string(),
            });
        }
        let mut octets = [0u8; 8];
        for (idx, part) in parts.iter().enumerate() {
            if part.len() != 2 {
                return Err(Aes67SdpError::InvalidPtpGrandmasterId {
                    raw: trimmed.to_string(),
                });
            }
            let val = u8::from_str_radix(part, 16).map_err(|_| {
                Aes67SdpError::InvalidPtpGrandmasterId {
                    raw: trimmed.to_string(),
                }
            })?;
            octets[idx] = val;
        }
        Ok(Self { octets })
    }

    pub fn octets(&self) -> [u8; 8] {
        self.octets
    }

    pub fn to_hyphen_hex(&self) -> String {
        let mut out = String::with_capacity(23);
        for (idx, byte) in self.octets.iter().enumerate() {
            if idx > 0 {
                out.push('-');
            }
            let _ = fmt::write(&mut out, format_args!("{:02X}", byte));
        }
        out
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PtpClockBinding {
    pub grandmaster_id: PtpGrandmasterId,
    pub domain: u8,
    pub media_clock_offset: u64,
    pub traceable: bool,
}

impl PtpClockBinding {
    pub fn new(
        grandmaster_id: PtpGrandmasterId,
        domain: u8,
        media_clock_offset: u64,
        traceable: bool,
    ) -> Result<Self, Aes67SdpError> {
        let binding = Self {
            grandmaster_id,
            domain,
            media_clock_offset,
            traceable,
        };
        binding.validate()?;
        Ok(binding)
    }

    pub fn validate(&self) -> Result<(), Aes67SdpError> {
        if self.domain > AES67_MAX_PTP_DOMAIN {
            return Err(Aes67SdpError::InvalidPtpDomain {
                domain: self.domain,
            });
        }
        Ok(())
    }

    pub fn parse_ts_refclk(raw: &str) -> Result<(PtpGrandmasterId, u8, bool), Aes67SdpError> {
        let trimmed = raw.trim();
        let rest = trimmed.strip_prefix("ptp=IEEE1588-2008:").ok_or_else(|| {
            Aes67SdpError::InvalidPtpClockRef {
                raw: trimmed.to_string(),
            }
        })?;
        if rest == "traceable" {
            return Ok((PtpGrandmasterId::from_octets([0u8; 8]), 0, true));
        }
        let mut segs = rest.split(':');
        let gm_str = segs
            .next()
            .ok_or_else(|| Aes67SdpError::InvalidPtpClockRef {
                raw: trimmed.to_string(),
            })?;
        let domain_str = segs
            .next()
            .ok_or_else(|| Aes67SdpError::InvalidPtpClockRef {
                raw: trimmed.to_string(),
            })?;
        if segs.next().is_some() {
            return Err(Aes67SdpError::InvalidPtpClockRef {
                raw: trimmed.to_string(),
            });
        }
        let gm = PtpGrandmasterId::parse(gm_str)?;
        let domain = domain_str
            .parse::<u8>()
            .map_err(|_| Aes67SdpError::InvalidPtpClockRef {
                raw: trimmed.to_string(),
            })?;
        if domain > AES67_MAX_PTP_DOMAIN {
            return Err(Aes67SdpError::InvalidPtpDomain { domain });
        }
        Ok((gm, domain, false))
    }

    pub fn parse_mediaclk(raw: &str) -> Result<u64, Aes67SdpError> {
        let trimmed = raw.trim();
        let rest =
            trimmed
                .strip_prefix("direct=")
                .ok_or_else(|| Aes67SdpError::InvalidMediaClock {
                    raw: trimmed.to_string(),
                })?;
        let offset_str = rest.split(' ').next().unwrap_or(rest);
        offset_str
            .parse::<u64>()
            .map_err(|_| Aes67SdpError::InvalidMediaClock {
                raw: trimmed.to_string(),
            })
    }

    pub fn to_ts_refclk_attr(&self) -> String {
        if self.traceable {
            "ptp=IEEE1588-2008:traceable".to_string()
        } else {
            format!(
                "ptp=IEEE1588-2008:{}:{}",
                self.grandmaster_id.to_hyphen_hex(),
                self.domain
            )
        }
    }

    pub fn to_mediaclk_attr(&self) -> String {
        format!("direct={}", self.media_clock_offset)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MulticastEndpoint {
    pub address: Ipv4Addr,
    pub ttl: u8,
    pub rtp_port: u16,
    pub rtcp_port: u16,
}

impl MulticastEndpoint {
    pub fn new(address: Ipv4Addr, ttl: u8, rtp_port: u16) -> Result<Self, Aes67SdpError> {
        let rtcp_port = rtp_port
            .checked_add(1)
            .ok_or(Aes67SdpError::PortOutOfRange { port: rtp_port })?;
        let endpoint = Self {
            address,
            ttl,
            rtp_port,
            rtcp_port,
        };
        endpoint.validate()?;
        Ok(endpoint)
    }

    pub fn validate(&self) -> Result<(), Aes67SdpError> {
        if !self.address.is_multicast() {
            return Err(Aes67SdpError::NotMulticastAddress { ip: self.address });
        }
        if self.ttl < AES67_MIN_MULTICAST_TTL || self.ttl > AES67_MAX_MULTICAST_TTL {
            return Err(Aes67SdpError::InvalidMulticastTtl { ttl: self.ttl });
        }
        if self.rtp_port < AES67_RTP_PORT_MIN || self.rtp_port > AES67_RTP_PORT_MAX {
            return Err(Aes67SdpError::PortOutOfRange {
                port: self.rtp_port,
            });
        }
        if !self.rtp_port.is_multiple_of(2) {
            return Err(Aes67SdpError::OddRtpPort {
                port: self.rtp_port,
            });
        }
        Ok(())
    }

    pub fn is_aes67_recommended_range(&self) -> bool {
        let o = self.address.octets();
        o[0] == 239 && o[1] == 69
    }

    pub fn is_link_local(&self) -> bool {
        let o = self.address.octets();
        o[0] == 224 && o[1] == 0 && o[2] == 0
    }

    pub fn to_connection_line(&self) -> String {
        format!("IN IP4 {}/{}", self.address, self.ttl)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Aes67MediaDescription {
    pub encoding: Aes67Encoding,
    pub payload_type: u8,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub packet_time_us: u32,
    pub endpoint: MulticastEndpoint,
    pub clock_binding: PtpClockBinding,
    pub recv_only: bool,
}

impl Aes67MediaDescription {
    pub fn validate(&self) -> Result<(), Aes67SdpError> {
        if self.payload_type < AES67_MIN_DYNAMIC_PT || self.payload_type > AES67_MAX_DYNAMIC_PT {
            return Err(Aes67SdpError::InvalidPayloadType {
                raw: self.payload_type.to_string(),
            });
        }
        if !matches!(self.sample_rate_hz, 44_100 | 48_000 | 96_000) {
            return Err(Aes67SdpError::UnsupportedSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.channels < AES67_MIN_CHANNELS || self.channels > AES67_MAX_CHANNELS {
            return Err(Aes67SdpError::InvalidChannelCount {
                channels: self.channels,
            });
        }
        if !matches!(self.packet_time_us, 125 | 250 | 333 | 1000 | 4000) {
            return Err(Aes67SdpError::InvalidPacketTimeUs {
                ptime_us: self.packet_time_us,
            });
        }
        self.endpoint.validate()?;
        self.clock_binding.validate()?;
        Ok(())
    }

    pub fn samples_per_packet(&self) -> u32 {
        (self.sample_rate_hz as u64 * self.packet_time_us as u64 / 1_000_000) as u32
    }

    pub fn payload_bytes_per_packet(&self) -> usize {
        self.samples_per_packet() as usize
            * self.channels as usize
            * self.encoding.bytes_per_sample()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Aes67Origin {
    pub username: String,
    pub session_id: u64,
    pub session_version: u64,
    pub address: Ipv4Addr,
}

impl Aes67Origin {
    pub fn parse(raw: &str) -> Result<Self, Aes67SdpError> {
        let trimmed = raw.trim();
        let parts: Vec<&str> = trimmed.split_whitespace().collect();
        if parts.len() != 6 || parts[3] != "IN" || parts[4] != "IP4" {
            return Err(Aes67SdpError::InvalidOrigin {
                raw: trimmed.to_string(),
            });
        }
        let session_id = parts[1]
            .parse::<u64>()
            .map_err(|_| Aes67SdpError::InvalidOrigin {
                raw: trimmed.to_string(),
            })?;
        let session_version =
            parts[2]
                .parse::<u64>()
                .map_err(|_| Aes67SdpError::InvalidOrigin {
                    raw: trimmed.to_string(),
                })?;
        let address = parts[5]
            .parse::<Ipv4Addr>()
            .map_err(|_| Aes67SdpError::InvalidOrigin {
                raw: trimmed.to_string(),
            })?;
        Ok(Self {
            username: parts[0].to_string(),
            session_id,
            session_version,
            address,
        })
    }

    pub fn to_sdp_value(&self) -> String {
        format!(
            "{} {} {} IN IP4 {}",
            self.username, self.session_id, self.session_version, self.address
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Aes67SdpSession {
    pub version: u32,
    pub origin: Aes67Origin,
    pub session_name: String,
    pub session_info: Option<String>,
    pub timing_start: u64,
    pub timing_stop: u64,
    pub media: Aes67MediaDescription,
    pub extra_attributes: BTreeMap<String, String>,
}

impl Aes67SdpSession {
    pub fn parse_sdp(input: &str) -> Result<Self, Aes67SdpError> {
        let trimmed_doc = input.trim();
        if trimmed_doc.is_empty() {
            return Err(Aes67SdpError::EmptyDocument);
        }

        let mut version: Option<u32> = None;
        let mut origin: Option<Aes67Origin> = None;
        let mut session_name: Option<String> = None;
        let mut session_info: Option<String> = None;
        let mut timing: Option<(u64, u64)> = None;
        let mut conn_endpoint: Option<(Ipv4Addr, u8)> = None;
        let mut media_header: Option<(u16, u8)> = None;
        let mut rtpmap: Option<(u8, Aes67Encoding, u32, u16)> = None;
        let mut ptime_us: Option<u32> = None;
        let mut ts_refclk: Option<(PtpGrandmasterId, u8, bool)> = None;
        let mut mediaclk_offset: Option<u64> = None;
        let mut recv_only = false;
        let mut extra_attributes = BTreeMap::new();

        for (idx, raw_line) in input.lines().enumerate() {
            let line = raw_line.trim();
            if line.is_empty() {
                continue;
            }
            let bytes = line.as_bytes();
            if bytes.len() < 2 || bytes[1] != b'=' {
                return Err(Aes67SdpError::InvalidLineFormat {
                    line: idx + 1,
                    detail: "每行必须符合 类型=值 格式".to_string(),
                });
            }
            let key = bytes[0] as char;
            let value = &line[2..];
            match key {
                'v' => {
                    let parsed =
                        value
                            .trim()
                            .parse::<u32>()
                            .map_err(|_| Aes67SdpError::InvalidVersion {
                                raw: value.to_string(),
                            })?;
                    if parsed != AES67_SDP_VERSION {
                        return Err(Aes67SdpError::InvalidVersion {
                            raw: value.to_string(),
                        });
                    }
                    version = Some(parsed);
                }
                'o' => {
                    origin = Some(Aes67Origin::parse(value)?);
                }
                's' => {
                    session_name = Some(value.trim().to_string());
                }
                'i' => {
                    session_info = Some(value.trim().to_string());
                }
                't' => {
                    let mut parts = value.split_whitespace();
                    let start = parts
                        .next()
                        .ok_or_else(|| Aes67SdpError::InvalidTiming {
                            raw: value.to_string(),
                        })?
                        .parse::<u64>()
                        .map_err(|_| Aes67SdpError::InvalidTiming {
                            raw: value.to_string(),
                        })?;
                    let stop = parts
                        .next()
                        .ok_or_else(|| Aes67SdpError::InvalidTiming {
                            raw: value.to_string(),
                        })?
                        .parse::<u64>()
                        .map_err(|_| Aes67SdpError::InvalidTiming {
                            raw: value.to_string(),
                        })?;
                    timing = Some((start, stop));
                }
                'c' => {
                    conn_endpoint = Some(parse_connection_line(value)?);
                }
                'm' => {
                    media_header = Some(parse_audio_media_line(value)?);
                }
                'a' => {
                    if value == "recvonly" {
                        recv_only = true;
                    } else if let Some((attr_key, attr_val)) = value.split_once(':') {
                        match attr_key {
                            "rtpmap" => {
                                rtpmap = Some(parse_rtpmap(attr_val)?);
                            }
                            "ptime" => {
                                ptime_us = Some(parse_ptime_us(attr_val)?);
                            }
                            "ts-refclk" => {
                                ts_refclk = Some(PtpClockBinding::parse_ts_refclk(attr_val)?);
                            }
                            "mediaclk" => {
                                mediaclk_offset = Some(PtpClockBinding::parse_mediaclk(attr_val)?);
                            }
                            _ => {
                                extra_attributes.insert(attr_key.to_string(), attr_val.to_string());
                            }
                        }
                    } else {
                        extra_attributes.insert(value.to_string(), String::new());
                    }
                }
                _ => {}
            }
        }

        let version = version.ok_or(Aes67SdpError::MissingMandatoryField { field: 'v' })?;
        let origin = origin.ok_or(Aes67SdpError::MissingMandatoryField { field: 'o' })?;
        let session_name =
            session_name.ok_or(Aes67SdpError::MissingMandatoryField { field: 's' })?;
        let (timing_start, timing_stop) =
            timing.ok_or(Aes67SdpError::MissingMandatoryField { field: 't' })?;
        let (address, ttl) =
            conn_endpoint.ok_or(Aes67SdpError::MissingMandatoryField { field: 'c' })?;
        let (rtp_port, m_pt) =
            media_header.ok_or(Aes67SdpError::MissingMandatoryField { field: 'm' })?;
        let (map_pt, encoding, sample_rate_hz, channels) =
            rtpmap.ok_or(Aes67SdpError::MissingMandatoryField { field: 'a' })?;
        if map_pt != m_pt {
            return Err(Aes67SdpError::InvalidPayloadType {
                raw: format!("{}!={}", m_pt, map_pt),
            });
        }
        let (gm_id, domain, traceable) =
            ts_refclk.ok_or(Aes67SdpError::MissingMandatoryField { field: 'a' })?;
        let offset = mediaclk_offset.unwrap_or(0);
        let packet_time_us = ptime_us.unwrap_or(1000);

        let endpoint = MulticastEndpoint::new(address, ttl, rtp_port)?;
        let clock_binding = PtpClockBinding::new(gm_id, domain, offset, traceable)?;
        let media = Aes67MediaDescription {
            encoding,
            payload_type: m_pt,
            sample_rate_hz,
            channels,
            packet_time_us,
            endpoint,
            clock_binding,
            recv_only,
        };
        let session = Self {
            version,
            origin,
            session_name,
            session_info,
            timing_start,
            timing_stop,
            media,
            extra_attributes,
        };
        session.validate()?;
        Ok(session)
    }

    pub fn validate(&self) -> Result<(), Aes67SdpError> {
        if self.version != AES67_SDP_VERSION {
            return Err(Aes67SdpError::InvalidVersion {
                raw: self.version.to_string(),
            });
        }
        if self.session_name.trim().is_empty() {
            return Err(Aes67SdpError::MissingMandatoryField { field: 's' });
        }
        self.media.validate()
    }

    pub fn session_key(&self) -> String {
        format!("{}:{}", self.origin.address, self.origin.session_id)
    }

    pub fn to_sdp_string(&self) -> String {
        let mut lines = Vec::new();
        lines.push(format!("v={}", self.version));
        lines.push(format!("o={}", self.origin.to_sdp_value()));
        lines.push(format!("s={}", self.session_name));
        if let Some(info) = &self.session_info {
            lines.push(format!("i={}", info));
        }
        lines.push(format!("c={}", self.media.endpoint.to_connection_line()));
        lines.push(format!("t={} {}", self.timing_start, self.timing_stop));
        lines.push(format!(
            "m=audio {} RTP/AVP {}",
            self.media.endpoint.rtp_port, self.media.payload_type
        ));
        lines.push(format!(
            "a=rtpmap:{} {}/{}/{}",
            self.media.payload_type,
            self.media.encoding.as_str(),
            self.media.sample_rate_hz,
            self.media.channels
        ));
        lines.push(format!(
            "a=ptime:{}",
            format_ptime_ms(self.media.packet_time_us)
        ));
        lines.push(format!(
            "a=ts-refclk:{}",
            self.media.clock_binding.to_ts_refclk_attr()
        ));
        lines.push(format!(
            "a=mediaclk:{}",
            self.media.clock_binding.to_mediaclk_attr()
        ));
        if self.media.recv_only {
            lines.push("a=recvonly".to_string());
        }
        for (k, v) in &self.extra_attributes {
            if v.is_empty() {
                lines.push(format!("a={}", k));
            } else {
                lines.push(format!("a={}:{}", k, v));
            }
        }
        let mut out = lines.join("\r\n");
        out.push_str("\r\n");
        out
    }
}

fn parse_connection_line(raw: &str) -> Result<(Ipv4Addr, u8), Aes67SdpError> {
    let trimmed = raw.trim();
    let parts: Vec<&str> = trimmed.split_whitespace().collect();
    if parts.len() != 3 || parts[0] != "IN" || parts[1] != "IP4" {
        return Err(Aes67SdpError::InvalidConnectionAddress {
            raw: trimmed.to_string(),
        });
    }
    let (ip_str, ttl_str) = match parts[2].split_once('/') {
        Some((ip, ttl)) => (ip, Some(ttl)),
        None => (parts[2], None),
    };
    let ip = ip_str
        .parse::<Ipv4Addr>()
        .map_err(|_| Aes67SdpError::InvalidConnectionAddress {
            raw: trimmed.to_string(),
        })?;
    if !ip.is_multicast() {
        return Err(Aes67SdpError::NotMulticastAddress { ip });
    }
    let ttl = match ttl_str {
        Some(t) => t
            .parse::<u8>()
            .map_err(|_| Aes67SdpError::InvalidMulticastTtl { ttl: 0 })?,
        None => AES67_DEFAULT_TTL,
    };
    if ttl < AES67_MIN_MULTICAST_TTL {
        return Err(Aes67SdpError::InvalidMulticastTtl { ttl });
    }
    Ok((ip, ttl))
}

fn parse_audio_media_line(raw: &str) -> Result<(u16, u8), Aes67SdpError> {
    let trimmed = raw.trim();
    let parts: Vec<&str> = trimmed.split_whitespace().collect();
    if parts.len() < 4 || parts[0] != "audio" || parts[2] != "RTP/AVP" {
        return Err(Aes67SdpError::InvalidAudioMediaLine {
            raw: trimmed.to_string(),
        });
    }
    let port = parts[1]
        .parse::<u16>()
        .map_err(|_| Aes67SdpError::InvalidPort {
            raw: parts[1].to_string(),
        })?;
    let pt = parts[3]
        .parse::<u8>()
        .map_err(|_| Aes67SdpError::InvalidPayloadType {
            raw: parts[3].to_string(),
        })?;
    if pt < AES67_MIN_DYNAMIC_PT || pt > AES67_MAX_DYNAMIC_PT {
        return Err(Aes67SdpError::InvalidPayloadType {
            raw: parts[3].to_string(),
        });
    }
    Ok((port, pt))
}

fn parse_rtpmap(raw: &str) -> Result<(u8, Aes67Encoding, u32, u16), Aes67SdpError> {
    let trimmed = raw.trim();
    let (pt_str, spec) =
        trimmed
            .split_once(' ')
            .ok_or_else(|| Aes67SdpError::InvalidAudioMediaLine {
                raw: trimmed.to_string(),
            })?;
    let pt = pt_str
        .parse::<u8>()
        .map_err(|_| Aes67SdpError::InvalidPayloadType {
            raw: pt_str.to_string(),
        })?;
    let segs: Vec<&str> = spec.split('/').collect();
    if segs.len() != 3 {
        return Err(Aes67SdpError::InvalidAudioMediaLine {
            raw: trimmed.to_string(),
        });
    }
    let encoding = Aes67Encoding::parse_token(segs[0])?;
    let sample_rate_hz = segs[1]
        .parse::<u32>()
        .map_err(|_| Aes67SdpError::UnsupportedSampleRate { sample_rate_hz: 0 })?;
    let channels = segs[2]
        .parse::<u16>()
        .map_err(|_| Aes67SdpError::InvalidChannelCount { channels: 0 })?;
    Ok((pt, encoding, sample_rate_hz, channels))
}

fn parse_ptime_us(raw: &str) -> Result<u32, Aes67SdpError> {
    let trimmed = raw.trim();
    let (int_part, frac_part) = match trimmed.split_once('.') {
        Some((i, f)) => (i, f),
        None => (trimmed, ""),
    };
    let ms = int_part
        .parse::<u32>()
        .map_err(|_| Aes67SdpError::InvalidPacketTimeUs { ptime_us: 0 })?;
    let mut frac_us = 0u32;
    let mut scale = 100u32;
    for b in frac_part.bytes().take(3) {
        if !b.is_ascii_digit() {
            return Err(Aes67SdpError::InvalidPacketTimeUs { ptime_us: 0 });
        }
        frac_us += (b - b'0') as u32 * scale;
        scale /= 10;
    }
    Ok(ms.saturating_mul(1000).saturating_add(frac_us))
}

fn format_ptime_ms(ptime_us: u32) -> String {
    let ms = ptime_us / 1000;
    let rem = ptime_us % 1000;
    if rem == 0 {
        format!("{}", ms)
    } else {
        let frac = format!("{:03}", rem);
        format!("{}.{}", ms, frac.trim_end_matches('0'))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SapMessageKind {
    Announcement,
    Deletion,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SapPacketHeader {
    pub version: u8,
    pub is_ipv6: bool,
    pub kind: SapMessageKind,
    pub is_encrypted: bool,
    pub is_compressed: bool,
    pub auth_length: u8,
    pub msg_id_hash: u16,
    pub originating_source: Ipv4Addr,
    pub payload_type: String,
}

impl SapPacketHeader {
    pub fn sap_multicast_port() -> u16 {
        AES67_SAP_MCAST_PORT
    }

    pub fn parse_bytes(data: &[u8]) -> Result<(Self, &[u8]), Aes67SdpError> {
        if data.len() < 8 {
            return Err(Aes67SdpError::InvalidSapHeader {
                detail: "报文长度小于最小头部 8 字节".to_string(),
            });
        }
        let flags = data[0];
        let version = (flags >> 5) & 0x07;
        if version != AES67_SAP_VERSION {
            return Err(Aes67SdpError::InvalidSapHeader {
                detail: format!("不支持的 SAP 版本：{}", version),
            });
        }
        let is_ipv6 = (flags & 0x10) != 0;
        if is_ipv6 {
            return Err(Aes67SdpError::InvalidSapHeader {
                detail: "当前仅支持 IPv4 SAP 源地址".to_string(),
            });
        }
        let kind = if (flags & 0x04) != 0 {
            SapMessageKind::Deletion
        } else {
            SapMessageKind::Announcement
        };
        let is_encrypted = (flags & 0x02) != 0;
        let is_compressed = (flags & 0x01) != 0;
        if is_encrypted || is_compressed {
            return Err(Aes67SdpError::InvalidSapHeader {
                detail: "暂不支持加密或压缩的 SAP 报文".to_string(),
            });
        }
        let auth_length = data[1];
        let msg_id_hash = u16::from_be_bytes([data[2], data[3]]);
        let originating_source = Ipv4Addr::new(data[4], data[5], data[6], data[7]);
        let auth_bytes = (auth_length as usize) * 4;
        let payload_start = 8usize.saturating_add(auth_bytes);
        if payload_start > data.len() {
            return Err(Aes67SdpError::InvalidSapHeader {
                detail: "SAP 鉴权字段长度越界".to_string(),
            });
        }
        let rest = &data[payload_start..];
        let nul_pos =
            rest.iter()
                .position(|b| *b == 0)
                .ok_or_else(|| Aes67SdpError::InvalidSapHeader {
                    detail: "缺少 SAP payload_type 终止符".to_string(),
                })?;
        let payload_type = std::str::from_utf8(&rest[..nul_pos])
            .map_err(|_| Aes67SdpError::InvalidSapHeader {
                detail: "SAP payload_type 不是合法 UTF-8".to_string(),
            })?
            .to_string();
        if payload_type != AES67_SAP_PAYLOAD_TYPE {
            return Err(Aes67SdpError::InvalidSapHeader {
                detail: format!("不支持的 SAP 载荷类型：{}", payload_type),
            });
        }
        let payload = &rest[nul_pos + 1..];
        Ok((
            Self {
                version,
                is_ipv6,
                kind,
                is_encrypted,
                is_compressed,
                auth_length,
                msg_id_hash,
                originating_source,
                payload_type,
            },
            payload,
        ))
    }

    pub fn encode_packet(&self, sdp_payload: &str) -> Vec<u8> {
        let mut flags = (self.version & 0x07) << 5;
        if self.is_ipv6 {
            flags |= 0x10;
        }
        if matches!(self.kind, SapMessageKind::Deletion) {
            flags |= 0x04;
        }
        if self.is_encrypted {
            flags |= 0x02;
        }
        if self.is_compressed {
            flags |= 0x01;
        }
        let mut buf = Vec::with_capacity(8 + self.payload_type.len() + 1 + sdp_payload.len());
        buf.push(flags);
        buf.push(self.auth_length);
        buf.extend_from_slice(&self.msg_id_hash.to_be_bytes());
        buf.extend_from_slice(&self.originating_source.octets());
        buf.extend_from_slice(self.payload_type.as_bytes());
        buf.push(0);
        buf.extend_from_slice(sdp_payload.as_bytes());
        buf
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SapSessionRecord {
    pub header: SapPacketHeader,
    pub session: Aes67SdpSession,
    pub last_seen_secs: u64,
    pub timeout_secs: u64,
}

impl SapSessionRecord {
    pub fn is_expired(&self, now_secs: u64) -> bool {
        now_secs.saturating_sub(self.last_seen_secs) >= self.timeout_secs
    }
}

#[derive(Debug, Clone)]
pub struct Aes67SessionRegistry {
    required_ptp_domain: Option<u8>,
    sessions: BTreeMap<String, SapSessionRecord>,
    occupied_endpoints: BTreeMap<(Ipv4Addr, u16), String>,
    seen_msg_hashes: BTreeSet<u16>,
}

impl Aes67SessionRegistry {
    pub fn new(required_ptp_domain: Option<u8>) -> Result<Self, Aes67SdpError> {
        if let Some(domain) = required_ptp_domain
            && domain > AES67_MAX_PTP_DOMAIN
        {
            return Err(Aes67SdpError::InvalidPtpDomain { domain });
        }
        Ok(Self {
            required_ptp_domain,
            sessions: BTreeMap::new(),
            occupied_endpoints: BTreeMap::new(),
            seen_msg_hashes: BTreeSet::new(),
        })
    }

    pub fn ingest_sap_packet(
        &mut self,
        packet: &[u8],
        now_secs: u64,
    ) -> Result<String, Aes67SdpError> {
        let (header, payload) = SapPacketHeader::parse_bytes(packet)?;
        let sdp_text =
            std::str::from_utf8(payload).map_err(|_| Aes67SdpError::InvalidSapHeader {
                detail: "SAP SDP 载荷不是合法 UTF-8".to_string(),
            })?;
        let session = Aes67SdpSession::parse_sdp(sdp_text)?;
        let key = session.session_key();
        match header.kind {
            SapMessageKind::Deletion => {
                let _ = self.remove_session(&key)?;
                Ok(key)
            }
            SapMessageKind::Announcement => self.register_session(header, session, now_secs),
        }
    }

    pub fn register_session(
        &mut self,
        header: SapPacketHeader,
        session: Aes67SdpSession,
        now_secs: u64,
    ) -> Result<String, Aes67SdpError> {
        session.validate()?;
        if let Some(expected_domain) = self.required_ptp_domain
            && session.media.clock_binding.domain != expected_domain
        {
            return Err(Aes67SdpError::ClockDomainMismatch {
                expected_domain,
                actual_domain: session.media.clock_binding.domain,
            });
        }
        let key = session.session_key();
        let endpoint_key = (
            session.media.endpoint.address,
            session.media.endpoint.rtp_port,
        );
        if let Some(existing) = self.occupied_endpoints.get(&endpoint_key)
            && existing != &key
        {
            return Err(Aes67SdpError::PortConflict {
                address: endpoint_key.0,
                port: endpoint_key.1,
                existing_session: existing.clone(),
            });
        }
        if let Some(prev) = self.sessions.get(&key) {
            let prev_ep = (
                prev.session.media.endpoint.address,
                prev.session.media.endpoint.rtp_port,
            );
            if prev_ep != endpoint_key {
                self.occupied_endpoints.remove(&prev_ep);
            }
        }
        self.occupied_endpoints.insert(endpoint_key, key.clone());
        self.seen_msg_hashes.insert(header.msg_id_hash);
        self.sessions.insert(
            key.clone(),
            SapSessionRecord {
                header,
                session,
                last_seen_secs: now_secs,
                timeout_secs: AES67_DEFAULT_SESSION_TIMEOUT_SECS,
            },
        );
        Ok(key)
    }

    pub fn remove_session(&mut self, key: &str) -> Result<SapSessionRecord, Aes67SdpError> {
        let record = self
            .sessions
            .remove(key)
            .ok_or_else(|| Aes67SdpError::SessionNotFound {
                key: key.to_string(),
            })?;
        let ep = (
            record.session.media.endpoint.address,
            record.session.media.endpoint.rtp_port,
        );
        self.occupied_endpoints.remove(&ep);
        Ok(record)
    }

    pub fn prune_expired(&mut self, now_secs: u64) -> usize {
        let expired: Vec<String> = self
            .sessions
            .iter()
            .filter(|(_, rec)| rec.is_expired(now_secs))
            .map(|(k, _)| k.clone())
            .collect();
        let count = expired.len();
        for key in expired {
            let _ = self.remove_session(&key);
        }
        count
    }

    pub fn rebind_ptp_clock(
        &mut self,
        key: &str,
        new_clock: PtpClockBinding,
    ) -> Result<(), Aes67SdpError> {
        new_clock.validate()?;
        if let Some(expected_domain) = self.required_ptp_domain
            && new_clock.domain != expected_domain
        {
            return Err(Aes67SdpError::ClockDomainMismatch {
                expected_domain,
                actual_domain: new_clock.domain,
            });
        }
        let rec = self
            .sessions
            .get_mut(key)
            .ok_or_else(|| Aes67SdpError::SessionNotFound {
                key: key.to_string(),
            })?;
        rec.session.media.clock_binding = new_clock;
        Ok(())
    }

    pub fn check_port_available(
        &self,
        address: Ipv4Addr,
        rtp_port: u16,
    ) -> Result<(), Aes67SdpError> {
        let ep = (address, rtp_port);
        if let Some(existing) = self.occupied_endpoints.get(&ep) {
            return Err(Aes67SdpError::PortConflict {
                address,
                port: rtp_port,
                existing_session: existing.clone(),
            });
        }
        Ok(())
    }

    pub fn get_session(&self, key: &str) -> Option<&SapSessionRecord> {
        self.sessions.get(key)
    }

    pub fn active_keys(&self) -> Vec<String> {
        self.sessions.keys().cloned().collect()
    }

    pub fn active_count(&self) -> usize {
        self.sessions.len()
    }

    pub fn seen_hash_count(&self) -> usize {
        self.seen_msg_hashes.len()
    }
}

#[cfg(test)]
mod tests;

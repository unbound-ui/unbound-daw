use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const SAP_MULTICAST_ADDR_BYTES: [u8; 4] = [239, 255, 255, 255];
const SAP_MULTICAST_PORT_NUM: u16 = 9875;
const SAP_HEADER_VERSION: u8 = 1;
const SAP_MIN_HEADER_LEN: usize = 8;
const SAP_MAX_PACKET_LEN: usize = 65507;
const SAP_MIME_SDP: &str = "application/sdp";
const AES67_SUPPORTED_SAMPLE_RATES: [u32; 3] = [44100, 48000, 96000];
const AES67_DEFAULT_PTIME_US: u32 = 1000;
const AES67_MIN_CHANNELS: u16 = 1;
const AES67_MAX_CHANNELS: u16 = 64;
const DEFAULT_LEASE_TTL_MS: u64 = 300_000;
const DEFAULT_MULTICAST_TTL: u8 = 32;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SdpSapSpecError {
    EmptyInput,
    PacketTooShort { actual: usize, minimum: usize },
    PacketTooLarge { actual: usize, maximum: usize },
    UnsupportedSapVersion { version: u8 },
    CompressedPayloadUnsupported,
    EncryptedPayloadUnsupported,
    InvalidSapAddressType,
    InvalidSapPayloadType { payload_type: String },
    InvalidUtf8 { detail: String },
    MissingRequiredField { field: &'static str },
    InvalidFieldFormat { field: &'static str, value: String },
    InvalidIpv4Address { value: String },
    NonMulticastDestination { address: String },
    InvalidPort { value: String },
    UnsupportedSampleRate { rate_hz: u32 },
    UnsupportedChannelCount { channels: u16 },
    UnsupportedEncoding { encoding: String },
    InvalidPacketTime { ptime_us: u32 },
    InvalidMediaFormat { value: String },
    InvalidOriginLine { value: String },
    InvalidConnectionLine { value: String },
    InvalidPtpClockRef { value: String },
    StreamNotFound { key: String },
    InvalidTimeStamp { now_ms: u64, last_ms: u64 },
}

impl fmt::Display for SdpSapSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyInput => write!(f, "输入数据为空"),
            Self::PacketTooShort { actual, minimum } => {
                write!(
                    f,
                    "SAP 数据包长度不足：实际 {actual} 字节，最小 {minimum} 字节"
                )
            }
            Self::PacketTooLarge { actual, maximum } => {
                write!(
                    f,
                    "SAP 数据包超出上限：实际 {actual} 字节，最大 {maximum} 字节"
                )
            }
            Self::UnsupportedSapVersion { version } => {
                write!(f, "不支持的 SAP 协议版本：{version}")
            }
            Self::CompressedPayloadUnsupported => write!(f, "暂不支持压缩载荷的 SAP 宣告"),
            Self::EncryptedPayloadUnsupported => write!(f, "暂不支持加密载荷的 SAP 宣告"),
            Self::InvalidSapAddressType => write!(f, "当前规范仅支持 IPv4 源地址的 SAP 宣告"),
            Self::InvalidSapPayloadType { payload_type } => {
                write!(f, "无效的 SAP 载荷 MIME 类型：{payload_type}")
            }
            Self::InvalidUtf8 { detail } => write!(f, "无效的 UTF-8 编码：{detail}"),
            Self::MissingRequiredField { field } => write!(f, "缺少必填 SDP 字段：{field}"),
            Self::InvalidFieldFormat { field, value } => {
                write!(f, "SDP 字段 {field} 格式无效：{value}")
            }
            Self::InvalidIpv4Address { value } => write!(f, "无效的 IPv4 地址：{value}"),
            Self::NonMulticastDestination { address } => {
                write!(f, "目标地址不是组播地址：{address}")
            }
            Self::InvalidPort { value } => write!(f, "无效的端口号：{value}"),
            Self::UnsupportedSampleRate { rate_hz } => {
                write!(f, "不支持的 AES67 采样率：{rate_hz} Hz")
            }
            Self::UnsupportedChannelCount { channels } => {
                write!(f, "不支持的音频通道数：{channels}")
            }
            Self::UnsupportedEncoding { encoding } => write!(f, "不支持的音频编码格式：{encoding}"),
            Self::InvalidPacketTime { ptime_us } => {
                write!(f, "无效的打包时长 ptime：{ptime_us} 微秒")
            }
            Self::InvalidMediaFormat { value } => write!(f, "无效的 SDP 媒体描述行：{value}"),
            Self::InvalidOriginLine { value } => write!(f, "无效的 SDP 源信息行 o=：{value}"),
            Self::InvalidConnectionLine { value } => write!(f, "无效的 SDP 连接行 c=：{value}"),
            Self::InvalidPtpClockRef { value } => write!(f, "无效的 PTP 时钟引用：{value}"),
            Self::StreamNotFound { key } => write!(f, "未找到对应的音频流记录：{key}"),
            Self::InvalidTimeStamp { now_ms, last_ms } => {
                write!(f, "时间戳倒退：当前 {now_ms} ms 早于上次 {last_ms} ms")
            }
        }
    }
}

impl std::error::Error for SdpSapSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Ipv4AddrSpec {
    pub octets: [u8; 4],
}

impl Ipv4AddrSpec {
    pub fn new(a: u8, b: u8, c: u8, d: u8) -> Self {
        Self {
            octets: [a, b, c, d],
        }
    }

    pub fn is_multicast(&self) -> bool {
        (224..=239).contains(&self.octets[0])
    }

    pub fn is_aes67_recommended_range(&self) -> bool {
        self.octets[0] == 239 && self.octets[1] == 69
    }

    pub fn is_sap_global_announce(&self) -> bool {
        self.octets == SAP_MULTICAST_ADDR_BYTES
    }
}

impl fmt::Display for Ipv4AddrSpec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}.{}.{}.{}",
            self.octets[0], self.octets[1], self.octets[2], self.octets[3]
        )
    }
}

pub fn sap_multicast_ipv4() -> Ipv4AddrSpec {
    Ipv4AddrSpec {
        octets: SAP_MULTICAST_ADDR_BYTES,
    }
}

pub fn sap_multicast_port() -> u16 {
    SAP_MULTICAST_PORT_NUM
}

pub fn parse_ipv4(text: &str) -> Result<Ipv4AddrSpec, SdpSapSpecError> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err(SdpSapSpecError::EmptyInput);
    }
    let mut parts = trimmed.split('.');
    let mut octets = [0u8; 4];
    for slot in &mut octets {
        let part = parts
            .next()
            .ok_or_else(|| SdpSapSpecError::InvalidIpv4Address {
                value: trimmed.to_string(),
            })?;
        if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
            return Err(SdpSapSpecError::InvalidIpv4Address {
                value: trimmed.to_string(),
            });
        }
        *slot = part
            .parse::<u8>()
            .map_err(|_| SdpSapSpecError::InvalidIpv4Address {
                value: trimmed.to_string(),
            })?;
    }
    if parts.next().is_some() {
        return Err(SdpSapSpecError::InvalidIpv4Address {
            value: trimmed.to_string(),
        });
    }
    Ok(Ipv4AddrSpec { octets })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SapMessageKind {
    Announcement,
    Deletion,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SapHeader {
    pub version: u8,
    pub address_type_ipv6: bool,
    pub kind: SapMessageKind,
    pub encrypted: bool,
    pub compressed: bool,
    pub auth_len_words: u8,
    pub msg_id_hash: u16,
    pub originating_source: Ipv4AddrSpec,
    pub payload_type: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SapPacket {
    pub header: SapHeader,
    pub payload: String,
}

pub fn parse_sap_packet(bytes: &[u8]) -> Result<SapPacket, SdpSapSpecError> {
    if bytes.is_empty() {
        return Err(SdpSapSpecError::EmptyInput);
    }
    if bytes.len() < SAP_MIN_HEADER_LEN {
        return Err(SdpSapSpecError::PacketTooShort {
            actual: bytes.len(),
            minimum: SAP_MIN_HEADER_LEN,
        });
    }
    if bytes.len() > SAP_MAX_PACKET_LEN {
        return Err(SdpSapSpecError::PacketTooLarge {
            actual: bytes.len(),
            maximum: SAP_MAX_PACKET_LEN,
        });
    }

    let flags = bytes[0];
    let version = (flags >> 5) & 0x07;
    if version != SAP_HEADER_VERSION {
        return Err(SdpSapSpecError::UnsupportedSapVersion { version });
    }
    let address_type_ipv6 = (flags & 0x10) != 0;
    if address_type_ipv6 {
        return Err(SdpSapSpecError::InvalidSapAddressType);
    }
    let kind = if (flags & 0x04) != 0 {
        SapMessageKind::Deletion
    } else {
        SapMessageKind::Announcement
    };
    let encrypted = (flags & 0x02) != 0;
    if encrypted {
        return Err(SdpSapSpecError::EncryptedPayloadUnsupported);
    }
    let compressed = (flags & 0x01) != 0;
    if compressed {
        return Err(SdpSapSpecError::CompressedPayloadUnsupported);
    }

    let auth_len_words = bytes[1];
    let msg_id_hash = u16::from_be_bytes([bytes[2], bytes[3]]);
    let originating_source = Ipv4AddrSpec::new(bytes[4], bytes[5], bytes[6], bytes[7]);

    let auth_len_bytes = usize::from(auth_len_words) * 4;
    let cursor = SAP_MIN_HEADER_LEN + auth_len_bytes;
    if cursor >= bytes.len() {
        return Err(SdpSapSpecError::PacketTooShort {
            actual: bytes.len(),
            minimum: cursor + 1,
        });
    }

    let remainder = &bytes[cursor..];
    let (payload_type, payload_bytes) =
        if let Some(nul_pos) = remainder.iter().position(|b| *b == 0) {
            let mime_raw = std::str::from_utf8(&remainder[..nul_pos]).map_err(|err| {
                SdpSapSpecError::InvalidUtf8 {
                    detail: err.to_string(),
                }
            })?;
            if mime_raw != SAP_MIME_SDP {
                return Err(SdpSapSpecError::InvalidSapPayloadType {
                    payload_type: mime_raw.to_string(),
                });
            }
            (mime_raw.to_string(), &remainder[nul_pos + 1..])
        } else {
            (SAP_MIME_SDP.to_string(), remainder)
        };

    let payload = std::str::from_utf8(payload_bytes)
        .map_err(|err| SdpSapSpecError::InvalidUtf8 {
            detail: err.to_string(),
        })?
        .to_string();

    if payload.trim().is_empty() {
        return Err(SdpSapSpecError::MissingRequiredField {
            field: "SDP 载荷"
        });
    }

    Ok(SapPacket {
        header: SapHeader {
            version,
            address_type_ipv6,
            kind,
            encrypted,
            compressed,
            auth_len_words,
            msg_id_hash,
            originating_source,
            payload_type,
        },
        payload,
    })
}

pub fn encode_sap_packet(packet: &SapPacket) -> Result<Vec<u8>, SdpSapSpecError> {
    if packet.header.version != SAP_HEADER_VERSION {
        return Err(SdpSapSpecError::UnsupportedSapVersion {
            version: packet.header.version,
        });
    }
    if packet.header.address_type_ipv6 {
        return Err(SdpSapSpecError::InvalidSapAddressType);
    }
    if packet.header.encrypted {
        return Err(SdpSapSpecError::EncryptedPayloadUnsupported);
    }
    if packet.header.compressed {
        return Err(SdpSapSpecError::CompressedPayloadUnsupported);
    }
    if packet.header.payload_type != SAP_MIME_SDP {
        return Err(SdpSapSpecError::InvalidSapPayloadType {
            payload_type: packet.header.payload_type.clone(),
        });
    }
    if packet.payload.trim().is_empty() {
        return Err(SdpSapSpecError::MissingRequiredField {
            field: "SDP 载荷"
        });
    }

    let mut flags = (packet.header.version & 0x07) << 5;
    if packet.header.kind == SapMessageKind::Deletion {
        flags |= 0x04;
    }

    let mime_bytes = packet.header.payload_type.as_bytes();
    let payload_bytes = packet.payload.as_bytes();
    let total_len = SAP_MIN_HEADER_LEN + mime_bytes.len() + 1 + payload_bytes.len();
    if total_len > SAP_MAX_PACKET_LEN {
        return Err(SdpSapSpecError::PacketTooLarge {
            actual: total_len,
            maximum: SAP_MAX_PACKET_LEN,
        });
    }

    let mut out = Vec::with_capacity(total_len);
    out.push(flags);
    out.push(0);
    out.extend_from_slice(&packet.header.msg_id_hash.to_be_bytes());
    out.extend_from_slice(&packet.header.originating_source.octets);
    out.extend_from_slice(mime_bytes);
    out.push(0);
    out.extend_from_slice(payload_bytes);
    Ok(out)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AudioEncoding {
    L16,
    L24,
    PcmFloat32,
}

impl AudioEncoding {
    pub fn as_sdp_name(&self) -> &'static str {
        match self {
            Self::L16 => "L16",
            Self::L24 => "L24",
            Self::PcmFloat32 => "L32",
        }
    }

    pub fn from_sdp_name(name: &str) -> Result<Self, SdpSapSpecError> {
        if name.eq_ignore_ascii_case("L16") {
            Ok(Self::L16)
        } else if name.eq_ignore_ascii_case("L24") {
            Ok(Self::L24)
        } else if name.eq_ignore_ascii_case("L32") {
            Ok(Self::PcmFloat32)
        } else {
            Err(SdpSapSpecError::UnsupportedEncoding {
                encoding: name.to_string(),
            })
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PtpDomainRef {
    pub version: String,
    pub grandmaster_id: String,
    pub domain_number: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MediaClkMode {
    Direct { offset: u64 },
    Other { raw: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SdpOrigin {
    pub username: String,
    pub session_id: String,
    pub session_version: String,
    pub net_type: String,
    pub addr_type: String,
    pub unicast_address: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SdpConnection {
    pub net_type: String,
    pub addr_type: String,
    pub multicast_address: Ipv4AddrSpec,
    pub ttl: u8,
    pub address_count: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SdpAudioMedia {
    pub port: u16,
    pub protocol: String,
    pub payload_type: u8,
    pub encoding: AudioEncoding,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub ptime_us: Option<u32>,
    pub max_ptime_us: Option<u32>,
    pub framecount: Option<u32>,
    pub recvonly: bool,
    pub sendonly: bool,
    pub sendrecv: bool,
    pub ts_refclk: Option<PtpDomainRef>,
    pub mediaclk: Option<MediaClkMode>,
    pub channel_order: Option<String>,
    pub fmtp: Option<String>,
    pub keywords: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SdpSessionDescription {
    pub version: u8,
    pub origin: SdpOrigin,
    pub session_name: String,
    pub session_info: Option<String>,
    pub connection: SdpConnection,
    pub timing_start: u64,
    pub timing_stop: u64,
    pub audio_media: SdpAudioMedia,
    pub attributes: BTreeMap<String, Vec<String>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StreamOriginKind {
    Aes67Standard,
    DanteAes67,
    GenericRtp,
}

fn parse_origin_line(value: &str) -> Result<SdpOrigin, SdpSapSpecError> {
    let tokens: Vec<&str> = value.split_whitespace().collect();
    if tokens.len() != 6 {
        return Err(SdpSapSpecError::InvalidOriginLine {
            value: value.to_string(),
        });
    }
    Ok(SdpOrigin {
        username: tokens[0].to_string(),
        session_id: tokens[1].to_string(),
        session_version: tokens[2].to_string(),
        net_type: tokens[3].to_string(),
        addr_type: tokens[4].to_string(),
        unicast_address: tokens[5].to_string(),
    })
}

fn parse_connection_line(
    value: &str,
    require_multicast: bool,
) -> Result<SdpConnection, SdpSapSpecError> {
    let tokens: Vec<&str> = value.split_whitespace().collect();
    if tokens.len() != 3 {
        return Err(SdpSapSpecError::InvalidConnectionLine {
            value: value.to_string(),
        });
    }
    let addr_spec = tokens[2];
    let mut addr_parts = addr_spec.split('/');
    let ip_part = addr_parts
        .next()
        .ok_or_else(|| SdpSapSpecError::InvalidConnectionLine {
            value: value.to_string(),
        })?;
    let multicast_address = parse_ipv4(ip_part)?;
    if require_multicast && !multicast_address.is_multicast() {
        return Err(SdpSapSpecError::NonMulticastDestination {
            address: multicast_address.to_string(),
        });
    }
    let ttl = match addr_parts.next() {
        Some(ttl_str) => {
            ttl_str
                .parse::<u8>()
                .map_err(|_| SdpSapSpecError::InvalidConnectionLine {
                    value: value.to_string(),
                })?
        }
        None => DEFAULT_MULTICAST_TTL,
    };
    let address_count = match addr_parts.next() {
        Some(cnt_str) => {
            cnt_str
                .parse::<u16>()
                .map_err(|_| SdpSapSpecError::InvalidConnectionLine {
                    value: value.to_string(),
                })?
        }
        None => 1,
    };
    if addr_parts.next().is_some() || address_count == 0 {
        return Err(SdpSapSpecError::InvalidConnectionLine {
            value: value.to_string(),
        });
    }
    Ok(SdpConnection {
        net_type: tokens[0].to_string(),
        addr_type: tokens[1].to_string(),
        multicast_address,
        ttl,
        address_count,
    })
}

fn parse_ptime_to_us(value: &str) -> Result<u32, SdpSapSpecError> {
    let trimmed = value.trim();
    let ms = trimmed
        .parse::<f64>()
        .map_err(|_| SdpSapSpecError::InvalidFieldFormat {
            field: "ptime",
            value: trimmed.to_string(),
        })?;
    if !ms.is_finite() || ms <= 0.0 || ms > 1000.0 {
        return Err(SdpSapSpecError::InvalidFieldFormat {
            field: "ptime",
            value: trimmed.to_string(),
        });
    }
    let us = (ms * 1000.0).round() as u32;
    if us == 0 {
        return Err(SdpSapSpecError::InvalidPacketTime { ptime_us: us });
    }
    Ok(us)
}

fn parse_ts_refclk(value: &str) -> Result<PtpDomainRef, SdpSapSpecError> {
    let trimmed = value.trim();
    if let Some(rest) = trimmed.strip_prefix("ptp=") {
        let mut parts = rest.split(':');
        let version = parts.next().filter(|s| !s.is_empty()).ok_or_else(|| {
            SdpSapSpecError::InvalidPtpClockRef {
                value: trimmed.to_string(),
            }
        })?;
        let grandmaster_id = parts.next().filter(|s| !s.is_empty()).ok_or_else(|| {
            SdpSapSpecError::InvalidPtpClockRef {
                value: trimmed.to_string(),
            }
        })?;
        let domain_number =
            match parts.next() {
                Some(dom_str) => Some(dom_str.parse::<u8>().map_err(|_| {
                    SdpSapSpecError::InvalidPtpClockRef {
                        value: trimmed.to_string(),
                    }
                })?),
                None => None,
            };
        if parts.next().is_some() {
            return Err(SdpSapSpecError::InvalidPtpClockRef {
                value: trimmed.to_string(),
            });
        }
        Ok(PtpDomainRef {
            version: version.to_string(),
            grandmaster_id: grandmaster_id.to_string(),
            domain_number,
        })
    } else {
        Err(SdpSapSpecError::InvalidPtpClockRef {
            value: trimmed.to_string(),
        })
    }
}

fn parse_mediaclk(value: &str) -> MediaClkMode {
    let trimmed = value.trim();
    if let Some(rest) = trimmed.strip_prefix("direct=")
        && let Ok(offset) = rest.parse::<u64>()
    {
        return MediaClkMode::Direct { offset };
    }
    MediaClkMode::Other {
        raw: trimmed.to_string(),
    }
}

fn parse_rtpmap_payload(value: &str) -> Result<(u8, AudioEncoding, u32, u16), SdpSapSpecError> {
    let mut parts = value.split_whitespace();
    let pt_str = parts
        .next()
        .ok_or_else(|| SdpSapSpecError::InvalidFieldFormat {
            field: "rtpmap",
            value: value.to_string(),
        })?;
    let payload_type = pt_str
        .parse::<u8>()
        .map_err(|_| SdpSapSpecError::InvalidFieldFormat {
            field: "rtpmap",
            value: value.to_string(),
        })?;
    let spec = parts
        .next()
        .ok_or_else(|| SdpSapSpecError::InvalidFieldFormat {
            field: "rtpmap",
            value: value.to_string(),
        })?;
    let mut spec_parts = spec.split('/');
    let enc_str = spec_parts
        .next()
        .ok_or_else(|| SdpSapSpecError::InvalidFieldFormat {
            field: "rtpmap",
            value: value.to_string(),
        })?;
    let encoding = AudioEncoding::from_sdp_name(enc_str)?;
    let rate_str = spec_parts
        .next()
        .ok_or_else(|| SdpSapSpecError::InvalidFieldFormat {
            field: "rtpmap",
            value: value.to_string(),
        })?;
    let sample_rate_hz =
        rate_str
            .parse::<u32>()
            .map_err(|_| SdpSapSpecError::InvalidFieldFormat {
                field: "rtpmap",
                value: value.to_string(),
            })?;
    let channels = match spec_parts.next() {
        Some(ch_str) => ch_str
            .parse::<u16>()
            .map_err(|_| SdpSapSpecError::InvalidFieldFormat {
                field: "rtpmap",
                value: value.to_string(),
            })?,
        None => 1,
    };
    if spec_parts.next().is_some() {
        return Err(SdpSapSpecError::InvalidFieldFormat {
            field: "rtpmap",
            value: value.to_string(),
        });
    }
    Ok((payload_type, encoding, sample_rate_hz, channels))
}

pub fn parse_sdp(
    text: &str,
    require_multicast: bool,
    strict_aes67_sample_rate: bool,
    strict_aes67_ptime: bool,
) -> Result<SdpSessionDescription, SdpSapSpecError> {
    if text.trim().is_empty() {
        return Err(SdpSapSpecError::EmptyInput);
    }

    let mut version: Option<u8> = None;
    let mut origin: Option<SdpOrigin> = None;
    let mut session_name: Option<String> = None;
    let mut session_info: Option<String> = None;
    let mut connection: Option<SdpConnection> = None;
    let mut timing_start: u64 = 0;
    let mut timing_stop: u64 = 0;
    let mut timing_seen = false;
    let mut media_port: Option<u16> = None;
    let mut media_proto: Option<String> = None;
    let mut media_pt: Option<u8> = None;
    let mut rtpmap: Option<(u8, AudioEncoding, u32, u16)> = None;
    let mut ptime_us: Option<u32> = None;
    let mut max_ptime_us: Option<u32> = None;
    let mut framecount: Option<u32> = None;
    let mut recvonly = false;
    let mut sendonly = false;
    let mut sendrecv = false;
    let mut ts_refclk: Option<PtpDomainRef> = None;
    let mut mediaclk: Option<MediaClkMode> = None;
    let mut channel_order: Option<String> = None;
    let mut fmtp: Option<String> = None;
    let mut keywords: Vec<String> = Vec::new();
    let mut attributes: BTreeMap<String, Vec<String>> = BTreeMap::new();

    for raw_line in text.lines() {
        let line = raw_line.trim_end_matches('\r').trim();
        if line.is_empty() {
            continue;
        }
        let (key, val) =
            line.split_once('=')
                .ok_or_else(|| SdpSapSpecError::InvalidFieldFormat {
                    field: "SDP 行",
                    value: line.to_string(),
                })?;
        match key {
            "v" => {
                let v =
                    val.trim()
                        .parse::<u8>()
                        .map_err(|_| SdpSapSpecError::InvalidFieldFormat {
                            field: "v",
                            value: val.to_string(),
                        })?;
                if v != 0 {
                    return Err(SdpSapSpecError::InvalidFieldFormat {
                        field: "v",
                        value: val.to_string(),
                    });
                }
                version = Some(v);
            }
            "o" => {
                origin = Some(parse_origin_line(val)?);
            }
            "s" => {
                session_name = Some(val.trim().to_string());
            }
            "i" => {
                session_info = Some(val.trim().to_string());
            }
            "c" => {
                connection = Some(parse_connection_line(val, require_multicast)?);
            }
            "t" => {
                let mut t_parts = val.split_whitespace();
                let start_str =
                    t_parts
                        .next()
                        .ok_or_else(|| SdpSapSpecError::InvalidFieldFormat {
                            field: "t",
                            value: val.to_string(),
                        })?;
                let stop_str =
                    t_parts
                        .next()
                        .ok_or_else(|| SdpSapSpecError::InvalidFieldFormat {
                            field: "t",
                            value: val.to_string(),
                        })?;
                timing_start =
                    start_str
                        .parse::<u64>()
                        .map_err(|_| SdpSapSpecError::InvalidFieldFormat {
                            field: "t",
                            value: val.to_string(),
                        })?;
                timing_stop =
                    stop_str
                        .parse::<u64>()
                        .map_err(|_| SdpSapSpecError::InvalidFieldFormat {
                            field: "t",
                            value: val.to_string(),
                        })?;
                timing_seen = true;
            }
            "m" => {
                let tokens: Vec<&str> = val.split_whitespace().collect();
                if tokens.len() < 4 || tokens[0] != "audio" {
                    return Err(SdpSapSpecError::InvalidMediaFormat {
                        value: val.to_string(),
                    });
                }
                let port = tokens[1]
                    .parse::<u16>()
                    .map_err(|_| SdpSapSpecError::InvalidPort {
                        value: tokens[1].to_string(),
                    })?;
                if port == 0 {
                    return Err(SdpSapSpecError::InvalidPort {
                        value: tokens[1].to_string(),
                    });
                }
                let pt =
                    tokens[3]
                        .parse::<u8>()
                        .map_err(|_| SdpSapSpecError::InvalidMediaFormat {
                            value: val.to_string(),
                        })?;
                media_port = Some(port);
                media_proto = Some(tokens[2].to_string());
                media_pt = Some(pt);
            }
            "a" => {
                if let Some((attr_key, attr_val)) = val.split_once(':') {
                    let k = attr_key.trim();
                    let v = attr_val.trim();
                    attributes
                        .entry(k.to_string())
                        .or_default()
                        .push(v.to_string());
                    match k {
                        "rtpmap" => {
                            rtpmap = Some(parse_rtpmap_payload(v)?);
                        }
                        "ptime" => {
                            ptime_us = Some(parse_ptime_to_us(v)?);
                        }
                        "maxptime" => {
                            max_ptime_us = Some(parse_ptime_to_us(v)?);
                        }
                        "framecount" => {
                            framecount = Some(v.parse::<u32>().map_err(|_| {
                                SdpSapSpecError::InvalidFieldFormat {
                                    field: "framecount",
                                    value: v.to_string(),
                                }
                            })?);
                        }
                        "ts-refclk" => {
                            ts_refclk = Some(parse_ts_refclk(v)?);
                        }
                        "mediaclk" => {
                            mediaclk = Some(parse_mediaclk(v));
                        }
                        "fmtp" => {
                            fmtp = Some(v.to_string());
                            if let Some(pos) = v.find("channel-order=") {
                                let after = &v[pos + "channel-order=".len()..];
                                let order = match after
                                    .split(|c: char| c == ';' || c.is_whitespace())
                                    .next()
                                {
                                    Some(part) => part,
                                    None => after,
                                };
                                if !order.is_empty() {
                                    channel_order = Some(order.to_string());
                                }
                            }
                        }
                        "keywds" => {
                            for kw in v.split(',') {
                                let item = kw.trim();
                                if !item.is_empty() {
                                    keywords.push(item.to_string());
                                }
                            }
                        }
                        _ => {}
                    }
                } else {
                    let flag = val.trim();
                    attributes.entry(flag.to_string()).or_default();
                    match flag {
                        "recvonly" => recvonly = true,
                        "sendonly" => sendonly = true,
                        "sendrecv" => sendrecv = true,
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }

    let version = version.ok_or(SdpSapSpecError::MissingRequiredField { field: "v=" })?;
    let origin = origin.ok_or(SdpSapSpecError::MissingRequiredField { field: "o=" })?;
    let session_name = session_name.ok_or(SdpSapSpecError::MissingRequiredField { field: "s=" })?;
    let connection = connection.ok_or(SdpSapSpecError::MissingRequiredField { field: "c=" })?;
    if !timing_seen {
        return Err(SdpSapSpecError::MissingRequiredField { field: "t=" });
    }
    let port = media_port.ok_or(SdpSapSpecError::MissingRequiredField { field: "m=" })?;
    let protocol = media_proto.ok_or(SdpSapSpecError::MissingRequiredField { field: "m=" })?;
    let expected_pt = media_pt.ok_or(SdpSapSpecError::MissingRequiredField { field: "m=" })?;
    let (rtpmap_pt, encoding, sample_rate_hz, channels) =
        rtpmap.ok_or(SdpSapSpecError::MissingRequiredField { field: "a=rtpmap" })?;

    if rtpmap_pt != expected_pt {
        return Err(SdpSapSpecError::InvalidMediaFormat {
            value: format!("m= 负载类型 {expected_pt} 与 rtpmap 负载类型 {rtpmap_pt} 不一致"),
        });
    }
    if !(AES67_MIN_CHANNELS..=AES67_MAX_CHANNELS).contains(&channels) {
        return Err(SdpSapSpecError::UnsupportedChannelCount { channels });
    }
    if strict_aes67_sample_rate && !AES67_SUPPORTED_SAMPLE_RATES.contains(&sample_rate_hz) {
        return Err(SdpSapSpecError::UnsupportedSampleRate {
            rate_hz: sample_rate_hz,
        });
    }
    if strict_aes67_ptime
        && let Some(us) = ptime_us
        && us != AES67_DEFAULT_PTIME_US
        && us != 250
        && us != 125
        && us != 4000
    {
        return Err(SdpSapSpecError::InvalidPacketTime { ptime_us: us });
    }

    Ok(SdpSessionDescription {
        version,
        origin,
        session_name,
        session_info,
        connection,
        timing_start,
        timing_stop,
        audio_media: SdpAudioMedia {
            port,
            protocol,
            payload_type: expected_pt,
            encoding,
            sample_rate_hz,
            channels,
            ptime_us,
            max_ptime_us,
            framecount,
            recvonly,
            sendonly,
            sendrecv,
            ts_refclk,
            mediaclk,
            channel_order,
            fmtp,
            keywords,
        },
        attributes,
    })
}

pub fn format_sdp(session: &SdpSessionDescription) -> String {
    let mut lines = Vec::new();
    lines.push(format!("v={}", session.version));
    lines.push(format!(
        "o={} {} {} {} {} {}",
        session.origin.username,
        session.origin.session_id,
        session.origin.session_version,
        session.origin.net_type,
        session.origin.addr_type,
        session.origin.unicast_address
    ));
    lines.push(format!("s={}", session.session_name));
    if let Some(info) = &session.session_info {
        lines.push(format!("i={info}"));
    }
    lines.push(format!(
        "c={} {} {}/{}",
        session.connection.net_type,
        session.connection.addr_type,
        session.connection.multicast_address,
        session.connection.ttl
    ));
    lines.push(format!(
        "t={} {}",
        session.timing_start, session.timing_stop
    ));
    if !session.audio_media.keywords.is_empty() {
        lines.push(format!(
            "a=keywds:{}",
            session.audio_media.keywords.join(",")
        ));
    }
    lines.push(format!(
        "m=audio {} {} {}",
        session.audio_media.port, session.audio_media.protocol, session.audio_media.payload_type
    ));
    lines.push(format!(
        "a=rtpmap:{} {}/{}/{}",
        session.audio_media.payload_type,
        session.audio_media.encoding.as_sdp_name(),
        session.audio_media.sample_rate_hz,
        session.audio_media.channels
    ));
    if let Some(ptime_us) = session.audio_media.ptime_us {
        let ptime_ms = f64::from(ptime_us) / 1000.0;
        if ptime_us % 1000 == 0 {
            lines.push(format!("a=ptime:{}", ptime_us / 1000));
        } else {
            lines.push(format!("a=ptime:{ptime_ms}"));
        }
    }
    if let Some(max_ptime_us) = session.audio_media.max_ptime_us {
        let max_ms = f64::from(max_ptime_us) / 1000.0;
        if max_ptime_us % 1000 == 0 {
            lines.push(format!("a=maxptime:{}", max_ptime_us / 1000));
        } else {
            lines.push(format!("a=maxptime:{max_ms}"));
        }
    }
    if let Some(fc) = session.audio_media.framecount {
        lines.push(format!("a=framecount:{fc}"));
    }
    if let Some(fmtp) = &session.audio_media.fmtp {
        lines.push(format!("a=fmtp:{fmtp}"));
    }
    if session.audio_media.recvonly {
        lines.push("a=recvonly".to_string());
    } else if session.audio_media.sendonly {
        lines.push("a=sendonly".to_string());
    } else if session.audio_media.sendrecv {
        lines.push("a=sendrecv".to_string());
    }
    if let Some(refclk) = &session.audio_media.ts_refclk {
        if let Some(domain) = refclk.domain_number {
            lines.push(format!(
                "a=ts-refclk:ptp={}:{}:{}",
                refclk.version, refclk.grandmaster_id, domain
            ));
        } else {
            lines.push(format!(
                "a=ts-refclk:ptp={}:{}",
                refclk.version, refclk.grandmaster_id
            ));
        }
    }
    if let Some(mediaclk) = &session.audio_media.mediaclk {
        match mediaclk {
            MediaClkMode::Direct { offset } => {
                lines.push(format!("a=mediaclk:direct={offset}"));
            }
            MediaClkMode::Other { raw } => {
                lines.push(format!("a=mediaclk:{raw}"));
            }
        }
    }
    let mut joined = lines.join("\r\n");
    joined.push_str("\r\n");
    joined
}

pub fn classify_stream_origin(session: &SdpSessionDescription) -> StreamOriginKind {
    let has_dante_kw = session
        .audio_media
        .keywords
        .iter()
        .any(|k| k.eq_ignore_ascii_case("Dante"));
    let has_dante_name = session
        .session_info
        .as_deref()
        .is_some_and(|s| s.to_ascii_lowercase().contains("dante"))
        || session.session_name.to_ascii_lowercase().contains("dante")
        || session
            .origin
            .username
            .to_ascii_lowercase()
            .contains("dante");
    if has_dante_kw || has_dante_name {
        return StreamOriginKind::DanteAes67;
    }
    let is_aes67_media = session.audio_media.ts_refclk.is_some()
        && session.audio_media.mediaclk.is_some()
        && AES67_SUPPORTED_SAMPLE_RATES.contains(&session.audio_media.sample_rate_hz)
        && matches!(
            session.audio_media.encoding,
            AudioEncoding::L16 | AudioEncoding::L24
        );
    if is_aes67_media {
        StreamOriginKind::Aes67Standard
    } else {
        StreamOriginKind::GenericRtp
    }
}

pub fn compute_sap_msg_id_hash(
    origin_ip: Ipv4AddrSpec,
    session_id: &str,
    session_version: &str,
) -> u16 {
    let mut hash: u32 = 0x811c_9dc5;
    for byte in origin_ip.octets {
        hash ^= u32::from(byte);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    for byte in session_id.bytes() {
        hash ^= u32::from(byte);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    for byte in session_version.bytes() {
        hash ^= u32::from(byte);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    ((hash >> 16) as u16) ^ (hash as u16)
}

pub fn build_sap_announcement(
    session: &SdpSessionDescription,
    origin_ip: Ipv4AddrSpec,
    msg_id_hash: u16,
) -> Result<SapPacket, SdpSapSpecError> {
    let payload = format_sdp(session);
    Ok(SapPacket {
        header: SapHeader {
            version: SAP_HEADER_VERSION,
            address_type_ipv6: false,
            kind: SapMessageKind::Announcement,
            encrypted: false,
            compressed: false,
            auth_len_words: 0,
            msg_id_hash,
            originating_source: origin_ip,
            payload_type: SAP_MIME_SDP.to_string(),
        },
        payload,
    })
}

pub fn build_sap_deletion(
    session: &SdpSessionDescription,
    origin_ip: Ipv4AddrSpec,
    msg_id_hash: u16,
) -> Result<SapPacket, SdpSapSpecError> {
    let payload = format_sdp(session);
    Ok(SapPacket {
        header: SapHeader {
            version: SAP_HEADER_VERSION,
            address_type_ipv6: false,
            kind: SapMessageKind::Deletion,
            encrypted: false,
            compressed: false,
            auth_len_words: 0,
            msg_id_hash,
            originating_source: origin_ip,
            payload_type: SAP_MIME_SDP.to_string(),
        },
        payload,
    })
}

pub fn validate_aes67_compliance(session: &SdpSessionDescription) -> Vec<String> {
    let mut issues = Vec::new();
    if !session.connection.multicast_address.is_multicast() {
        issues.push("连接地址不是合法组播地址".to_string());
    }
    if !session
        .connection
        .multicast_address
        .is_aes67_recommended_range()
    {
        issues.push("组播地址不在 AES67 推荐网段 239.69.0.0/16 内".to_string());
    }
    if !AES67_SUPPORTED_SAMPLE_RATES.contains(&session.audio_media.sample_rate_hz) {
        issues.push(format!(
            "采样率 {} Hz 不在 AES67 标准集合内",
            session.audio_media.sample_rate_hz
        ));
    }
    if !matches!(
        session.audio_media.encoding,
        AudioEncoding::L16 | AudioEncoding::L24
    ) {
        issues.push("编码格式不符合 AES67 必选 L16/L24 规范".to_string());
    }
    if session.audio_media.ts_refclk.is_none() {
        issues.push("缺少 a=ts-refclk PTP 时钟引用属性".to_string());
    }
    if session.audio_media.mediaclk.is_none() {
        issues.push("缺少 a=mediaclk 媒体时钟偏移属性".to_string());
    }
    if session.audio_media.ptime_us != Some(AES67_DEFAULT_PTIME_US) {
        issues.push("打包时长 ptime 不是 AES67 默认 1 ms（1000 微秒）".to_string());
    }
    issues
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct DiscoveredStreamKey {
    pub origin_ip: Ipv4AddrSpec,
    pub msg_id_hash: u16,
    pub session_id: String,
}

impl fmt::Display for DiscoveredStreamKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}:{:04x}:{}",
            self.origin_ip, self.msg_id_hash, self.session_id
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveredStreamRecord {
    pub key: DiscoveredStreamKey,
    pub session: SdpSessionDescription,
    pub origin_kind: StreamOriginKind,
    pub multicast_endpoint: String,
    pub first_seen_ms: u64,
    pub last_seen_ms: u64,
    pub expires_at_ms: u64,
    pub revision_count: u64,
    pub active: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiscoveryAction {
    Added,
    Updated,
    Refreshed,
    Deleted,
    IgnoredMissing,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveryRegistryConfig {
    pub lease_ttl_ms: u64,
    pub require_multicast: bool,
    pub strict_aes67_sample_rate: bool,
    pub strict_aes67_ptime: bool,
    pub default_ttl: u8,
    pub sap_multicast_addr: Ipv4AddrSpec,
    pub sap_port: u16,
}

pub fn default_registry_config() -> DiscoveryRegistryConfig {
    DiscoveryRegistryConfig {
        lease_ttl_ms: DEFAULT_LEASE_TTL_MS,
        require_multicast: true,
        strict_aes67_sample_rate: true,
        strict_aes67_ptime: false,
        default_ttl: DEFAULT_MULTICAST_TTL,
        sap_multicast_addr: sap_multicast_ipv4(),
        sap_port: sap_multicast_port(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiscoveryMetrics {
    pub total_packets: u64,
    pub announcements: u64,
    pub deletions: u64,
    pub expired_evictions: u64,
    pub parse_errors: u64,
    pub active_streams: usize,
}

#[derive(Debug, Clone)]
pub struct SapStreamRegistry {
    config: DiscoveryRegistryConfig,
    streams: BTreeMap<DiscoveredStreamKey, DiscoveredStreamRecord>,
    seen_endpoints: BTreeSet<String>,
    total_packets: u64,
    announcements: u64,
    deletions: u64,
    expired_evictions: u64,
    parse_errors: u64,
}

impl SapStreamRegistry {
    pub fn new(config: DiscoveryRegistryConfig) -> Self {
        Self {
            config,
            streams: BTreeMap::new(),
            seen_endpoints: BTreeSet::new(),
            total_packets: 0,
            announcements: 0,
            deletions: 0,
            expired_evictions: 0,
            parse_errors: 0,
        }
    }

    pub fn config(&self) -> &DiscoveryRegistryConfig {
        &self.config
    }

    pub fn ingest_packet(
        &mut self,
        bytes: &[u8],
        now_ms: u64,
    ) -> Result<(DiscoveredStreamKey, DiscoveryAction), SdpSapSpecError> {
        self.total_packets = self.total_packets.saturating_add(1);
        let packet = match parse_sap_packet(bytes) {
            Ok(p) => p,
            Err(err) => {
                self.parse_errors = self.parse_errors.saturating_add(1);
                return Err(err);
            }
        };
        let session = match parse_sdp(
            &packet.payload,
            self.config.require_multicast,
            self.config.strict_aes67_sample_rate,
            self.config.strict_aes67_ptime,
        ) {
            Ok(s) => s,
            Err(err) => {
                self.parse_errors = self.parse_errors.saturating_add(1);
                return Err(err);
            }
        };

        let key = DiscoveredStreamKey {
            origin_ip: packet.header.originating_source,
            msg_id_hash: packet.header.msg_id_hash,
            session_id: session.origin.session_id.clone(),
        };

        match packet.header.kind {
            SapMessageKind::Deletion => {
                self.deletions = self.deletions.saturating_add(1);
                if let Some(record) = self.streams.get_mut(&key) {
                    if now_ms < record.last_seen_ms {
                        return Err(SdpSapSpecError::InvalidTimeStamp {
                            now_ms,
                            last_ms: record.last_seen_ms,
                        });
                    }
                    record.active = false;
                    record.last_seen_ms = now_ms;
                    record.expires_at_ms = now_ms;
                    self.streams.remove(&key);
                    self.rebuild_endpoint_index();
                    Ok((key, DiscoveryAction::Deleted))
                } else {
                    Ok((key, DiscoveryAction::IgnoredMissing))
                }
            }
            SapMessageKind::Announcement => {
                self.announcements = self.announcements.saturating_add(1);
                let origin_kind = classify_stream_origin(&session);
                let multicast_endpoint = format!(
                    "{}:{}",
                    session.connection.multicast_address, session.audio_media.port
                );
                let expires_at_ms = now_ms.saturating_add(self.config.lease_ttl_ms);

                if let Some(existing) = self.streams.get_mut(&key) {
                    if now_ms < existing.last_seen_ms {
                        return Err(SdpSapSpecError::InvalidTimeStamp {
                            now_ms,
                            last_ms: existing.last_seen_ms,
                        });
                    }
                    let version_changed = existing.session.origin.session_version
                        != session.origin.session_version
                        || existing.multicast_endpoint != multicast_endpoint;
                    existing.last_seen_ms = now_ms;
                    existing.expires_at_ms = expires_at_ms;
                    existing.origin_kind = origin_kind;
                    existing.multicast_endpoint = multicast_endpoint;
                    existing.session = session;
                    existing.active = true;
                    if version_changed {
                        existing.revision_count = existing.revision_count.saturating_add(1);
                        self.rebuild_endpoint_index();
                        Ok((key, DiscoveryAction::Updated))
                    } else {
                        Ok((key, DiscoveryAction::Refreshed))
                    }
                } else {
                    self.seen_endpoints.insert(multicast_endpoint.clone());
                    let record = DiscoveredStreamRecord {
                        key: key.clone(),
                        session,
                        origin_kind,
                        multicast_endpoint,
                        first_seen_ms: now_ms,
                        last_seen_ms: now_ms,
                        expires_at_ms,
                        revision_count: 1,
                        active: true,
                    };
                    self.streams.insert(key.clone(), record);
                    Ok((key, DiscoveryAction::Added))
                }
            }
        }
    }

    pub fn evict_expired(&mut self, now_ms: u64) -> Vec<DiscoveredStreamKey> {
        let expired: Vec<DiscoveredStreamKey> = self
            .streams
            .iter()
            .filter(|(_, record)| record.expires_at_ms <= now_ms)
            .map(|(key, _)| key.clone())
            .collect();
        for key in &expired {
            self.streams.remove(key);
            self.expired_evictions = self.expired_evictions.saturating_add(1);
        }
        if !expired.is_empty() {
            self.rebuild_endpoint_index();
        }
        expired
    }

    pub fn remove_stream(
        &mut self,
        key: &DiscoveredStreamKey,
    ) -> Result<DiscoveredStreamRecord, SdpSapSpecError> {
        let removed = self
            .streams
            .remove(key)
            .ok_or_else(|| SdpSapSpecError::StreamNotFound {
                key: key.to_string(),
            })?;
        self.rebuild_endpoint_index();
        Ok(removed)
    }

    pub fn active_streams(&self) -> Vec<&DiscoveredStreamRecord> {
        self.streams.values().filter(|r| r.active).collect()
    }

    pub fn streams_by_origin(&self, kind: StreamOriginKind) -> Vec<&DiscoveredStreamRecord> {
        self.streams
            .values()
            .filter(|r| r.active && r.origin_kind == kind)
            .collect()
    }

    pub fn find_by_multicast(&self, addr: Ipv4AddrSpec, port: u16) -> Vec<&DiscoveredStreamRecord> {
        let target = format!("{addr}:{port}");
        self.streams
            .values()
            .filter(|r| r.active && r.multicast_endpoint == target)
            .collect()
    }

    pub fn tracked_endpoints(&self) -> &BTreeSet<String> {
        &self.seen_endpoints
    }

    pub fn get_stream(&self, key: &DiscoveredStreamKey) -> Option<&DiscoveredStreamRecord> {
        self.streams.get(key)
    }

    pub fn metrics(&self) -> DiscoveryMetrics {
        DiscoveryMetrics {
            total_packets: self.total_packets,
            announcements: self.announcements,
            deletions: self.deletions,
            expired_evictions: self.expired_evictions,
            parse_errors: self.parse_errors,
            active_streams: self.streams.values().filter(|r| r.active).count(),
        }
    }

    fn rebuild_endpoint_index(&mut self) {
        self.seen_endpoints.clear();
        for record in self.streams.values() {
            if record.active {
                self.seen_endpoints
                    .insert(record.multicast_endpoint.clone());
            }
        }
    }
}

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SdpParseError {
    EmptyPayload,
    InvalidLine { line_no: usize, content: String },
    MissingRequiredField { field: &'static str },
    UnsupportedProtocolVersion(u32),
    InvalidMulticastAddress(String),
    InvalidPort(String),
    InvalidOrigin(String),
    InvalidTiming(String),
    InvalidRtpMap(String),
    UnsupportedEncoding(String),
    InvalidSampleRate(u32),
    InvalidChannelCount(u16),
    InvalidPacketTime(String),
    InvalidMediaClock(String),
    InvalidClockDomain(String),
    InvalidSapHeader(String),
    DuplicateMediaSection,
    ChannelMappingMismatch { declared: u16, mapped: usize },
    InvalidChannelOrder(String),
    InvalidPayloadType(u8),
}

impl fmt::Display for SdpParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyPayload => write!(f, "会话描述负载为空"),
            Self::InvalidLine { line_no, content } => {
                write!(f, "第 {line_no} 行格式无效：{content}")
            }
            Self::MissingRequiredField { field } => {
                write!(f, "缺少必填字段：{field}")
            }
            Self::UnsupportedProtocolVersion(v) => {
                write!(f, "不支持的会话描述协议版本：{v}")
            }
            Self::InvalidMulticastAddress(addr) => {
                write!(f, "无效的组播地址：{addr}")
            }
            Self::InvalidPort(port) => {
                write!(f, "无效的媒体端口：{port}")
            }
            Self::InvalidOrigin(value) => {
                write!(f, "无效的会话源字段：{value}")
            }
            Self::InvalidTiming(value) => {
                write!(f, "无效的会话时间字段：{value}")
            }
            Self::InvalidRtpMap(value) => {
                write!(f, "无效的实时传输映射字段：{value}")
            }
            Self::UnsupportedEncoding(enc) => {
                write!(f, "不支持的音频编码格式：{enc}")
            }
            Self::InvalidSampleRate(sr) => {
                write!(f, "不支持的采样率：{sr} 赫兹")
            }
            Self::InvalidChannelCount(ch) => {
                write!(f, "无效的通道数：{ch}")
            }
            Self::InvalidPacketTime(ptime) => {
                write!(f, "无效的打包时长：{ptime}")
            }
            Self::InvalidMediaClock(value) => {
                write!(f, "无效的媒体时钟参数：{value}")
            }
            Self::InvalidClockDomain(value) => {
                write!(f, "无效的参考时钟域参数：{value}")
            }
            Self::InvalidSapHeader(reason) => {
                write!(f, "无效的会话公告协议头：{reason}")
            }
            Self::DuplicateMediaSection => {
                write!(f, "检测到重复的音频媒体描述段")
            }
            Self::ChannelMappingMismatch { declared, mapped } => {
                write!(
                    f,
                    "通道映射数量不匹配：声明 {declared} 路，实际映射 {mapped} 路"
                )
            }
            Self::InvalidChannelOrder(value) => {
                write!(f, "无效的通道顺序描述：{value}")
            }
            Self::InvalidPayloadType(pt) => {
                write!(f, "负载类型超出动态范围：{pt}")
            }
        }
    }
}

impl std::error::Error for SdpParseError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AudioEncoding {
    L16,
    L24,
    L32,
}

impl AudioEncoding {
    pub fn parse(token: &str) -> Result<Self, SdpParseError> {
        match token.trim() {
            "L16" => Ok(Self::L16),
            "L24" => Ok(Self::L24),
            "L32" => Ok(Self::L32),
            other => Err(SdpParseError::UnsupportedEncoding(other.to_string())),
        }
    }

    pub fn bit_depth(self) -> u16 {
        match self {
            Self::L16 => 16,
            Self::L24 => 24,
            Self::L32 => 32,
        }
    }

    pub fn bytes_per_sample(self) -> u16 {
        match self {
            Self::L16 => 2,
            Self::L24 => 3,
            Self::L32 => 4,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::L16 => "L16",
            Self::L24 => "L24",
            Self::L32 => "L32",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PtpVersion {
    Ieee1588_2002,
    Ieee1588_2008,
    Gptp8021As,
}

impl PtpVersion {
    pub fn parse(token: &str) -> Result<Self, SdpParseError> {
        match token.trim() {
            "IEEE1588-2002" => Ok(Self::Ieee1588_2002),
            "IEEE1588-2008" => Ok(Self::Ieee1588_2008),
            "IEEE802.1AS-2011" | "IEEE802.1AS-2020" => Ok(Self::Gptp8021As),
            other => Err(SdpParseError::InvalidClockDomain(format!(
                "不支持的精确时间协议版本：{other}"
            ))),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RefClkSource {
    Ptp {
        version: PtpVersion,
        grandmaster_id: String,
        domain: Option<u8>,
        traceable: bool,
    },
    Ntp {
        server: String,
    },
    Local {
        mac_or_id: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaClkMode {
    Direct { offset: u64 },
    Sender,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Ipv4MulticastEndpoint {
    pub address: [u8; 4],
    pub ttl: u8,
    pub port: u16,
}

impl Ipv4MulticastEndpoint {
    pub fn format_dotted(&self) -> String {
        format!(
            "{}.{}.{}.{}",
            self.address[0], self.address[1], self.address[2], self.address[3]
        )
    }

    pub fn format_uri(&self) -> String {
        format!("{}:{}", self.format_dotted(), self.port)
    }

    pub fn is_aes67_recommended_range(&self) -> bool {
        self.address[0] == 239
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OriginInfo {
    pub username: String,
    pub session_id: u64,
    pub session_version: u64,
    pub network_type: String,
    pub address_type: String,
    pub unicast_address: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimingInfo {
    pub start_time: u64,
    pub stop_time: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelRole {
    Left,
    Right,
    Center,
    Lfe,
    LeftSurround,
    RightSurround,
    LeftRear,
    RightRear,
    Aux(u16),
}

impl ChannelRole {
    pub fn parse(token: &str) -> Result<Self, SdpParseError> {
        let trimmed = token.trim();
        match trimmed.to_ascii_uppercase().as_str() {
            "L" => Ok(Self::Left),
            "R" => Ok(Self::Right),
            "C" => Ok(Self::Center),
            "LFE" => Ok(Self::Lfe),
            "LS" => Ok(Self::LeftSurround),
            "RS" => Ok(Self::RightSurround),
            "LB" | "LRS" => Ok(Self::LeftRear),
            "RB" | "RRS" => Ok(Self::RightRear),
            other => {
                if let Some(rest) = other.strip_prefix("AUX") {
                    let idx = rest.parse::<u16>().map_err(|_| {
                        SdpParseError::InvalidChannelOrder(format!(
                            "无法解析辅助通道编号：{trimmed}"
                        ))
                    })?;
                    Ok(Self::Aux(idx))
                } else if let Some(rest) = other.strip_prefix('U') {
                    let idx = rest.parse::<u16>().map_err(|_| {
                        SdpParseError::InvalidChannelOrder(format!(
                            "无法解析自定义通道编号：{trimmed}"
                        ))
                    })?;
                    Ok(Self::Aux(idx))
                } else {
                    Err(SdpParseError::InvalidChannelOrder(format!(
                        "未知通道角色标识：{trimmed}"
                    )))
                }
            }
        }
    }

    pub fn label(self) -> String {
        match self {
            Self::Left => "L".to_string(),
            Self::Right => "R".to_string(),
            Self::Center => "C".to_string(),
            Self::Lfe => "LFE".to_string(),
            Self::LeftSurround => "Ls".to_string(),
            Self::RightSurround => "Rs".to_string(),
            Self::LeftRear => "Lb".to_string(),
            Self::RightRear => "Rb".to_string(),
            Self::Aux(n) => format!("Aux{n}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelMapping {
    pub channel_index: u16,
    pub role: ChannelRole,
    pub label: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Aes67StreamSpec {
    pub version: u32,
    pub origin: OriginInfo,
    pub session_name: String,
    pub session_info: Option<String>,
    pub endpoint: Ipv4MulticastEndpoint,
    pub timing: TimingInfo,
    pub payload_type: u8,
    pub encoding: AudioEncoding,
    pub sample_rate_hz: u32,
    pub channel_count: u16,
    pub packet_time_us: f64,
    pub frame_count: Option<u32>,
    pub samples_per_packet: u32,
    pub bandwidth_kbps_estimate: u32,
    pub ref_clk: Option<RefClkSource>,
    pub media_clk: Option<MediaClkMode>,
    pub channel_order: Vec<ChannelMapping>,
    pub source_filter_ip: Option<String>,
    pub extensions: BTreeMap<String, String>,
}

impl Aes67StreamSpec {
    pub fn has_ptp_clock_sync(&self) -> bool {
        matches!(self.ref_clk, Some(RefClkSource::Ptp { .. }))
    }

    pub fn is_aes67_compliant(&self) -> bool {
        let valid_enc = matches!(self.encoding, AudioEncoding::L16 | AudioEncoding::L24);
        let valid_rate = self.sample_rate_hz == 48_000;
        let valid_ch = (1..=8).contains(&self.channel_count);
        let valid_ptime = (self.packet_time_us - 1000.0).abs() <= 1.0
            || (self.packet_time_us - 250.0).abs() <= 1.0
            || (self.packet_time_us - 125.0).abs() <= 1.0;
        valid_enc
            && valid_rate
            && valid_ch
            && valid_ptime
            && self.has_ptp_clock_sync()
            && self.media_clk.is_some()
            && self.endpoint.is_aes67_recommended_range()
    }

    pub fn channel_roles_set(&self) -> BTreeSet<String> {
        let mut roles = BTreeSet::new();
        for mapping in &self.channel_order {
            roles.insert(mapping.role.label());
        }
        roles
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SapPacketHeader {
    pub version: u8,
    pub is_ipv6: bool,
    pub is_deletion: bool,
    pub is_encrypted: bool,
    pub is_compressed: bool,
    pub auth_length_words: u8,
    pub msg_id_hash: u16,
    pub origin_ip: [u8; 4],
    pub payload_type: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SapAnnounceMessage {
    pub header: SapPacketHeader,
    pub stream: Aes67StreamSpec,
}

pub fn validate_aes67_multicast_ip(ip_str: &str) -> Result<[u8; 4], SdpParseError> {
    let trimmed = ip_str.trim();
    let parts: Vec<&str> = trimmed.split('.').collect();
    if parts.len() != 4 {
        return Err(SdpParseError::InvalidMulticastAddress(trimmed.to_string()));
    }
    let mut octets = [0u8; 4];
    for (idx, part) in parts.iter().enumerate() {
        let val = part
            .parse::<u8>()
            .map_err(|_| SdpParseError::InvalidMulticastAddress(trimmed.to_string()))?;
        octets[idx] = val;
    }
    if !(224..=239).contains(&octets[0]) {
        return Err(SdpParseError::InvalidMulticastAddress(trimmed.to_string()));
    }
    Ok(octets)
}

fn parse_connection_field(value: &str) -> Result<([u8; 4], u8), SdpParseError> {
    let tokens: Vec<&str> = value.split_whitespace().collect();
    if tokens.len() != 3 || tokens[0] != "IN" || tokens[1] != "IP4" {
        return Err(SdpParseError::InvalidMulticastAddress(value.to_string()));
    }
    let mut slash_parts = tokens[2].split('/');
    let ip_part = slash_parts
        .next()
        .ok_or_else(|| SdpParseError::InvalidMulticastAddress(value.to_string()))?;
    let octets = validate_aes67_multicast_ip(ip_part)?;
    let ttl = match slash_parts.next() {
        Some(ttl_str) => ttl_str
            .parse::<u8>()
            .map_err(|_| SdpParseError::InvalidMulticastAddress(value.to_string()))?,
        None => 32,
    };
    if slash_parts.next().is_some() {
        return Err(SdpParseError::InvalidMulticastAddress(value.to_string()));
    }
    Ok((octets, ttl))
}

fn parse_origin_field(value: &str) -> Result<OriginInfo, SdpParseError> {
    let tokens: Vec<&str> = value.split_whitespace().collect();
    if tokens.len() != 6 {
        return Err(SdpParseError::InvalidOrigin(value.to_string()));
    }
    let session_id = tokens[1]
        .parse::<u64>()
        .map_err(|_| SdpParseError::InvalidOrigin(value.to_string()))?;
    let session_version = tokens[2]
        .parse::<u64>()
        .map_err(|_| SdpParseError::InvalidOrigin(value.to_string()))?;
    Ok(OriginInfo {
        username: tokens[0].to_string(),
        session_id,
        session_version,
        network_type: tokens[3].to_string(),
        address_type: tokens[4].to_string(),
        unicast_address: tokens[5].to_string(),
    })
}

fn parse_timing_field(value: &str) -> Result<TimingInfo, SdpParseError> {
    let tokens: Vec<&str> = value.split_whitespace().collect();
    if tokens.len() != 2 {
        return Err(SdpParseError::InvalidTiming(value.to_string()));
    }
    let start_time = tokens[0]
        .parse::<u64>()
        .map_err(|_| SdpParseError::InvalidTiming(value.to_string()))?;
    let stop_time = tokens[1]
        .parse::<u64>()
        .map_err(|_| SdpParseError::InvalidTiming(value.to_string()))?;
    Ok(TimingInfo {
        start_time,
        stop_time,
    })
}

fn parse_media_field(value: &str) -> Result<(u16, u8), SdpParseError> {
    let tokens: Vec<&str> = value.split_whitespace().collect();
    if tokens.len() < 4 || tokens[0] != "audio" || tokens[2] != "RTP/AVP" {
        return Err(SdpParseError::InvalidPort(value.to_string()));
    }
    let port = tokens[1]
        .parse::<u16>()
        .map_err(|_| SdpParseError::InvalidPort(value.to_string()))?;
    if port == 0 || port % 2 != 0 {
        return Err(SdpParseError::InvalidPort(value.to_string()));
    }
    let pt = tokens[3]
        .parse::<u8>()
        .map_err(|_| SdpParseError::InvalidRtpMap(value.to_string()))?;
    if !(96..=127).contains(&pt) {
        return Err(SdpParseError::InvalidPayloadType(pt));
    }
    Ok((port, pt))
}

fn parse_rtpmap_field(value: &str) -> Result<(u8, AudioEncoding, u32, u16), SdpParseError> {
    let mut parts = value.splitn(2, char::is_whitespace);
    let pt_str = parts
        .next()
        .ok_or_else(|| SdpParseError::InvalidRtpMap(value.to_string()))?;
    let rest = parts
        .next()
        .ok_or_else(|| SdpParseError::InvalidRtpMap(value.to_string()))?
        .trim();
    let pt = pt_str
        .parse::<u8>()
        .map_err(|_| SdpParseError::InvalidRtpMap(value.to_string()))?;
    if !(96..=127).contains(&pt) {
        return Err(SdpParseError::InvalidPayloadType(pt));
    }
    let fields: Vec<&str> = rest.split('/').collect();
    if fields.len() < 2 || fields.len() > 3 {
        return Err(SdpParseError::InvalidRtpMap(value.to_string()));
    }
    let encoding = AudioEncoding::parse(fields[0])?;
    let sample_rate = fields[1]
        .parse::<u32>()
        .map_err(|_| SdpParseError::InvalidRtpMap(value.to_string()))?;
    if !matches!(sample_rate, 44_100 | 48_000 | 88_200 | 96_000 | 192_000) {
        return Err(SdpParseError::InvalidSampleRate(sample_rate));
    }
    let channels = match fields.get(2) {
        Some(ch_str) => ch_str
            .parse::<u16>()
            .map_err(|_| SdpParseError::InvalidRtpMap(value.to_string()))?,
        None => 1,
    };
    if channels == 0 || channels > 64 {
        return Err(SdpParseError::InvalidChannelCount(channels));
    }
    Ok((pt, encoding, sample_rate, channels))
}

fn parse_ts_refclk(value: &str) -> Result<RefClkSource, SdpParseError> {
    let trimmed = value.trim();
    if let Some(rest) = trimmed.strip_prefix("ptp=") {
        let parts: Vec<&str> = rest.split(':').collect();
        if parts.is_empty() {
            return Err(SdpParseError::InvalidClockDomain(trimmed.to_string()));
        }
        let version = PtpVersion::parse(parts[0])?;
        if parts.len() >= 2 && parts[1].eq_ignore_ascii_case("traceable") {
            return Ok(RefClkSource::Ptp {
                version,
                grandmaster_id: "traceable".to_string(),
                domain: None,
                traceable: true,
            });
        }
        if parts.len() < 2 {
            return Err(SdpParseError::InvalidClockDomain(trimmed.to_string()));
        }
        let grandmaster_id = parts[1].to_string();
        if grandmaster_id.is_empty() {
            return Err(SdpParseError::InvalidClockDomain(trimmed.to_string()));
        }
        let domain = if parts.len() >= 3 && !parts[2].is_empty() {
            Some(
                parts[2]
                    .parse::<u8>()
                    .map_err(|_| SdpParseError::InvalidClockDomain(trimmed.to_string()))?,
            )
        } else {
            None
        };
        Ok(RefClkSource::Ptp {
            version,
            grandmaster_id,
            domain,
            traceable: false,
        })
    } else if let Some(rest) = trimmed.strip_prefix("ntp=") {
        if rest.trim().is_empty() {
            return Err(SdpParseError::InvalidClockDomain(trimmed.to_string()));
        }
        Ok(RefClkSource::Ntp {
            server: rest.trim().to_string(),
        })
    } else if let Some(rest) = trimmed.strip_prefix("localmac=") {
        if rest.trim().is_empty() {
            return Err(SdpParseError::InvalidClockDomain(trimmed.to_string()));
        }
        Ok(RefClkSource::Local {
            mac_or_id: rest.trim().to_string(),
        })
    } else {
        Err(SdpParseError::InvalidClockDomain(trimmed.to_string()))
    }
}

fn parse_mediaclk(value: &str) -> Result<MediaClkMode, SdpParseError> {
    let trimmed = value.trim();
    if trimmed == "sender" {
        Ok(MediaClkMode::Sender)
    } else if let Some(rest) = trimmed.strip_prefix("direct=") {
        let offset = rest
            .split_whitespace()
            .next()
            .ok_or_else(|| SdpParseError::InvalidMediaClock(trimmed.to_string()))?
            .parse::<u64>()
            .map_err(|_| SdpParseError::InvalidMediaClock(trimmed.to_string()))?;
        Ok(MediaClkMode::Direct { offset })
    } else {
        Err(SdpParseError::InvalidMediaClock(trimmed.to_string()))
    }
}

pub fn validate_channel_mapping(
    channel_count: u16,
    order_spec: &str,
) -> Result<Vec<ChannelMapping>, SdpParseError> {
    let trimmed = order_spec.trim();
    let tokens_str = if let Some(rest) = trimmed.strip_prefix("SMPTE2110.(") {
        rest.strip_suffix(')')
            .ok_or_else(|| SdpParseError::InvalidChannelOrder(trimmed.to_string()))?
    } else if let Some(rest) = trimmed.strip_prefix("AES67.(") {
        rest.strip_suffix(')')
            .ok_or_else(|| SdpParseError::InvalidChannelOrder(trimmed.to_string()))?
    } else {
        trimmed
    };

    let raw_tokens: Vec<&str> = tokens_str
        .split(',')
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect();
    if raw_tokens.len() != usize::from(channel_count) {
        return Err(SdpParseError::ChannelMappingMismatch {
            declared: channel_count,
            mapped: raw_tokens.len(),
        });
    }

    let mut result = Vec::with_capacity(raw_tokens.len());
    for (idx, token) in raw_tokens.iter().enumerate() {
        let role = ChannelRole::parse(token)?;
        let ch_idx =
            u16::try_from(idx).map_err(|_| SdpParseError::InvalidChannelCount(channel_count))?;
        result.push(ChannelMapping {
            channel_index: ch_idx,
            role,
            label: Some(role.label()),
        });
    }
    Ok(result)
}

fn default_channel_mapping(channel_count: u16) -> Vec<ChannelMapping> {
    let mut mappings = Vec::with_capacity(usize::from(channel_count));
    for idx in 0..channel_count {
        let role = match (channel_count, idx) {
            (1, 0) => ChannelRole::Center,
            (2, 0) => ChannelRole::Left,
            (2, 1) => ChannelRole::Right,
            (_, 0) => ChannelRole::Left,
            (_, 1) => ChannelRole::Right,
            (_, 2) => ChannelRole::Center,
            (_, 3) => ChannelRole::Lfe,
            (_, 4) => ChannelRole::LeftSurround,
            (_, 5) => ChannelRole::RightSurround,
            (_, 6) => ChannelRole::LeftRear,
            (_, 7) => ChannelRole::RightRear,
            (_, n) => ChannelRole::Aux(n.saturating_add(1)),
        };
        mappings.push(ChannelMapping {
            channel_index: idx,
            role,
            label: Some(role.label()),
        });
    }
    mappings
}

fn parse_channel_order_from_fmtp(value: &str) -> Option<String> {
    let params = value
        .split_once(char::is_whitespace)
        .map(|(_, rest)| rest)
        .unwrap_or(value);
    for part in params.split(';') {
        let kv = part.trim();
        if let Some(rest) = kv.strip_prefix("channel-order=") {
            return Some(rest.trim().to_string());
        }
    }
    None
}

pub fn parse_aes67_sdp(input: &str) -> Result<Aes67StreamSpec, SdpParseError> {
    if input.trim().is_empty() {
        return Err(SdpParseError::EmptyPayload);
    }

    let mut version: Option<u32> = None;
    let mut origin: Option<OriginInfo> = None;
    let mut session_name: Option<String> = None;
    let mut session_info: Option<String> = None;
    let mut connection: Option<([u8; 4], u8)> = None;
    let mut timing: Option<TimingInfo> = None;
    let mut media: Option<(u16, u8)> = None;
    let mut rtpmap: Option<(u8, AudioEncoding, u32, u16)> = None;
    let mut ptime_ms: Option<f64> = None;
    let mut frame_count: Option<u32> = None;
    let mut ref_clk: Option<RefClkSource> = None;
    let mut media_clk: Option<MediaClkMode> = None;
    let mut channel_order_raw: Option<String> = None;
    let mut source_filter_ip: Option<String> = None;
    let mut extensions = BTreeMap::new();

    for (zero_idx, raw_line) in input.lines().enumerate() {
        let line = raw_line.trim_end_matches('\r').trim();
        if line.is_empty() {
            continue;
        }
        let line_no = zero_idx + 1;
        let bytes = line.as_bytes();
        if bytes.len() < 2 || bytes[1] != b'=' {
            return Err(SdpParseError::InvalidLine {
                line_no,
                content: line.to_string(),
            });
        }
        let key = bytes[0];
        let val = &line[2..];

        match key {
            b'v' => {
                let parsed = val.parse::<u32>().map_err(|_| SdpParseError::InvalidLine {
                    line_no,
                    content: line.to_string(),
                })?;
                if parsed != 0 {
                    return Err(SdpParseError::UnsupportedProtocolVersion(parsed));
                }
                version = Some(parsed);
            }
            b'o' => {
                origin = Some(parse_origin_field(val)?);
            }
            b's' => {
                session_name = Some(val.to_string());
            }
            b'i' => {
                session_info = Some(val.to_string());
            }
            b'c' => {
                connection = Some(parse_connection_field(val)?);
            }
            b't' => {
                timing = Some(parse_timing_field(val)?);
            }
            b'm' => {
                if media.is_some() {
                    return Err(SdpParseError::DuplicateMediaSection);
                }
                media = Some(parse_media_field(val)?);
            }
            b'a' => {
                if let Some(rest) = val.strip_prefix("rtpmap:") {
                    rtpmap = Some(parse_rtpmap_field(rest)?);
                } else if let Some(rest) = val.strip_prefix("ptime:") {
                    let parsed = rest
                        .trim()
                        .parse::<f64>()
                        .map_err(|_| SdpParseError::InvalidPacketTime(rest.to_string()))?;
                    if !parsed.is_finite() || parsed <= 0.0 || parsed > 20.0 {
                        return Err(SdpParseError::InvalidPacketTime(rest.to_string()));
                    }
                    ptime_ms = Some(parsed);
                } else if let Some(rest) = val.strip_prefix("framecount:") {
                    let parsed = rest
                        .trim()
                        .parse::<u32>()
                        .map_err(|_| SdpParseError::InvalidPacketTime(rest.to_string()))?;
                    if parsed == 0 {
                        return Err(SdpParseError::InvalidPacketTime(rest.to_string()));
                    }
                    frame_count = Some(parsed);
                } else if let Some(rest) = val.strip_prefix("ts-refclk:") {
                    ref_clk = Some(parse_ts_refclk(rest)?);
                } else if let Some(rest) = val.strip_prefix("mediaclk:") {
                    media_clk = Some(parse_mediaclk(rest)?);
                } else if let Some(rest) = val.strip_prefix("fmtp:") {
                    if let Some(order) = parse_channel_order_from_fmtp(rest) {
                        channel_order_raw = Some(order);
                    }
                } else if let Some(rest) = val.strip_prefix("source-filter:") {
                    let tokens: Vec<&str> = rest.split_whitespace().collect();
                    if let Some(src_ip) = tokens.last() {
                        source_filter_ip = Some((*src_ip).to_string());
                    }
                } else if let Some((ext_k, ext_v)) = val.split_once(':') {
                    extensions.insert(ext_k.trim().to_string(), ext_v.trim().to_string());
                } else {
                    extensions.insert(val.trim().to_string(), String::new());
                }
            }
            _ => {}
        }
    }

    let version = version.ok_or(SdpParseError::MissingRequiredField { field: "v" })?;
    let origin = origin.ok_or(SdpParseError::MissingRequiredField { field: "o" })?;
    let session_name = session_name.ok_or(SdpParseError::MissingRequiredField { field: "s" })?;
    let (address, ttl) = connection.ok_or(SdpParseError::MissingRequiredField { field: "c" })?;
    let timing = timing.ok_or(SdpParseError::MissingRequiredField { field: "t" })?;
    let (port, media_pt) = media.ok_or(SdpParseError::MissingRequiredField { field: "m" })?;
    let (rtpmap_pt, encoding, sample_rate_hz, channel_count) =
        rtpmap.ok_or(SdpParseError::MissingRequiredField { field: "a=rtpmap" })?;

    if media_pt != rtpmap_pt {
        return Err(SdpParseError::InvalidRtpMap(format!(
            "媒体负载类型 {media_pt} 与映射负载类型 {rtpmap_pt} 不一致"
        )));
    }

    let packet_time_us = match (ptime_ms, frame_count) {
        (Some(ms), _) => ms * 1000.0,
        (None, Some(fc)) => (f64::from(fc) * 1_000_000.0) / f64::from(sample_rate_hz),
        (None, None) => 1000.0,
    };

    let samples_per_packet = match frame_count {
        Some(fc) => fc,
        None => {
            let approx = (f64::from(sample_rate_hz) * packet_time_us / 1_000_000.0).round();
            if approx >= 1.0 && approx <= f64::from(u32::MAX) {
                approx as u32
            } else {
                48
            }
        }
    };

    let payload_bits_per_sec =
        u64::from(sample_rate_hz) * u64::from(channel_count) * u64::from(encoding.bit_depth());
    let bandwidth_kbps_estimate = (payload_bits_per_sec / 1000) as u32;

    let channel_order = match channel_order_raw {
        Some(raw) => validate_channel_mapping(channel_count, &raw)?,
        None => default_channel_mapping(channel_count),
    };

    Ok(Aes67StreamSpec {
        version,
        origin,
        session_name,
        session_info,
        endpoint: Ipv4MulticastEndpoint { address, ttl, port },
        timing,
        payload_type: media_pt,
        encoding,
        sample_rate_hz,
        channel_count,
        packet_time_us,
        frame_count,
        samples_per_packet,
        bandwidth_kbps_estimate,
        ref_clk,
        media_clk,
        channel_order,
        source_filter_ip,
        extensions,
    })
}

pub fn parse_sap_packet(raw: &[u8]) -> Result<SapAnnounceMessage, SdpParseError> {
    if raw.len() < 8 {
        return Err(SdpParseError::InvalidSapHeader(
            "数据包长度不足 8 字节".to_string(),
        ));
    }
    let flags = raw[0];
    let version = (flags >> 5) & 0x07;
    if version != 1 {
        return Err(SdpParseError::InvalidSapHeader(format!(
            "不支持的公告协议版本：{version}"
        )));
    }
    let is_ipv6 = (flags & 0x10) != 0;
    if is_ipv6 {
        return Err(SdpParseError::InvalidSapHeader(
            "当前规范仅支持互联网协议第四版来源地址".to_string(),
        ));
    }
    let is_deletion = (flags & 0x04) != 0;
    let is_encrypted = (flags & 0x02) != 0;
    let is_compressed = (flags & 0x01) != 0;
    if is_encrypted || is_compressed {
        return Err(SdpParseError::InvalidSapHeader(
            "不支持加密或压缩的会话公告负载".to_string(),
        ));
    }
    let auth_length_words = raw[1];
    let msg_id_hash = u16::from_be_bytes([raw[2], raw[3]]);
    let origin_ip = [raw[4], raw[5], raw[6], raw[7]];
    let auth_bytes = usize::from(auth_length_words) * 4;
    let offset = 8usize
        .checked_add(auth_bytes)
        .ok_or_else(|| SdpParseError::InvalidSapHeader("鉴权长度溢出".to_string()))?;
    if offset >= raw.len() {
        return Err(SdpParseError::InvalidSapHeader(
            "缺少负载类型与正文数据".to_string(),
        ));
    }
    let tail = &raw[offset..];
    let (payload_type, sdp_bytes) = if let Some(nul_pos) = tail.iter().position(|&b| b == 0) {
        let mime = std::str::from_utf8(&tail[..nul_pos])
            .map_err(|_| SdpParseError::InvalidSapHeader("负载类型不是有效文本".to_string()))?
            .to_string();
        (mime, &tail[nul_pos + 1..])
    } else {
        ("application/sdp".to_string(), tail)
    };
    if !payload_type.eq_ignore_ascii_case("application/sdp") {
        return Err(SdpParseError::InvalidSapHeader(format!(
            "不支持的负载类型：{payload_type}"
        )));
    }
    let sdp_text = std::str::from_utf8(sdp_bytes)
        .map_err(|_| SdpParseError::InvalidSapHeader("会话描述正文不是有效编码".to_string()))?;
    let stream = parse_aes67_sdp(sdp_text)?;

    Ok(SapAnnounceMessage {
        header: SapPacketHeader {
            version,
            is_ipv6,
            is_deletion,
            is_encrypted,
            is_compressed,
            auth_length_words,
            msg_id_hash,
            origin_ip,
            payload_type,
        },
        stream,
    })
}

pub fn build_sdp_routing_table(streams: &[Aes67StreamSpec]) -> BTreeMap<String, String> {
    let mut table = BTreeMap::new();
    for stream in streams {
        let roles: Vec<String> = stream
            .channel_order
            .iter()
            .map(|c| c.role.label())
            .collect();
        let entry = format!(
            "{} | {} {}Hz {}ch [{}]",
            stream.session_name,
            stream.encoding.as_str(),
            stream.sample_rate_hz,
            stream.channel_count,
            roles.join(",")
        );
        table.insert(stream.endpoint.format_uri(), entry);
    }
    table
}

pub fn detect_multicast_conflicts(streams: &[Aes67StreamSpec]) -> BTreeSet<String> {
    let mut seen = BTreeSet::new();
    let mut conflicts = BTreeSet::new();
    for stream in streams {
        let key = stream.endpoint.format_uri();
        if !seen.insert(key.clone()) {
            conflicts.insert(key);
        }
    }
    conflicts
}

#[cfg(test)]
mod tests;

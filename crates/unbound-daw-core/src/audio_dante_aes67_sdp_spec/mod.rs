use std::fmt;
use std::str::FromStr;

const ETHERNET_HEADER_BYTES: usize = 14;
const IPV4_HEADER_BYTES: usize = 20;
const UDP_HEADER_BYTES: usize = 8;
const RTP_HEADER_BYTES: usize = 12;
const STANDARD_MTU_BYTES: usize = 1500;
const MAX_AES67_CHANNELS: u16 = 64;
const MAX_DANTE_FLOW_CHANNELS: u16 = 8;
const MAX_PTP_DOMAIN: u8 = 127;
const MIN_RTP_PORT: u16 = 1024;
const MIN_DYNAMIC_PT: u8 = 96;
const MAX_DYNAMIC_PT: u8 = 127;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SdpSpecError {
    EmptySessionName,
    InvalidSessionText(String),
    InvalidOriginUsername,
    InvalidUnicastOrigin(String),
    InvalidIpv4Format(String),
    NotMulticastAddress(String),
    ReservedControlMulticast(String),
    InvalidTtl(u8),
    InvalidRtpPort(u16),
    InvalidPayloadType(u8),
    UnsupportedEncoding(String),
    UnsupportedSampleRate(u32),
    InvalidChannelCount(u16),
    UnsupportedPacketTime(String),
    InvalidPtpClockId(String),
    InvalidPtpDomain(u8),
    UnsupportedPtpVersion(String),
    InvalidTsRefclk(String),
    InvalidMediaClk(String),
    MtuExceeded { frame_bytes: usize, mtu: usize },
    DanteInteropViolation(String),
    MissingSdpField(&'static str),
    InvalidSdpLine(String),
    InvalidNumber(String),
    PayloadTypeMismatch { expected: u8, actual: u8 },
}

impl fmt::Display for SdpSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptySessionName => write!(f, "SDP 会话名称不能为空"),
            Self::InvalidSessionText(field) => {
                write!(f, "SDP 字段「{field}」包含非法换行或控制字符")
            }
            Self::InvalidOriginUsername => write!(f, "SDP 来源用户名不能为空且不能包含空白字符"),
            Self::InvalidUnicastOrigin(addr) => write!(f, "SDP 来源单播地址非法：{addr}"),
            Self::InvalidIpv4Format(addr) => write!(f, "IPv4 地址格式非法：{addr}"),
            Self::NotMulticastAddress(addr) => write!(
                f,
                "地址 {addr} 不属于 IPv4 组播范围 224.0.0.0-239.255.255.255"
            ),
            Self::ReservedControlMulticast(addr) => write!(
                f,
                "地址 {addr} 属于链路本地或协议控制保留组播地址，不能用于音频流"
            ),
            Self::InvalidTtl(ttl) => write!(f, "组播 TTL 必须位于 1-255 之间，当前值：{ttl}"),
            Self::InvalidRtpPort(port) => {
                write!(f, "RTP 音频端口必须为不小于 1024 的偶数，当前值：{port}")
            }
            Self::InvalidPayloadType(pt) => {
                write!(f, "RTP 动态负载类型必须位于 96-127 之间，当前值：{pt}")
            }
            Self::UnsupportedEncoding(enc) => write!(f, "不支持的 AoIP 音频编码格式：{enc}"),
            Self::UnsupportedSampleRate(sr) => write!(f, "不支持的 AES67 采样率：{sr} Hz"),
            Self::InvalidChannelCount(ch) => {
                write!(f, "音频通道数必须位于 1-64 之间，当前值：{ch}")
            }
            Self::UnsupportedPacketTime(val) => write!(f, "不支持的封包时长：{val}"),
            Self::InvalidPtpClockId(id) => write!(f, "PTP 时钟标识格式非法：{id}"),
            Self::InvalidPtpDomain(domain) => {
                write!(f, "PTP 时钟域必须位于 0-127 之间，当前值：{domain}")
            }
            Self::UnsupportedPtpVersion(ver) => write!(f, "不支持的 PTP 协议版本：{ver}"),
            Self::InvalidTsRefclk(attr) => write!(f, "ts-refclk 属性格式非法：{attr}"),
            Self::InvalidMediaClk(attr) => write!(f, "mediaclk 属性格式非法：{attr}"),
            Self::MtuExceeded { frame_bytes, mtu } => {
                write!(
                    f,
                    "单包以太网帧长度 {frame_bytes} 字节超过 MTU 上限 {mtu} 字节"
                )
            }
            Self::DanteInteropViolation(reason) => {
                write!(f, "不满足 Dante AES67 互通规范：{reason}")
            }
            Self::MissingSdpField(field) => write!(f, "SDP 缺少必需字段：{field}"),
            Self::InvalidSdpLine(line) => write!(f, "SDP 行格式非法：{line}"),
            Self::InvalidNumber(text) => write!(f, "数值解析失败：{text}"),
            Self::PayloadTypeMismatch { expected, actual } => {
                write!(
                    f,
                    "SDP rtpmap 负载类型不匹配：预期 {expected}，实际 {actual}"
                )
            }
        }
    }
}

impl std::error::Error for SdpSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AudioEncoding {
    L24,
    L16,
}

impl AudioEncoding {
    pub fn sdp_token(self) -> &'static str {
        match self {
            Self::L24 => "L24",
            Self::L16 => "L16",
        }
    }

    pub fn bits_per_sample(self) -> u8 {
        match self {
            Self::L24 => 24,
            Self::L16 => 16,
        }
    }

    pub fn bytes_per_sample(self) -> usize {
        match self {
            Self::L24 => 3,
            Self::L16 => 2,
        }
    }

    pub fn is_aes67_mandatory(self) -> bool {
        matches!(self, Self::L24)
    }

    pub fn parse(token: &str) -> Result<Self, SdpSpecError> {
        match token.trim() {
            "L24" => Ok(Self::L24),
            "L16" => Ok(Self::L16),
            other => Err(SdpSpecError::UnsupportedEncoding(other.to_owned())),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SampleRateHz {
    Hz44100,
    Hz48000,
    Hz96000,
}

impl SampleRateHz {
    pub fn as_u32(self) -> u32 {
        match self {
            Self::Hz44100 => 44_100,
            Self::Hz48000 => 48_000,
            Self::Hz96000 => 96_000,
        }
    }

    pub fn from_u32(value: u32) -> Result<Self, SdpSpecError> {
        match value {
            44_100 => Ok(Self::Hz44100),
            48_000 => Ok(Self::Hz48000),
            96_000 => Ok(Self::Hz96000),
            other => Err(SdpSpecError::UnsupportedSampleRate(other)),
        }
    }

    pub fn is_aes67_mandatory(self) -> bool {
        matches!(self, Self::Hz48000)
    }

    pub fn default_packet_time(self) -> PacketTimeUs {
        let _ = self;
        PacketTimeUs::Us1000
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PacketTimeUs {
    Us125,
    Us250,
    Us333,
    Us1000,
    Us2000,
    Us4000,
}

impl PacketTimeUs {
    pub fn as_u32(self) -> u32 {
        match self {
            Self::Us125 => 125,
            Self::Us250 => 250,
            Self::Us333 => 333,
            Self::Us1000 => 1000,
            Self::Us2000 => 2000,
            Self::Us4000 => 4000,
        }
    }

    pub fn ptime_ms_string(self) -> &'static str {
        match self {
            Self::Us125 => "0.125",
            Self::Us250 => "0.25",
            Self::Us333 => "0.333",
            Self::Us1000 => "1",
            Self::Us2000 => "2",
            Self::Us4000 => "4",
        }
    }

    pub fn from_ms_str(raw: &str) -> Result<Self, SdpSpecError> {
        match raw.trim() {
            "0.125" => Ok(Self::Us125),
            "0.25" | "0.250" => Ok(Self::Us250),
            "0.333" => Ok(Self::Us333),
            "1" | "1.0" | "1.000" => Ok(Self::Us1000),
            "2" | "2.0" | "2.000" => Ok(Self::Us2000),
            "4" | "4.0" | "4.000" => Ok(Self::Us4000),
            other => Err(SdpSpecError::UnsupportedPacketTime(other.to_owned())),
        }
    }

    pub fn samples_per_packet(self, sample_rate: SampleRateHz) -> Result<u32, SdpSpecError> {
        let rate = u64::from(sample_rate.as_u32());
        let ptime = u64::from(self.as_u32());
        let samples = match (sample_rate, self) {
            (SampleRateHz::Hz48000, Self::Us333) => 16,
            (SampleRateHz::Hz96000, Self::Us333) => 32,
            (SampleRateHz::Hz44100, Self::Us125 | Self::Us250 | Self::Us333) => {
                return Err(SdpSpecError::UnsupportedPacketTime(format!(
                    "44100 Hz 不支持整样本封包时长 {}",
                    self.ptime_ms_string()
                )));
            }
            _ => {
                let numer = rate.checked_mul(ptime).ok_or_else(|| {
                    SdpSpecError::UnsupportedPacketTime("封包样本数计算溢出".to_owned())
                })?;
                if numer % 1_000_000 != 0 {
                    return Err(SdpSpecError::UnsupportedPacketTime(format!(
                        "{} Hz 与封包时长 {} ms 无法整除",
                        sample_rate.as_u32(),
                        self.ptime_ms_string()
                    )));
                }
                numer / 1_000_000
            }
        };
        u32::try_from(samples)
            .map_err(|_| SdpSpecError::UnsupportedPacketTime("封包样本数超出范围".to_owned()))
    }

    pub fn is_aes67_mandatory(self) -> bool {
        matches!(self, Self::Us1000)
    }

    pub fn is_dante_aes67_compatible(self) -> bool {
        matches!(self, Self::Us1000 | Self::Us2000)
    }
}

fn parse_ipv4_octets(input: &str) -> Result<[u8; 4], SdpSpecError> {
    let trimmed = input.trim();
    let mut octets = [0u8; 4];
    let mut count = 0usize;
    for part in trimmed.split('.') {
        if count >= 4 || part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
            return Err(SdpSpecError::InvalidIpv4Format(trimmed.to_owned()));
        }
        if part.len() > 1 && part.starts_with('0') {
            return Err(SdpSpecError::InvalidIpv4Format(trimmed.to_owned()));
        }
        let val = part
            .parse::<u8>()
            .map_err(|_| SdpSpecError::InvalidIpv4Format(trimmed.to_owned()))?;
        octets[count] = val;
        count += 1;
    }
    if count != 4 {
        return Err(SdpSpecError::InvalidIpv4Format(trimmed.to_owned()));
    }
    Ok(octets)
}

fn format_ipv4_octets(octets: [u8; 4]) -> String {
    format!("{}.{}.{}.{}", octets[0], octets[1], octets[2], octets[3])
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct MulticastIpv4 {
    octets: [u8; 4],
}

impl MulticastIpv4 {
    pub fn from_octets(octets: [u8; 4]) -> Result<Self, SdpSpecError> {
        let addr_text = format_ipv4_octets(octets);
        if !(224..=239).contains(&octets[0]) {
            return Err(SdpSpecError::NotMulticastAddress(addr_text));
        }
        Ok(Self { octets })
    }

    pub fn validate_media_address(input: &str) -> Result<Self, SdpSpecError> {
        let octets = parse_ipv4_octets(input)?;
        let addr = Self::from_octets(octets)?;
        if !addr.is_valid_media_stream() {
            return Err(SdpSpecError::ReservedControlMulticast(addr.to_string()));
        }
        Ok(addr)
    }

    pub fn octets(self) -> [u8; 4] {
        self.octets
    }

    pub fn is_admin_scoped(self) -> bool {
        self.octets[0] == 239
    }

    pub fn is_dante_aes67_default_range(self) -> bool {
        self.octets[0] == 239 && self.octets[1] == 69
    }

    pub fn is_ptp_address(self) -> bool {
        matches!(self.octets, [224, 0, 1, 129] | [224, 0, 1, 130])
    }

    pub fn is_sap_address(self) -> bool {
        matches!(self.octets, [239, 255, 255, 255] | [224, 2, 127, 254])
    }

    pub fn is_link_local_control(self) -> bool {
        self.octets[0] == 224 && self.octets[1] == 0 && self.octets[2] == 0
    }

    pub fn is_valid_media_stream(self) -> bool {
        !self.is_link_local_control() && !self.is_ptp_address() && !self.is_sap_address()
    }
}

impl fmt::Display for MulticastIpv4 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}.{}.{}.{}",
            self.octets[0], self.octets[1], self.octets[2], self.octets[3]
        )
    }
}

impl FromStr for MulticastIpv4 {
    type Err = SdpSpecError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::validate_media_address(s)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PtpClockId {
    bytes: [u8; 8],
}

impl PtpClockId {
    pub fn from_bytes(bytes: [u8; 8]) -> Self {
        Self { bytes }
    }

    pub fn as_bytes(self) -> [u8; 8] {
        self.bytes
    }

    pub fn parse(input: &str) -> Result<Self, SdpSpecError> {
        let trimmed = input.trim();
        let mut bytes = [0u8; 8];
        let mut count = 0usize;
        for part in trimmed.split('-') {
            if count >= 8 || part.len() != 2 || !part.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(SdpSpecError::InvalidPtpClockId(trimmed.to_owned()));
            }
            let val = u8::from_str_radix(part, 16)
                .map_err(|_| SdpSpecError::InvalidPtpClockId(trimmed.to_owned()))?;
            bytes[count] = val;
            count += 1;
        }
        if count != 8 {
            return Err(SdpSpecError::InvalidPtpClockId(trimmed.to_owned()));
        }
        Ok(Self { bytes })
    }

    pub fn format_hyphen_upper(self) -> String {
        let [b0, b1, b2, b3, b4, b5, b6, b7] = self.bytes;
        format!("{b0:02X}-{b1:02X}-{b2:02X}-{b3:02X}-{b4:02X}-{b5:02X}-{b6:02X}-{b7:02X}")
    }
}

impl fmt::Display for PtpClockId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.format_hyphen_upper())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PtpVersion {
    Ieee1588_2008,
    Ieee1588_2019,
}

impl PtpVersion {
    pub fn sdp_token(self) -> &'static str {
        match self {
            Self::Ieee1588_2008 => "IEEE1588-2008",
            Self::Ieee1588_2019 => "IEEE1588-2019",
        }
    }

    pub fn parse(token: &str) -> Result<Self, SdpSpecError> {
        match token.trim() {
            "IEEE1588-2008" => Ok(Self::Ieee1588_2008),
            "IEEE1588-2019" => Ok(Self::Ieee1588_2019),
            other => Err(SdpSpecError::UnsupportedPtpVersion(other.to_owned())),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PtpClockDomain {
    pub version: PtpVersion,
    pub grandmaster: PtpClockId,
    pub domain: u8,
}

impl PtpClockDomain {
    pub fn new(
        version: PtpVersion,
        grandmaster: PtpClockId,
        domain: u8,
    ) -> Result<Self, SdpSpecError> {
        if domain > MAX_PTP_DOMAIN {
            return Err(SdpSpecError::InvalidPtpDomain(domain));
        }
        Ok(Self {
            version,
            grandmaster,
            domain,
        })
    }

    pub fn is_aes67_default(self) -> bool {
        self.version == PtpVersion::Ieee1588_2008 && self.domain == 0
    }

    pub fn compatible_with(self, other: Self) -> bool {
        self.version == other.version
            && self.grandmaster == other.grandmaster
            && self.domain == other.domain
    }

    pub fn to_ts_refclk_attr(self) -> String {
        format!(
            "ptp={}:{}:{}",
            self.version.sdp_token(),
            self.grandmaster.format_hyphen_upper(),
            self.domain
        )
    }

    pub fn parse_ts_refclk(attr: &str) -> Result<Self, SdpSpecError> {
        let trimmed = attr.trim();
        let rest = trimmed
            .strip_prefix("ptp=")
            .ok_or_else(|| SdpSpecError::InvalidTsRefclk(trimmed.to_owned()))?;
        let mut parts = rest.split(':');
        let ver_str = parts
            .next()
            .ok_or_else(|| SdpSpecError::InvalidTsRefclk(trimmed.to_owned()))?;
        let clock_str = parts
            .next()
            .ok_or_else(|| SdpSpecError::InvalidTsRefclk(trimmed.to_owned()))?;
        let domain_str = parts
            .next()
            .ok_or_else(|| SdpSpecError::InvalidTsRefclk(trimmed.to_owned()))?;
        if parts.next().is_some() {
            return Err(SdpSpecError::InvalidTsRefclk(trimmed.to_owned()));
        }
        let version = PtpVersion::parse(ver_str)?;
        let grandmaster = PtpClockId::parse(clock_str)?;
        let domain = domain_str
            .parse::<u8>()
            .map_err(|_| SdpSpecError::InvalidNumber(domain_str.to_owned()))?;
        Self::new(version, grandmaster, domain)
    }
}

fn validate_no_ctrl_chars(field: &str, value: &str) -> Result<(), SdpSpecError> {
    if value
        .bytes()
        .any(|b| b == b'\r' || b == b'\n' || b == b'\0')
    {
        return Err(SdpSpecError::InvalidSessionText(field.to_owned()));
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SdpSession {
    pub session_name: String,
    pub origin_username: String,
    pub session_id: u64,
    pub session_version: u64,
    pub unicast_origin: [u8; 4],
    pub multicast_addr: MulticastIpv4,
    pub ttl: u8,
    pub port: u16,
    pub payload_type: u8,
    pub encoding: AudioEncoding,
    pub sample_rate: SampleRateHz,
    pub channels: u16,
    pub packet_time: PacketTimeUs,
    pub ptp_clock: PtpClockDomain,
    pub mediaclk_direct: u64,
}

impl SdpSession {
    pub fn validate(&self) -> Result<(), SdpSpecError> {
        if self.session_name.trim().is_empty() {
            return Err(SdpSpecError::EmptySessionName);
        }
        validate_no_ctrl_chars("s", &self.session_name)?;
        if self.origin_username.is_empty()
            || self
                .origin_username
                .bytes()
                .any(|b| b.is_ascii_whitespace() || b == b'\0')
        {
            return Err(SdpSpecError::InvalidOriginUsername);
        }
        if (224..=239).contains(&self.unicast_origin[0]) || self.unicast_origin == [0, 0, 0, 0] {
            return Err(SdpSpecError::InvalidUnicastOrigin(format_ipv4_octets(
                self.unicast_origin,
            )));
        }
        if !self.multicast_addr.is_valid_media_stream() {
            return Err(SdpSpecError::ReservedControlMulticast(
                self.multicast_addr.to_string(),
            ));
        }
        if self.ttl == 0 {
            return Err(SdpSpecError::InvalidTtl(self.ttl));
        }
        if self.port < MIN_RTP_PORT || !self.port.is_multiple_of(2) {
            return Err(SdpSpecError::InvalidRtpPort(self.port));
        }
        if !(MIN_DYNAMIC_PT..=MAX_DYNAMIC_PT).contains(&self.payload_type) {
            return Err(SdpSpecError::InvalidPayloadType(self.payload_type));
        }
        if self.channels == 0 || self.channels > MAX_AES67_CHANNELS {
            return Err(SdpSpecError::InvalidChannelCount(self.channels));
        }
        if self.ptp_clock.domain > MAX_PTP_DOMAIN {
            return Err(SdpSpecError::InvalidPtpDomain(self.ptp_clock.domain));
        }
        let _ = self.packet_time.samples_per_packet(self.sample_rate)?;
        Ok(())
    }

    pub fn payload_bytes_per_packet(&self) -> Result<usize, SdpSpecError> {
        let samples = self.packet_time.samples_per_packet(self.sample_rate)?;
        let total = usize::try_from(samples)
            .ok()
            .and_then(|s| s.checked_mul(usize::from(self.channels)))
            .and_then(|sc| sc.checked_mul(self.encoding.bytes_per_sample()))
            .ok_or_else(|| SdpSpecError::InvalidChannelCount(self.channels))?;
        Ok(total)
    }

    pub fn udp_payload_bytes(&self) -> Result<usize, SdpSpecError> {
        let payload = self.payload_bytes_per_packet()?;
        payload
            .checked_add(RTP_HEADER_BYTES)
            .ok_or_else(|| SdpSpecError::InvalidChannelCount(self.channels))
    }

    pub fn ethernet_frame_bytes(&self) -> Result<usize, SdpSpecError> {
        let udp_payload = self.udp_payload_bytes()?;
        udp_payload
            .checked_add(UDP_HEADER_BYTES)
            .and_then(|v| v.checked_add(IPV4_HEADER_BYTES))
            .and_then(|v| v.checked_add(ETHERNET_HEADER_BYTES))
            .ok_or_else(|| SdpSpecError::InvalidChannelCount(self.channels))
    }

    pub fn check_mtu_1500(&self) -> Result<usize, SdpSpecError> {
        let frame_bytes = self.ethernet_frame_bytes()?;
        if frame_bytes > STANDARD_MTU_BYTES {
            return Err(SdpSpecError::MtuExceeded {
                frame_bytes,
                mtu: STANDARD_MTU_BYTES,
            });
        }
        Ok(frame_bytes)
    }

    pub fn audio_bitrate_bps(&self) -> u64 {
        u64::from(self.sample_rate.as_u32())
            * u64::from(self.channels)
            * u64::from(self.encoding.bits_per_sample())
    }

    pub fn check_dante_aes67_interop(&self) -> Result<(), SdpSpecError> {
        self.validate()?;
        if self.sample_rate != SampleRateHz::Hz48000 {
            return Err(SdpSpecError::DanteInteropViolation(format!(
                "采样率应为 48000 Hz，当前为 {} Hz",
                self.sample_rate.as_u32()
            )));
        }
        if self.encoding != AudioEncoding::L24 {
            return Err(SdpSpecError::DanteInteropViolation(format!(
                "编码应为 L24，当前为 {}",
                self.encoding.sdp_token()
            )));
        }
        if !self.packet_time.is_dante_aes67_compatible() {
            return Err(SdpSpecError::DanteInteropViolation(format!(
                "封包时长应为 1 ms 或 2 ms，当前为 {} ms",
                self.packet_time.ptime_ms_string()
            )));
        }
        if self.channels > MAX_DANTE_FLOW_CHANNELS {
            return Err(SdpSpecError::DanteInteropViolation(format!(
                "单条 Dante AES67 流最多支持 {MAX_DANTE_FLOW_CHANNELS} 通道，当前为 {}",
                self.channels
            )));
        }
        if !self.multicast_addr.is_dante_aes67_default_range() {
            return Err(SdpSpecError::DanteInteropViolation(format!(
                "组播地址建议位于 239.69.0.0/16，当前为 {}",
                self.multicast_addr
            )));
        }
        if !self.ptp_clock.is_aes67_default() {
            return Err(SdpSpecError::DanteInteropViolation(format!(
                "PTP 时钟应为 IEEE1588-2008 域 0，当前为 {} 域 {}",
                self.ptp_clock.version.sdp_token(),
                self.ptp_clock.domain
            )));
        }
        let _ = self.check_mtu_1500()?;
        Ok(())
    }

    pub fn format_sdp(&self) -> Result<String, SdpSpecError> {
        self.validate()?;
        let origin_ip = format_ipv4_octets(self.unicast_origin);
        let mut out = String::new();
        out.push_str("v=0\r\n");
        out.push_str(&format!(
            "o={} {} {} IN IP4 {}\r\n",
            self.origin_username, self.session_id, self.session_version, origin_ip
        ));
        out.push_str(&format!("s={}\r\n", self.session_name));
        out.push_str(&format!(
            "c=IN IP4 {}/{}\r\n",
            self.multicast_addr, self.ttl
        ));
        out.push_str("t=0 0\r\n");
        out.push_str(&format!(
            "m=audio {} RTP/AVP {}\r\n",
            self.port, self.payload_type
        ));
        out.push_str(&format!(
            "a=rtpmap:{} {}/{}/{}\r\n",
            self.payload_type,
            self.encoding.sdp_token(),
            self.sample_rate.as_u32(),
            self.channels
        ));
        out.push_str(&format!(
            "a=ptime:{}\r\n",
            self.packet_time.ptime_ms_string()
        ));
        out.push_str(&format!(
            "a=ts-refclk:{}\r\n",
            self.ptp_clock.to_ts_refclk_attr()
        ));
        out.push_str(&format!("a=mediaclk:direct={}\r\n", self.mediaclk_direct));
        Ok(out)
    }

    pub fn parse_sdp(text: &str) -> Result<Self, SdpSpecError> {
        let mut version_seen = false;
        let mut origin: Option<(String, u64, u64, [u8; 4])> = None;
        let mut session_name: Option<String> = None;
        let mut connection: Option<(MulticastIpv4, u8)> = None;
        let mut timing_seen = false;
        let mut media: Option<(u16, u8)> = None;
        let mut rtpmap: Option<(u8, AudioEncoding, SampleRateHz, u16)> = None;
        let mut ptime: Option<PacketTimeUs> = None;
        let mut ptp_clock: Option<PtpClockDomain> = None;
        let mut mediaclk_direct: Option<u64> = None;

        for raw_line in text.lines() {
            let line = raw_line.trim_end_matches('\r');
            if line.is_empty() {
                continue;
            }
            if let Some(val) = line.strip_prefix("v=") {
                if val != "0" {
                    return Err(SdpSpecError::InvalidSdpLine(line.to_owned()));
                }
                version_seen = true;
            } else if let Some(val) = line.strip_prefix("o=") {
                let mut parts = val.split_whitespace();
                let username = parts
                    .next()
                    .ok_or_else(|| SdpSpecError::InvalidSdpLine(line.to_owned()))?;
                let sid_str = parts
                    .next()
                    .ok_or_else(|| SdpSpecError::InvalidSdpLine(line.to_owned()))?;
                let sver_str = parts
                    .next()
                    .ok_or_else(|| SdpSpecError::InvalidSdpLine(line.to_owned()))?;
                let net_type = parts
                    .next()
                    .ok_or_else(|| SdpSpecError::InvalidSdpLine(line.to_owned()))?;
                let addr_type = parts
                    .next()
                    .ok_or_else(|| SdpSpecError::InvalidSdpLine(line.to_owned()))?;
                let ip_str = parts
                    .next()
                    .ok_or_else(|| SdpSpecError::InvalidSdpLine(line.to_owned()))?;
                if parts.next().is_some() || net_type != "IN" || addr_type != "IP4" {
                    return Err(SdpSpecError::InvalidSdpLine(line.to_owned()));
                }
                let sid = sid_str
                    .parse::<u64>()
                    .map_err(|_| SdpSpecError::InvalidNumber(sid_str.to_owned()))?;
                let sver = sver_str
                    .parse::<u64>()
                    .map_err(|_| SdpSpecError::InvalidNumber(sver_str.to_owned()))?;
                let ip = parse_ipv4_octets(ip_str)?;
                origin = Some((username.to_owned(), sid, sver, ip));
            } else if let Some(val) = line.strip_prefix("s=") {
                session_name = Some(val.to_owned());
            } else if let Some(val) = line.strip_prefix("c=") {
                let mut parts = val.split_whitespace();
                let net_type = parts
                    .next()
                    .ok_or_else(|| SdpSpecError::InvalidSdpLine(line.to_owned()))?;
                let addr_type = parts
                    .next()
                    .ok_or_else(|| SdpSpecError::InvalidSdpLine(line.to_owned()))?;
                let addr_ttl = parts
                    .next()
                    .ok_or_else(|| SdpSpecError::InvalidSdpLine(line.to_owned()))?;
                if parts.next().is_some() || net_type != "IN" || addr_type != "IP4" {
                    return Err(SdpSpecError::InvalidSdpLine(line.to_owned()));
                }
                let mut segs = addr_ttl.split('/');
                let addr_str = segs
                    .next()
                    .ok_or_else(|| SdpSpecError::InvalidSdpLine(line.to_owned()))?;
                let ttl_str = segs
                    .next()
                    .ok_or_else(|| SdpSpecError::InvalidSdpLine(line.to_owned()))?;
                if segs.next().is_some() {
                    return Err(SdpSpecError::InvalidSdpLine(line.to_owned()));
                }
                let addr = MulticastIpv4::validate_media_address(addr_str)?;
                let ttl = ttl_str
                    .parse::<u8>()
                    .map_err(|_| SdpSpecError::InvalidNumber(ttl_str.to_owned()))?;
                connection = Some((addr, ttl));
            } else if let Some(val) = line.strip_prefix("t=") {
                if val.trim() != "0 0" {
                    return Err(SdpSpecError::InvalidSdpLine(line.to_owned()));
                }
                timing_seen = true;
            } else if let Some(val) = line.strip_prefix("m=") {
                let mut parts = val.split_whitespace();
                let kind = parts
                    .next()
                    .ok_or_else(|| SdpSpecError::InvalidSdpLine(line.to_owned()))?;
                let port_str = parts
                    .next()
                    .ok_or_else(|| SdpSpecError::InvalidSdpLine(line.to_owned()))?;
                let proto = parts
                    .next()
                    .ok_or_else(|| SdpSpecError::InvalidSdpLine(line.to_owned()))?;
                let pt_str = parts
                    .next()
                    .ok_or_else(|| SdpSpecError::InvalidSdpLine(line.to_owned()))?;
                if parts.next().is_some() || kind != "audio" || proto != "RTP/AVP" {
                    return Err(SdpSpecError::InvalidSdpLine(line.to_owned()));
                }
                let port = port_str
                    .parse::<u16>()
                    .map_err(|_| SdpSpecError::InvalidNumber(port_str.to_owned()))?;
                let pt = pt_str
                    .parse::<u8>()
                    .map_err(|_| SdpSpecError::InvalidNumber(pt_str.to_owned()))?;
                media = Some((port, pt));
            } else if let Some(val) = line.strip_prefix("a=rtpmap:") {
                let mut parts = val.split_whitespace();
                let pt_str = parts
                    .next()
                    .ok_or_else(|| SdpSpecError::InvalidSdpLine(line.to_owned()))?;
                let spec_str = parts
                    .next()
                    .ok_or_else(|| SdpSpecError::InvalidSdpLine(line.to_owned()))?;
                if parts.next().is_some() {
                    return Err(SdpSpecError::InvalidSdpLine(line.to_owned()));
                }
                let pt = pt_str
                    .parse::<u8>()
                    .map_err(|_| SdpSpecError::InvalidNumber(pt_str.to_owned()))?;
                let mut segs = spec_str.split('/');
                let enc_str = segs
                    .next()
                    .ok_or_else(|| SdpSpecError::InvalidSdpLine(line.to_owned()))?;
                let sr_str = segs
                    .next()
                    .ok_or_else(|| SdpSpecError::InvalidSdpLine(line.to_owned()))?;
                let ch_str = segs
                    .next()
                    .ok_or_else(|| SdpSpecError::InvalidSdpLine(line.to_owned()))?;
                if segs.next().is_some() {
                    return Err(SdpSpecError::InvalidSdpLine(line.to_owned()));
                }
                let encoding = AudioEncoding::parse(enc_str)?;
                let sr_num = sr_str
                    .parse::<u32>()
                    .map_err(|_| SdpSpecError::InvalidNumber(sr_str.to_owned()))?;
                let sample_rate = SampleRateHz::from_u32(sr_num)?;
                let channels = ch_str
                    .parse::<u16>()
                    .map_err(|_| SdpSpecError::InvalidNumber(ch_str.to_owned()))?;
                rtpmap = Some((pt, encoding, sample_rate, channels));
            } else if let Some(val) = line.strip_prefix("a=ptime:") {
                ptime = Some(PacketTimeUs::from_ms_str(val)?);
            } else if let Some(val) = line.strip_prefix("a=ts-refclk:") {
                ptp_clock = Some(PtpClockDomain::parse_ts_refclk(val)?);
            } else if let Some(val) = line.strip_prefix("a=mediaclk:") {
                let offset_str = val
                    .trim()
                    .strip_prefix("direct=")
                    .ok_or_else(|| SdpSpecError::InvalidMediaClk(val.to_owned()))?;
                let offset = offset_str
                    .parse::<u64>()
                    .map_err(|_| SdpSpecError::InvalidMediaClk(val.to_owned()))?;
                mediaclk_direct = Some(offset);
            }
        }

        if !version_seen {
            return Err(SdpSpecError::MissingSdpField("v="));
        }
        let (origin_username, session_id, session_version, unicast_origin) =
            origin.ok_or(SdpSpecError::MissingSdpField("o="))?;
        let session_name = session_name.ok_or(SdpSpecError::MissingSdpField("s="))?;
        let (multicast_addr, ttl) = connection.ok_or(SdpSpecError::MissingSdpField("c="))?;
        if !timing_seen {
            return Err(SdpSpecError::MissingSdpField("t="));
        }
        let (port, payload_type) = media.ok_or(SdpSpecError::MissingSdpField("m="))?;
        let (rtpmap_pt, encoding, sample_rate, channels) =
            rtpmap.ok_or(SdpSpecError::MissingSdpField("a=rtpmap"))?;
        if rtpmap_pt != payload_type {
            return Err(SdpSpecError::PayloadTypeMismatch {
                expected: payload_type,
                actual: rtpmap_pt,
            });
        }
        let packet_time = ptime.ok_or(SdpSpecError::MissingSdpField("a=ptime"))?;
        let ptp_clock = ptp_clock.ok_or(SdpSpecError::MissingSdpField("a=ts-refclk"))?;
        let mediaclk_direct = mediaclk_direct.ok_or(SdpSpecError::MissingSdpField("a=mediaclk"))?;

        let session = Self {
            session_name,
            origin_username,
            session_id,
            session_version,
            unicast_origin,
            multicast_addr,
            ttl,
            port,
            payload_type,
            encoding,
            sample_rate,
            channels,
            packet_time,
            ptp_clock,
            mediaclk_direct,
        };
        session.validate()?;
        Ok(session)
    }
}

#[cfg(test)]
mod tests;

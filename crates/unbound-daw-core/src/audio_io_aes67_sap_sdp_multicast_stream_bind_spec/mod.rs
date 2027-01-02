use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

const SAP_VERSION_ONE: u8 = 1;
const SAP_MIME_SDP: &str = "application/sdp";
const AES67_MIN_DYNAMIC_PT: u8 = 96;
const AES67_MAX_DYNAMIC_PT: u8 = 127;
const AES67_MAX_CHANNELS: u16 = 64;
const AES67_MIN_RATE: u32 = 44100;
const AES67_MAX_RATE: u32 = 96000;
const AES67_MAX_PTP_DOMAIN: u8 = 127;
const MAX_EVEN_RTP_PORT: u16 = 65534;
const MAX_STREAM_NAME_LEN: usize = 128;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Aes67BindError {
    SapPacketTooShort {
        actual: usize,
        expected: usize,
    },
    SapUnsupportedVersion {
        version: u8,
    },
    SapReservedBitSet,
    SapEncryptedUnsupported,
    SapCompressedUnsupported,
    SapInvalidPayloadType {
        value: String,
    },
    SapInvalidSdpEncoding,
    SdpMissingField {
        field: &'static str,
    },
    SdpInvalidVersion {
        value: String,
    },
    SdpInvalidOrigin {
        line: String,
    },
    SdpInvalidConnection {
        line: String,
    },
    SdpInvalidMediaLine {
        line: String,
    },
    SdpInvalidTransport {
        value: String,
    },
    SdpInvalidPort {
        value: String,
    },
    SdpOddRtpPort {
        port: u16,
    },
    SdpPortOutOfRange {
        port: u16,
    },
    SdpInvalidPayloadType {
        value: String,
    },
    SdpUnsupportedPayloadType {
        payload_type: u8,
    },
    SdpInvalidRtpmap {
        value: String,
    },
    SdpUnsupportedEncoding {
        encoding: String,
    },
    SdpUnsupportedSampleRate {
        rate_hz: u32,
    },
    SdpInvalidChannelCount {
        channels: u16,
    },
    SdpInvalidPtime {
        value: String,
    },
    SdpInvalidFramecount {
        value: String,
    },
    SdpFramecountMismatch {
        expected: u32,
        actual: u32,
    },
    SdpInvalidRefclk {
        value: String,
    },
    SdpInvalidPtpDomain {
        domain: u32,
    },
    SdpInvalidMediaclk {
        value: String,
    },
    SdpNonMulticastAddress {
        addr: String,
    },
    SdpOutsideAes67Range {
        addr: String,
    },
    SdpInvalidTtl {
        value: String,
    },
    SdpInvalidAddressCount {
        value: String,
    },
    SdpMissingAudioMedia,
    SdpMissingRtpmap {
        payload_type: u8,
    },
    SdpMissingRefclk,
    SdpMissingPtime,
    SdpEmptySessionName,
    SdpSessionNameTooLong {
        len: usize,
        max: usize,
    },
    SdpUnsupportedIpv6Bind,
    BindCapacityReached {
        capacity: usize,
    },
    BindDuplicateEndpoint {
        group: Ipv4Addr,
        port: u16,
    },
    BindPortPairConflict {
        existing_port: u16,
        requested_port: u16,
    },
    BindSessionAlreadyActive {
        session_key: String,
    },
    BindStreamNotFound {
        origin_ip: IpAddr,
        msg_id_hash: u16,
    },
    BindNumericOverflow,
}

impl fmt::Display for Aes67BindError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SapPacketTooShort { actual, expected } => {
                write!(
                    f,
                    "SAP 报文长度不足：实际 {actual} 字节，至少需要 {expected} 字节"
                )
            }
            Self::SapUnsupportedVersion { version } => {
                write!(f, "不支持的 SAP 版本号：{version}（仅支持版本 1）")
            }
            Self::SapReservedBitSet => write!(f, "SAP 报头保留位必须为 0"),
            Self::SapEncryptedUnsupported => write!(f, "暂不支持加密的 SAP 报文"),
            Self::SapCompressedUnsupported => write!(f, "暂不支持压缩的 SAP 报文"),
            Self::SapInvalidPayloadType { value } => {
                write!(f, "SAP 负载类型非法：{value}（期望 application/sdp）")
            }
            Self::SapInvalidSdpEncoding => write!(f, "SAP 载荷中的 SDP 文本不是有效 UTF-8"),
            Self::SdpMissingField { field } => write!(f, "SDP 缺少必需字段：{field}"),
            Self::SdpInvalidVersion { value } => {
                write!(f, "SDP 协议版本非法：{value}（仅支持 0）")
            }
            Self::SdpInvalidOrigin { line } => write!(f, "SDP 来源行格式非法：{line}"),
            Self::SdpInvalidConnection { line } => write!(f, "SDP 连接行格式非法：{line}"),
            Self::SdpInvalidMediaLine { line } => write!(f, "SDP 媒体行格式非法：{line}"),
            Self::SdpInvalidTransport { value } => {
                write!(f, "不支持的传输协议：{value}（AES67 要求 RTP/AVP）")
            }
            Self::SdpInvalidPort { value } => write!(f, "SDP 端口号无法解析：{value}"),
            Self::SdpOddRtpPort { port } => {
                write!(f, "RTP 端口号必须为偶数，收到奇数端口：{port}")
            }
            Self::SdpPortOutOfRange { port } => {
                write!(f, "RTP 端口号超出有效范围：{port}（须位于 2..=65534）")
            }
            Self::SdpInvalidPayloadType { value } => write!(f, "SDP 负载类型无法解析：{value}"),
            Self::SdpUnsupportedPayloadType { payload_type } => {
                write!(
                    f,
                    "AES67 动态负载类型超出范围：{payload_type}（须位于 96..=127）"
                )
            }
            Self::SdpInvalidRtpmap { value } => write!(f, "SDP rtpmap 属性格式非法：{value}"),
            Self::SdpUnsupportedEncoding { encoding } => {
                write!(f, "不支持的音频编码格式：{encoding}（仅支持 L16 或 L24）")
            }
            Self::SdpUnsupportedSampleRate { rate_hz } => {
                write!(
                    f,
                    "不支持的采样率：{rate_hz} Hz（仅支持 44100/48000/96000 Hz）"
                )
            }
            Self::SdpInvalidChannelCount { channels } => {
                write!(f, "声道数非法：{channels}（须位于 1..=64）")
            }
            Self::SdpInvalidPtime { value } => write!(f, "SDP ptime 属性非法：{value}"),
            Self::SdpInvalidFramecount { value } => write!(f, "SDP framecount 属性非法：{value}"),
            Self::SdpFramecountMismatch { expected, actual } => {
                write!(
                    f,
                    "framecount 与采样率及 ptime 不一致：期望 {expected}，实际 {actual}"
                )
            }
            Self::SdpInvalidRefclk { value } => write!(f, "SDP ts-refclk 属性格式非法：{value}"),
            Self::SdpInvalidPtpDomain { domain } => {
                write!(f, "PTP 时钟域超出范围：{domain}（须位于 0..=127）")
            }
            Self::SdpInvalidMediaclk { value } => write!(f, "SDP mediaclk 属性格式非法：{value}"),
            Self::SdpNonMulticastAddress { addr } => write!(f, "连接地址不是组播地址：{addr}"),
            Self::SdpOutsideAes67Range { addr } => {
                write!(f, "组播地址不在 AES67 推荐范围 239.69.0.0/16 内：{addr}")
            }
            Self::SdpInvalidTtl { value } => write!(f, "SDP 组播 TTL 非法：{value}"),
            Self::SdpInvalidAddressCount { value } => write!(f, "SDP 组播地址数量非法：{value}"),
            Self::SdpMissingAudioMedia => write!(f, "SDP 缺少至少一个 m=audio 媒体描述"),
            Self::SdpMissingRtpmap { payload_type } => {
                write!(f, "SDP 缺少负载类型 {payload_type} 对应的 rtpmap 属性")
            }
            Self::SdpMissingRefclk => write!(f, "AES67 校验要求包含 ts-refclk 时钟参考属性"),
            Self::SdpMissingPtime => write!(f, "AES67 校验要求包含 ptime 打包时长属性"),
            Self::SdpEmptySessionName => write!(f, "SDP 会话名称不能为空"),
            Self::SdpSessionNameTooLong { len, max } => {
                write!(f, "SDP 会话名称过长：当前 {len} 字节，上限 {max} 字节")
            }
            Self::SdpUnsupportedIpv6Bind => write!(f, "当前绑定表仅支持 IPv4 组播地址"),
            Self::BindCapacityReached { capacity } => {
                write!(f, "组播流绑定表已满，上限 {capacity} 条")
            }
            Self::BindDuplicateEndpoint { group, port } => {
                write!(f, "组播端点重复绑定：{group}:{port}")
            }
            Self::BindPortPairConflict {
                existing_port,
                requested_port,
            } => write!(
                f,
                "本地 RTP/RTCP 端口对冲突：已占用 {existing_port}/{existing_rtcp}，请求 {requested_port}/{requested_rtcp}",
                existing_rtcp = existing_port.saturating_add(1),
                requested_rtcp = requested_port.saturating_add(1)
            ),
            Self::BindSessionAlreadyActive { session_key } => {
                write!(f, "会话已处于绑定状态：{session_key}")
            }
            Self::BindStreamNotFound {
                origin_ip,
                msg_id_hash,
            } => write!(
                f,
                "未找到待解绑的组播流：来源 {origin_ip}，消息哈希 {msg_id_hash:#06x}"
            ),
            Self::BindNumericOverflow => write!(f, "音频流带宽或采样数计算发生溢出"),
        }
    }
}

impl std::error::Error for Aes67BindError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SapMessageType {
    Announcement,
    Deletion,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SapPacketHeader {
    pub version: u8,
    pub message_type: SapMessageType,
    pub msg_id_hash: u16,
    pub origin_ip: IpAddr,
    pub auth_data_words: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SapPacket {
    pub header: SapPacketHeader,
    pub sdp_text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Aes67Encoding {
    L16,
    L24,
}

impl Aes67Encoding {
    pub fn bits_per_sample(self) -> u32 {
        match self {
            Self::L16 => 16,
            Self::L24 => 24,
        }
    }

    pub fn bytes_per_sample(self) -> u32 {
        match self {
            Self::L16 => 2,
            Self::L24 => 3,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::L16 => "L16",
            Self::L24 => "L24",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SdpOrigin {
    pub username: String,
    pub session_id: String,
    pub session_version: String,
    pub nettype: String,
    pub addrtype: String,
    pub unicast_address: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SdpConnection {
    pub nettype: String,
    pub addrtype: String,
    pub address: IpAddr,
    pub ttl: Option<u8>,
    pub address_count: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PtpRefClk {
    pub version: String,
    pub clock_id: String,
    pub domain: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SdpRtpMap {
    pub payload_type: u8,
    pub encoding: Aes67Encoding,
    pub sample_rate_hz: u32,
    pub channels: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SdpAudioMedia {
    pub port: u16,
    pub rtcp_port: u16,
    pub transport: String,
    pub payload_types: Vec<u8>,
    pub connection: Option<SdpConnection>,
    pub rtpmap: BTreeMap<u8, SdpRtpMap>,
    pub ptime_us: Option<u32>,
    pub framecount: Option<u32>,
    pub ts_refclk: Option<PtpRefClk>,
    pub mediaclk_direct: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SdpSession {
    pub version: u8,
    pub origin: SdpOrigin,
    pub session_name: String,
    pub connection: Option<SdpConnection>,
    pub timing_start: u64,
    pub timing_stop: u64,
    pub ts_refclk: Option<PtpRefClk>,
    pub mediaclk_direct: Option<u64>,
    pub audio_media: Vec<SdpAudioMedia>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Aes67BindPolicy {
    pub require_aes67_range: bool,
    pub require_ptp_refclk: bool,
    pub require_ptime: bool,
    pub exclusive_local_ports: bool,
    pub max_streams: usize,
}

impl Default for Aes67BindPolicy {
    fn default() -> Self {
        Self {
            require_aes67_range: true,
            require_ptp_refclk: true,
            require_ptime: true,
            exclusive_local_ports: false,
            max_streams: 64,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct StreamEndpointKey {
    pub group: Ipv4Addr,
    pub rtp_port: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamBandwidthMetrics {
    pub samples_per_packet: u32,
    pub payload_bytes_per_packet: u32,
    pub packets_per_second: u32,
    pub payload_bitrate_bps: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoundMulticastStream {
    pub endpoint: StreamEndpointKey,
    pub rtcp_port: u16,
    pub ttl: u8,
    pub session_key: String,
    pub session_name: String,
    pub origin_ip: IpAddr,
    pub msg_id_hash: u16,
    pub encoding: Aes67Encoding,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub ptime_us: u32,
    pub payload_type: u8,
    pub ptp_domain: Option<u8>,
    pub metrics: StreamBandwidthMetrics,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BindTableSnapshot {
    pub stream_count: usize,
    pub active_session_count: usize,
    pub total_payload_bitrate_bps: u64,
    pub endpoints: Vec<StreamEndpointKey>,
}

#[derive(Debug, Clone)]
pub struct MulticastBindTable {
    policy: Aes67BindPolicy,
    streams: BTreeMap<StreamEndpointKey, BoundMulticastStream>,
    active_sessions: BTreeSet<String>,
    local_ports: BTreeMap<u16, StreamEndpointKey>,
}

impl MulticastBindTable {
    pub fn new(policy: Aes67BindPolicy) -> Self {
        Self {
            policy,
            streams: BTreeMap::new(),
            active_sessions: BTreeSet::new(),
            local_ports: BTreeMap::new(),
        }
    }

    pub fn policy(&self) -> &Aes67BindPolicy {
        &self.policy
    }

    pub fn bind_sap_packet(
        &mut self,
        bytes: &[u8],
    ) -> Result<Vec<StreamEndpointKey>, Aes67BindError> {
        let packet = parse_sap_packet(bytes)?;
        match packet.header.message_type {
            SapMessageType::Deletion => {
                self.unbind_by_sap_identity(packet.header.origin_ip, packet.header.msg_id_hash)?;
                Ok(Vec::new())
            }
            SapMessageType::Announcement => {
                let session = SdpSession::parse(&packet.sdp_text)?;
                self.bind_session(&session, packet.header.origin_ip, packet.header.msg_id_hash)
            }
        }
    }

    pub fn bind_session(
        &mut self,
        session: &SdpSession,
        origin_ip: IpAddr,
        msg_id_hash: u16,
    ) -> Result<Vec<StreamEndpointKey>, Aes67BindError> {
        session.validate_aes67(&self.policy)?;
        let session_key = make_session_key(session);
        if self.active_sessions.contains(&session_key) {
            return Err(Aes67BindError::BindSessionAlreadyActive { session_key });
        }
        let needed = session.audio_media.len();
        if self.streams.len().saturating_add(needed) > self.policy.max_streams {
            return Err(Aes67BindError::BindCapacityReached {
                capacity: self.policy.max_streams,
            });
        }

        let mut staged = Vec::with_capacity(needed);
        for media in &session.audio_media {
            let conn = media
                .connection
                .as_ref()
                .or(session.connection.as_ref())
                .ok_or(Aes67BindError::SdpMissingField { field: "c=" })?;
            let group = match conn.address {
                IpAddr::V4(v4) => v4,
                IpAddr::V6(_) => return Err(Aes67BindError::SdpUnsupportedIpv6Bind),
            };
            let endpoint = StreamEndpointKey {
                group,
                rtp_port: media.port,
            };
            if self.streams.contains_key(&endpoint)
                || staged
                    .iter()
                    .any(|s: &BoundMulticastStream| s.endpoint == endpoint)
            {
                return Err(Aes67BindError::BindDuplicateEndpoint {
                    group,
                    port: media.port,
                });
            }
            if self.policy.exclusive_local_ports {
                if let Some((&existing_port, _)) = self
                    .local_ports
                    .iter()
                    .find(|(p, _)| port_pairs_overlap(**p, media.port))
                {
                    return Err(Aes67BindError::BindPortPairConflict {
                        existing_port,
                        requested_port: media.port,
                    });
                }
                if let Some(conflict) = staged.iter().find(|s: &&BoundMulticastStream| {
                    port_pairs_overlap(s.endpoint.rtp_port, media.port)
                }) {
                    return Err(Aes67BindError::BindPortPairConflict {
                        existing_port: conflict.endpoint.rtp_port,
                        requested_port: media.port,
                    });
                }
            }
            let pt = *media
                .payload_types
                .first()
                .ok_or(Aes67BindError::SdpMissingField {
                    field: "m=audio fmt",
                })?;
            let rtpmap = media
                .rtpmap
                .get(&pt)
                .ok_or(Aes67BindError::SdpMissingRtpmap { payload_type: pt })?;
            let ptime_us = match media.ptime_us {
                Some(v) => v,
                None => 1000,
            };
            let ttl = match conn.ttl {
                Some(v) => v,
                None => 32,
            };
            let metrics = compute_bandwidth_metrics(
                rtpmap.encoding,
                rtpmap.sample_rate_hz,
                rtpmap.channels,
                ptime_us,
            )?;
            let ptp_domain = media
                .ts_refclk
                .as_ref()
                .or(session.ts_refclk.as_ref())
                .and_then(|c| c.domain);
            staged.push(BoundMulticastStream {
                endpoint,
                rtcp_port: media.rtcp_port,
                ttl,
                session_key: session_key.clone(),
                session_name: session.session_name.clone(),
                origin_ip,
                msg_id_hash,
                encoding: rtpmap.encoding,
                sample_rate_hz: rtpmap.sample_rate_hz,
                channels: rtpmap.channels,
                ptime_us,
                payload_type: pt,
                ptp_domain,
                metrics,
            });
        }

        let mut bound_keys = Vec::with_capacity(staged.len());
        self.active_sessions.insert(session_key);
        for stream in staged {
            let key = stream.endpoint;
            if self.policy.exclusive_local_ports {
                self.local_ports.insert(key.rtp_port, key);
            }
            self.streams.insert(key, stream);
            bound_keys.push(key);
        }
        Ok(bound_keys)
    }

    pub fn unbind_by_sap_identity(
        &mut self,
        origin_ip: IpAddr,
        msg_id_hash: u16,
    ) -> Result<usize, Aes67BindError> {
        let targets: Vec<StreamEndpointKey> = self
            .streams
            .iter()
            .filter(|(_, s)| s.origin_ip == origin_ip && s.msg_id_hash == msg_id_hash)
            .map(|(k, _)| *k)
            .collect();
        if targets.is_empty() {
            return Err(Aes67BindError::BindStreamNotFound {
                origin_ip,
                msg_id_hash,
            });
        }
        for key in &targets {
            if let Some(removed) = self.streams.remove(key) {
                self.local_ports.remove(&key.rtp_port);
                let still_used = self
                    .streams
                    .values()
                    .any(|s| s.session_key == removed.session_key);
                if !still_used {
                    self.active_sessions.remove(&removed.session_key);
                }
            }
        }
        Ok(targets.len())
    }

    pub fn get(&self, endpoint: &StreamEndpointKey) -> Option<&BoundMulticastStream> {
        self.streams.get(endpoint)
    }

    pub fn snapshot(&self) -> BindTableSnapshot {
        let total_payload_bitrate_bps = self.streams.values().fold(0u64, |acc, s| {
            acc.saturating_add(s.metrics.payload_bitrate_bps)
        });
        BindTableSnapshot {
            stream_count: self.streams.len(),
            active_session_count: self.active_sessions.len(),
            total_payload_bitrate_bps,
            endpoints: self.streams.keys().copied().collect(),
        }
    }
}

pub fn parse_sap_packet(bytes: &[u8]) -> Result<SapPacket, Aes67BindError> {
    if bytes.len() < 4 {
        return Err(Aes67BindError::SapPacketTooShort {
            actual: bytes.len(),
            expected: 4,
        });
    }
    let flags = bytes[0];
    let version = (flags >> 5) & 0x07;
    if version != SAP_VERSION_ONE {
        return Err(Aes67BindError::SapUnsupportedVersion { version });
    }
    let is_ipv6 = (flags & 0x10) != 0;
    let reserved = (flags & 0x08) != 0;
    if reserved {
        return Err(Aes67BindError::SapReservedBitSet);
    }
    let is_deletion = (flags & 0x04) != 0;
    let is_encrypted = (flags & 0x02) != 0;
    if is_encrypted {
        return Err(Aes67BindError::SapEncryptedUnsupported);
    }
    let is_compressed = (flags & 0x01) != 0;
    if is_compressed {
        return Err(Aes67BindError::SapCompressedUnsupported);
    }

    let auth_len_words = bytes[1];
    let msg_id_hash = u16::from_be_bytes([bytes[2], bytes[3]]);
    let origin_len = if is_ipv6 { 16 } else { 4 };
    let auth_len_bytes = usize::from(auth_len_words).saturating_mul(4);
    let header_end = 4usize
        .saturating_add(origin_len)
        .saturating_add(auth_len_bytes);
    if bytes.len() < header_end {
        return Err(Aes67BindError::SapPacketTooShort {
            actual: bytes.len(),
            expected: header_end,
        });
    }

    let origin_ip = if is_ipv6 {
        let mut octets = [0u8; 16];
        octets.copy_from_slice(&bytes[4..20]);
        IpAddr::V6(Ipv6Addr::from(octets))
    } else {
        IpAddr::V4(Ipv4Addr::new(bytes[4], bytes[5], bytes[6], bytes[7]))
    };

    let mut payload = &bytes[header_end..];
    if !payload.is_empty() && !payload.starts_with(b"v=") {
        if let Some(nul_pos) = payload.iter().position(|b| *b == 0) {
            let mime = core::str::from_utf8(&payload[..nul_pos])
                .map_err(|_| Aes67BindError::SapInvalidSdpEncoding)?;
            if mime != SAP_MIME_SDP {
                return Err(Aes67BindError::SapInvalidPayloadType {
                    value: mime.to_string(),
                });
            }
            payload = &payload[nul_pos + 1..];
        } else {
            return Err(Aes67BindError::SapInvalidPayloadType {
                value: String::from_utf8_lossy(payload).into_owned(),
            });
        }
    }

    let sdp_text = core::str::from_utf8(payload)
        .map_err(|_| Aes67BindError::SapInvalidSdpEncoding)?
        .to_string();

    Ok(SapPacket {
        header: SapPacketHeader {
            version,
            message_type: if is_deletion {
                SapMessageType::Deletion
            } else {
                SapMessageType::Announcement
            },
            msg_id_hash,
            origin_ip,
            auth_data_words: auth_len_words,
        },
        sdp_text,
    })
}

pub fn build_sap_packet(
    header: &SapPacketHeader,
    sdp_text: &str,
) -> Result<Vec<u8>, Aes67BindError> {
    if header.version != SAP_VERSION_ONE {
        return Err(Aes67BindError::SapUnsupportedVersion {
            version: header.version,
        });
    }
    let mut flags = SAP_VERSION_ONE << 5;
    if matches!(header.origin_ip, IpAddr::V6(_)) {
        flags |= 0x10;
    }
    if header.message_type == SapMessageType::Deletion {
        flags |= 0x04;
    }
    let auth_bytes = usize::from(header.auth_data_words).saturating_mul(4);
    let mut out = Vec::with_capacity(4 + 16 + auth_bytes + SAP_MIME_SDP.len() + 1 + sdp_text.len());
    out.push(flags);
    out.push(header.auth_data_words);
    out.extend_from_slice(&header.msg_id_hash.to_be_bytes());
    match header.origin_ip {
        IpAddr::V4(v4) => out.extend_from_slice(&v4.octets()),
        IpAddr::V6(v6) => out.extend_from_slice(&v6.octets()),
    }
    if auth_bytes > 0 {
        out.resize(out.len().saturating_add(auth_bytes), 0);
    }
    if !sdp_text.is_empty() {
        out.extend_from_slice(SAP_MIME_SDP.as_bytes());
        out.push(0);
        out.extend_from_slice(sdp_text.as_bytes());
    }
    Ok(out)
}

pub fn is_aes67_recommended_multicast(addr: Ipv4Addr) -> bool {
    let o = addr.octets();
    o[0] == 239 && o[1] == 69
}

pub fn port_pairs_overlap(a_rtp: u16, b_rtp: u16) -> bool {
    let a_rtcp = a_rtp.saturating_add(1);
    let b_rtcp = b_rtp.saturating_add(1);
    a_rtp <= b_rtcp && b_rtp <= a_rtcp
}

pub fn compute_bandwidth_metrics(
    encoding: Aes67Encoding,
    sample_rate_hz: u32,
    channels: u16,
    ptime_us: u32,
) -> Result<StreamBandwidthMetrics, Aes67BindError> {
    if ptime_us == 0 {
        return Err(Aes67BindError::SdpInvalidPtime {
            value: "0".to_string(),
        });
    }
    let samples_num = u64::from(sample_rate_hz)
        .checked_mul(u64::from(ptime_us))
        .ok_or(Aes67BindError::BindNumericOverflow)?;
    let samples_per_packet = u32::try_from((samples_num + 500_000) / 1_000_000)
        .map_err(|_| Aes67BindError::BindNumericOverflow)?;
    if samples_per_packet == 0 {
        return Err(Aes67BindError::SdpInvalidPtime {
            value: format!("{ptime_us}us"),
        });
    }
    let payload_bytes_per_packet = samples_per_packet
        .checked_mul(u32::from(channels))
        .and_then(|v| v.checked_mul(encoding.bytes_per_sample()))
        .ok_or(Aes67BindError::BindNumericOverflow)?;
    let packets_per_second = 1_000_000u32
        .checked_div(ptime_us)
        .ok_or(Aes67BindError::BindNumericOverflow)?;
    let payload_bitrate_bps = u64::from(sample_rate_hz)
        .checked_mul(u64::from(channels))
        .and_then(|v| v.checked_mul(u64::from(encoding.bits_per_sample())))
        .ok_or(Aes67BindError::BindNumericOverflow)?;
    Ok(StreamBandwidthMetrics {
        samples_per_packet,
        payload_bytes_per_packet,
        packets_per_second,
        payload_bitrate_bps,
    })
}

impl SdpSession {
    pub fn parse(text: &str) -> Result<Self, Aes67BindError> {
        let mut version: Option<u8> = None;
        let mut origin: Option<SdpOrigin> = None;
        let mut session_name: Option<String> = None;
        let mut session_connection: Option<SdpConnection> = None;
        let mut timing: Option<(u64, u64)> = None;
        let mut session_refclk: Option<PtpRefClk> = None;
        let mut session_mediaclk: Option<u64> = None;
        let mut audio_media: Vec<SdpAudioMedia> = Vec::new();
        let mut current_media: Option<SdpAudioMedia> = None;

        for raw_line in text.lines() {
            let line = raw_line.trim_end_matches('\r').trim();
            if line.is_empty() {
                continue;
            }
            if line.len() < 2 || !line.as_bytes()[1].eq(&b'=') {
                continue;
            }
            let key = line.as_bytes()[0];
            let value = line[2..].trim();
            match key {
                b'v' => {
                    let parsed =
                        value
                            .parse::<u8>()
                            .map_err(|_| Aes67BindError::SdpInvalidVersion {
                                value: value.to_string(),
                            })?;
                    if parsed != 0 {
                        return Err(Aes67BindError::SdpInvalidVersion {
                            value: value.to_string(),
                        });
                    }
                    version = Some(parsed);
                }
                b'o' => {
                    origin = Some(parse_origin(value)?);
                }
                b's' => {
                    if value.is_empty() {
                        return Err(Aes67BindError::SdpEmptySessionName);
                    }
                    if value.len() > MAX_STREAM_NAME_LEN {
                        return Err(Aes67BindError::SdpSessionNameTooLong {
                            len: value.len(),
                            max: MAX_STREAM_NAME_LEN,
                        });
                    }
                    session_name = Some(value.to_string());
                }
                b'c' => {
                    let conn = parse_connection(value)?;
                    if let Some(media) = current_media.as_mut() {
                        media.connection = Some(conn);
                    } else {
                        session_connection = Some(conn);
                    }
                }
                b't' => {
                    timing = Some(parse_timing(value)?);
                }
                b'm' => {
                    if let Some(finished) = current_media.take() {
                        audio_media.push(finished);
                    }
                    current_media = Some(parse_audio_media(value)?);
                }
                b'a' => {
                    if let Some(media) = current_media.as_mut() {
                        apply_media_attribute(media, value)?;
                    } else {
                        apply_session_attribute(&mut session_refclk, &mut session_mediaclk, value)?;
                    }
                }
                _ => {}
            }
        }

        if let Some(finished) = current_media.take() {
            audio_media.push(finished);
        }

        let version = version.ok_or(Aes67BindError::SdpMissingField { field: "v=" })?;
        let origin = origin.ok_or(Aes67BindError::SdpMissingField { field: "o=" })?;
        let session_name = session_name.ok_or(Aes67BindError::SdpMissingField { field: "s=" })?;
        let (timing_start, timing_stop) =
            timing.ok_or(Aes67BindError::SdpMissingField { field: "t=" })?;
        if audio_media.is_empty() {
            return Err(Aes67BindError::SdpMissingAudioMedia);
        }

        Ok(Self {
            version,
            origin,
            session_name,
            connection: session_connection,
            timing_start,
            timing_stop,
            ts_refclk: session_refclk,
            mediaclk_direct: session_mediaclk,
            audio_media,
        })
    }

    pub fn validate_aes67(&self, policy: &Aes67BindPolicy) -> Result<(), Aes67BindError> {
        if self.session_name.trim().is_empty() {
            return Err(Aes67BindError::SdpEmptySessionName);
        }
        if self.audio_media.is_empty() {
            return Err(Aes67BindError::SdpMissingAudioMedia);
        }
        for media in &self.audio_media {
            let conn = media
                .connection
                .as_ref()
                .or(self.connection.as_ref())
                .ok_or(Aes67BindError::SdpMissingField { field: "c=" })?;
            match conn.address {
                IpAddr::V4(v4) => {
                    if !v4.is_multicast() {
                        return Err(Aes67BindError::SdpNonMulticastAddress {
                            addr: v4.to_string(),
                        });
                    }
                    if policy.require_aes67_range && !is_aes67_recommended_multicast(v4) {
                        return Err(Aes67BindError::SdpOutsideAes67Range {
                            addr: v4.to_string(),
                        });
                    }
                }
                IpAddr::V6(v6) => {
                    if !v6.is_multicast() {
                        return Err(Aes67BindError::SdpNonMulticastAddress {
                            addr: v6.to_string(),
                        });
                    }
                }
            }

            if media.port == 0 || media.port > MAX_EVEN_RTP_PORT {
                return Err(Aes67BindError::SdpPortOutOfRange { port: media.port });
            }
            if media.port % 2 != 0 {
                return Err(Aes67BindError::SdpOddRtpPort { port: media.port });
            }

            if policy.require_ptp_refclk && media.ts_refclk.is_none() && self.ts_refclk.is_none() {
                return Err(Aes67BindError::SdpMissingRefclk);
            }
            if policy.require_ptime && media.ptime_us.is_none() {
                return Err(Aes67BindError::SdpMissingPtime);
            }

            for &pt in &media.payload_types {
                if !(AES67_MIN_DYNAMIC_PT..=AES67_MAX_DYNAMIC_PT).contains(&pt) {
                    return Err(Aes67BindError::SdpUnsupportedPayloadType { payload_type: pt });
                }
                let rtpmap = media
                    .rtpmap
                    .get(&pt)
                    .ok_or(Aes67BindError::SdpMissingRtpmap { payload_type: pt })?;
                if let (Some(framecount), Some(ptime_us)) = (media.framecount, media.ptime_us) {
                    let expected = compute_bandwidth_metrics(
                        rtpmap.encoding,
                        rtpmap.sample_rate_hz,
                        rtpmap.channels,
                        ptime_us,
                    )?
                    .samples_per_packet;
                    if framecount != expected {
                        return Err(Aes67BindError::SdpFramecountMismatch {
                            expected,
                            actual: framecount,
                        });
                    }
                }
            }
        }
        Ok(())
    }
}

fn make_session_key(session: &SdpSession) -> String {
    format!(
        "{}:{}",
        session.origin.session_id, session.origin.unicast_address
    )
}

fn parse_origin(value: &str) -> Result<SdpOrigin, Aes67BindError> {
    let parts: Vec<&str> = value.split_whitespace().collect();
    if parts.len() != 6 {
        return Err(Aes67BindError::SdpInvalidOrigin {
            line: value.to_string(),
        });
    }
    Ok(SdpOrigin {
        username: parts[0].to_string(),
        session_id: parts[1].to_string(),
        session_version: parts[2].to_string(),
        nettype: parts[3].to_string(),
        addrtype: parts[4].to_string(),
        unicast_address: parts[5].to_string(),
    })
}

fn parse_connection(value: &str) -> Result<SdpConnection, Aes67BindError> {
    let parts: Vec<&str> = value.split_whitespace().collect();
    if parts.len() != 3 {
        return Err(Aes67BindError::SdpInvalidConnection {
            line: value.to_string(),
        });
    }
    let mut addr_parts = parts[2].split('/');
    let raw_addr = addr_parts
        .next()
        .ok_or(Aes67BindError::SdpInvalidConnection {
            line: value.to_string(),
        })?;
    let ttl = match addr_parts.next() {
        Some(raw_ttl) => {
            let parsed = raw_ttl
                .parse::<u8>()
                .map_err(|_| Aes67BindError::SdpInvalidTtl {
                    value: raw_ttl.to_string(),
                })?;
            if parsed == 0 {
                return Err(Aes67BindError::SdpInvalidTtl {
                    value: raw_ttl.to_string(),
                });
            }
            Some(parsed)
        }
        None => None,
    };
    let address_count = match addr_parts.next() {
        Some(raw_count) => {
            let parsed =
                raw_count
                    .parse::<u16>()
                    .map_err(|_| Aes67BindError::SdpInvalidAddressCount {
                        value: raw_count.to_string(),
                    })?;
            if parsed == 0 {
                return Err(Aes67BindError::SdpInvalidAddressCount {
                    value: raw_count.to_string(),
                });
            }
            parsed
        }
        None => 1,
    };
    let address = raw_addr
        .parse::<IpAddr>()
        .map_err(|_| Aes67BindError::SdpInvalidConnection {
            line: value.to_string(),
        })?;
    Ok(SdpConnection {
        nettype: parts[0].to_string(),
        addrtype: parts[1].to_string(),
        address,
        ttl,
        address_count,
    })
}

fn parse_timing(value: &str) -> Result<(u64, u64), Aes67BindError> {
    let parts: Vec<&str> = value.split_whitespace().collect();
    if parts.len() != 2 {
        return Err(Aes67BindError::SdpMissingField { field: "t=" });
    }
    let start = parts[0]
        .parse::<u64>()
        .map_err(|_| Aes67BindError::SdpMissingField { field: "t=" })?;
    let stop = parts[1]
        .parse::<u64>()
        .map_err(|_| Aes67BindError::SdpMissingField { field: "t=" })?;
    Ok((start, stop))
}

fn parse_audio_media(value: &str) -> Result<SdpAudioMedia, Aes67BindError> {
    let parts: Vec<&str> = value.split_whitespace().collect();
    if parts.len() < 4 || parts[0] != "audio" {
        return Err(Aes67BindError::SdpInvalidMediaLine {
            line: value.to_string(),
        });
    }
    let port = parts[1]
        .parse::<u16>()
        .map_err(|_| Aes67BindError::SdpInvalidPort {
            value: parts[1].to_string(),
        })?;
    if port == 0 || port > MAX_EVEN_RTP_PORT {
        return Err(Aes67BindError::SdpPortOutOfRange { port });
    }
    if port % 2 != 0 {
        return Err(Aes67BindError::SdpOddRtpPort { port });
    }
    let transport = parts[2].to_string();
    if transport != "RTP/AVP" {
        return Err(Aes67BindError::SdpInvalidTransport { value: transport });
    }
    let mut payload_types = Vec::new();
    for raw_pt in &parts[3..] {
        let pt = raw_pt
            .parse::<u8>()
            .map_err(|_| Aes67BindError::SdpInvalidPayloadType {
                value: (*raw_pt).to_string(),
            })?;
        payload_types.push(pt);
    }
    Ok(SdpAudioMedia {
        port,
        rtcp_port: port.saturating_add(1),
        transport,
        payload_types,
        connection: None,
        rtpmap: BTreeMap::new(),
        ptime_us: None,
        framecount: None,
        ts_refclk: None,
        mediaclk_direct: None,
    })
}

fn apply_session_attribute(
    refclk: &mut Option<PtpRefClk>,
    mediaclk: &mut Option<u64>,
    attr: &str,
) -> Result<(), Aes67BindError> {
    if let Some(rest) = attr.strip_prefix("ts-refclk:") {
        *refclk = Some(parse_refclk(rest)?);
    } else if let Some(rest) = attr.strip_prefix("mediaclk:") {
        *mediaclk = Some(parse_mediaclk_direct(rest)?);
    }
    Ok(())
}

fn apply_media_attribute(media: &mut SdpAudioMedia, attr: &str) -> Result<(), Aes67BindError> {
    if let Some(rest) = attr.strip_prefix("rtpmap:") {
        let parsed = parse_rtpmap(rest)?;
        media.rtpmap.insert(parsed.payload_type, parsed);
    } else if let Some(rest) = attr.strip_prefix("ptime:") {
        media.ptime_us = Some(parse_ptime_us(rest)?);
    } else if let Some(rest) = attr.strip_prefix("framecount:") {
        let count =
            rest.trim()
                .parse::<u32>()
                .map_err(|_| Aes67BindError::SdpInvalidFramecount {
                    value: rest.to_string(),
                })?;
        if count == 0 {
            return Err(Aes67BindError::SdpInvalidFramecount {
                value: rest.to_string(),
            });
        }
        media.framecount = Some(count);
    } else if let Some(rest) = attr.strip_prefix("ts-refclk:") {
        media.ts_refclk = Some(parse_refclk(rest)?);
    } else if let Some(rest) = attr.strip_prefix("mediaclk:") {
        media.mediaclk_direct = Some(parse_mediaclk_direct(rest)?);
    }
    Ok(())
}

fn parse_rtpmap(value: &str) -> Result<SdpRtpMap, Aes67BindError> {
    let mut parts = value.split_whitespace();
    let raw_pt = parts.next().ok_or(Aes67BindError::SdpInvalidRtpmap {
        value: value.to_string(),
    })?;
    let spec = parts.next().ok_or(Aes67BindError::SdpInvalidRtpmap {
        value: value.to_string(),
    })?;
    let payload_type = raw_pt
        .parse::<u8>()
        .map_err(|_| Aes67BindError::SdpInvalidPayloadType {
            value: raw_pt.to_string(),
        })?;
    let fields: Vec<&str> = spec.split('/').collect();
    if fields.len() < 2 || fields.len() > 3 {
        return Err(Aes67BindError::SdpInvalidRtpmap {
            value: value.to_string(),
        });
    }
    let encoding = match fields[0] {
        "L16" => Aes67Encoding::L16,
        "L24" => Aes67Encoding::L24,
        other => {
            return Err(Aes67BindError::SdpUnsupportedEncoding {
                encoding: other.to_string(),
            });
        }
    };
    let sample_rate_hz =
        fields[1]
            .parse::<u32>()
            .map_err(|_| Aes67BindError::SdpInvalidRtpmap {
                value: value.to_string(),
            })?;
    if !matches!(sample_rate_hz, AES67_MIN_RATE | 48000 | AES67_MAX_RATE) {
        return Err(Aes67BindError::SdpUnsupportedSampleRate {
            rate_hz: sample_rate_hz,
        });
    }
    let channels = match fields.get(2) {
        Some(raw_ch) => raw_ch
            .parse::<u16>()
            .map_err(|_| Aes67BindError::SdpInvalidRtpmap {
                value: value.to_string(),
            })?,
        None => 1,
    };
    if channels == 0 || channels > AES67_MAX_CHANNELS {
        return Err(Aes67BindError::SdpInvalidChannelCount { channels });
    }
    Ok(SdpRtpMap {
        payload_type,
        encoding,
        sample_rate_hz,
        channels,
    })
}

fn parse_ptime_us(raw: &str) -> Result<u32, Aes67BindError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(Aes67BindError::SdpInvalidPtime {
            value: raw.to_string(),
        });
    }
    let mut parts = trimmed.split('.');
    let int_part = parts.next().ok_or(Aes67BindError::SdpInvalidPtime {
        value: raw.to_string(),
    })?;
    let frac_part = parts.next();
    if parts.next().is_some() {
        return Err(Aes67BindError::SdpInvalidPtime {
            value: raw.to_string(),
        });
    }
    let ms = int_part
        .parse::<u32>()
        .map_err(|_| Aes67BindError::SdpInvalidPtime {
            value: raw.to_string(),
        })?;
    let frac_us = match frac_part {
        Some(f) if !f.is_empty() && f.len() <= 3 => {
            let mut buf = f.to_string();
            while buf.len() < 3 {
                buf.push('0');
            }
            buf.parse::<u32>()
                .map_err(|_| Aes67BindError::SdpInvalidPtime {
                    value: raw.to_string(),
                })?
        }
        Some(_) => {
            return Err(Aes67BindError::SdpInvalidPtime {
                value: raw.to_string(),
            });
        }
        None => 0,
    };
    let total_us = ms
        .checked_mul(1000)
        .and_then(|v| v.checked_add(frac_us))
        .ok_or(Aes67BindError::SdpInvalidPtime {
            value: raw.to_string(),
        })?;
    if total_us == 0 {
        return Err(Aes67BindError::SdpInvalidPtime {
            value: raw.to_string(),
        });
    }
    Ok(total_us)
}

fn parse_refclk(raw: &str) -> Result<PtpRefClk, Aes67BindError> {
    let trimmed = raw.trim();
    let rest = trimmed
        .strip_prefix("ptp=")
        .ok_or(Aes67BindError::SdpInvalidRefclk {
            value: trimmed.to_string(),
        })?;
    let fields: Vec<&str> = rest.split(':').collect();
    if fields.len() < 2 || fields.len() > 3 || fields[0].is_empty() || fields[1].is_empty() {
        return Err(Aes67BindError::SdpInvalidRefclk {
            value: trimmed.to_string(),
        });
    }
    let domain = match fields.get(2) {
        Some(raw_domain) => {
            let parsed =
                raw_domain
                    .parse::<u32>()
                    .map_err(|_| Aes67BindError::SdpInvalidRefclk {
                        value: trimmed.to_string(),
                    })?;
            if parsed > u32::from(AES67_MAX_PTP_DOMAIN) {
                return Err(Aes67BindError::SdpInvalidPtpDomain { domain: parsed });
            }
            Some(parsed as u8)
        }
        None => None,
    };
    Ok(PtpRefClk {
        version: fields[0].to_string(),
        clock_id: fields[1].to_string(),
        domain,
    })
}

fn parse_mediaclk_direct(raw: &str) -> Result<u64, Aes67BindError> {
    let trimmed = raw.trim();
    let rest = trimmed
        .strip_prefix("direct=")
        .ok_or(Aes67BindError::SdpInvalidMediaclk {
            value: trimmed.to_string(),
        })?;
    let num_str = match rest.split_whitespace().next() {
        Some(first) => first,
        None => rest,
    };
    num_str
        .parse::<u64>()
        .map_err(|_| Aes67BindError::SdpInvalidMediaclk {
            value: trimmed.to_string(),
        })
}

#[cfg(test)]
mod tests;

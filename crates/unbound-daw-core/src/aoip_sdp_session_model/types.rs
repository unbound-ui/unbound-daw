use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const AOIP_SDP_SCHEMA_VERSION: u32 = 1;
pub const AES67_DEFAULT_MULTICAST_PREFIX: [u8; 2] = [239, 69];
pub const AES67_DEFAULT_RTP_PORT: u16 = 5004;
pub const MAX_CHANNELS_PER_STREAM: u8 = 64;
pub const MAX_STREAMS_IN_REGISTRY: usize = 512;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct StreamId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum AoipProtocolProfile {
    Aes67,
    SmpteSt2110_30,
    DanteAes67Compat,
    Ravenna,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PcmEncoding {
    L16,
    L24,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct MulticastEndpoint {
    pub ipv4: [u8; 4],
    pub udp_port: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DualLegTransport {
    pub primary: MulticastEndpoint,
    pub secondary: Option<MulticastEndpoint>,
    pub redundancy_st2022_7: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PtpClockRef {
    pub domain: u8,
    pub grandmaster_id_hex: String,
    pub ts_refclk_media_offset: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SdpAudioStream {
    pub id: StreamId,
    pub session_name: String,
    pub origin_user: String,
    pub origin_session_id: u64,
    pub origin_session_version: u64,
    pub origin_unicast_ipv4: [u8; 4],
    pub profile: AoipProtocolProfile,
    pub encoding: PcmEncoding,
    pub sample_rate_hz: u32,
    pub channels: u8,
    pub payload_type: u8,
    pub ptime_micros: u32,
    pub transport: DualLegTransport,
    pub clock_ref: PtpClockRef,
    pub channel_labels: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EndpointConflict {
    pub existing_stream: StreamId,
    pub conflicting_endpoint: MulticastEndpoint,
    pub existing_session_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SdpSessionRegistry {
    pub schema_version: u32,
    pub streams: BTreeMap<StreamId, SdpAudioStream>,
}

#[derive(Debug, Clone, Error, PartialEq, Eq)]
pub enum AoipSdpError {
    #[error("采样率不受 AES67 支持: {0} Hz")]
    UnsupportedSampleRate(u32),
    #[error("通道数超出范围 (1..={MAX_CHANNELS_PER_STREAM}): {0}")]
    InvalidChannelCount(u8),
    #[error("RTP 动态载荷类型超出范围 (96..=127): {0}")]
    InvalidPayloadType(u8),
    #[error("分组时间 ptime 非法 (微秒): {0}")]
    InvalidPtimeMicros(u32),
    #[error("非合法 IPv4 多播地址 (224.0.0.0..=239.255.255.255): {0:?}")]
    InvalidMulticastAddress([u8; 4]),
    #[error("SDP 语法解析失败（第 {line} 行）: {reason}")]
    ParseFailed { line: usize, reason: String },
    #[error("多播端点冲突")]
    MulticastConflict(EndpointConflict),
    #[error("流注册表已达上限 {MAX_STREAMS_IN_REGISTRY}")]
    RegistryLimitExceeded,
    #[error("目标流不存在: {0:?}")]
    UnknownStream(StreamId),
    #[error("PTP 时钟域超出范围 (0..=127): {0}")]
    InvalidPtpDomain(u8),
}

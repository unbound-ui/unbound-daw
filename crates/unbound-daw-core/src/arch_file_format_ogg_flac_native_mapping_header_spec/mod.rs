use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const OGG_CAPTURE_PATTERN: &[u8; 4] = b"OggS";
const OGG_VERSION_ZERO: u8 = 0;
const OGG_HEADER_BASE_LEN: usize = 27;
const OGG_FLAG_CONTINUED: u8 = 0x01;
const OGG_FLAG_BOS: u8 = 0x02;
const OGG_FLAG_EOS: u8 = 0x04;
const OGG_CRC_POLY: u32 = 0x04C1_1DB7;
const OGG_FLAC_PACKET_TYPE: u8 = 0x7F;
const OGG_FLAC_SIGNATURE: &[u8; 4] = b"FLAC";
const NATIVE_FLAC_MARKER: &[u8; 4] = b"fLaC";
const OGG_FLAC_MAJOR_VERSION: u8 = 1;
const OGG_FLAC_MINOR_VERSION: u8 = 0;
const STREAMINFO_PAYLOAD_LEN: usize = 34;
const METADATA_HEADER_LEN: usize = 4;
const IDENTIFICATION_PACKET_MIN_LEN: usize =
    1 + 4 + 1 + 1 + 2 + 4 + METADATA_HEADER_LEN + STREAMINFO_PAYLOAD_LEN;
const MAX_OGG_SEGMENTS: usize = 255;
const MAX_U24: u32 = 0x00FF_FFFF;
const MAX_SAMPLE_RATE_HZ: u32 = 655_350;
const MIN_FLAC_BLOCK_SIZE: u16 = 16;
const GRANULE_NO_FINISH: u64 = u64::MAX;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OggFlacSpecError {
    PacketTooShort {
        actual: usize,
        minimum: usize,
    },
    InvalidPacketType {
        found: u8,
    },
    InvalidOggFlacSignature,
    UnsupportedMappingVersion {
        major: u8,
        minor: u8,
    },
    InvalidNativeFlacMarker,
    InvalidFirstMetadataBlockType {
        found: u8,
    },
    InvalidStreamInfoLength {
        found: usize,
    },
    InvalidBlockSizeRange {
        min_size: u16,
        max_size: u16,
    },
    InvalidFrameSizeRange {
        min_size: u32,
        max_size: u32,
    },
    InvalidSampleRate {
        rate_hz: u32,
    },
    InvalidChannelCount {
        channels: u8,
    },
    InvalidBitsPerSample {
        bits: u8,
    },
    MetadataLengthOverflow {
        length: u32,
    },
    MetadataBoundaryMismatch {
        declared: usize,
        actual: usize,
    },
    StrayMetadataAfterLast,
    HeaderPacketCountMismatch {
        declared: u16,
        observed: u16,
    },
    HeaderPacketNotStarted,
    OggCapturePatternMissing,
    UnsupportedOggVersion {
        version: u8,
    },
    InvalidOggHeaderFlags {
        flags: u8,
    },
    OggPageTruncated {
        actual: usize,
        required: usize,
    },
    OggCrcMismatch {
        stored: u32,
        computed: u32,
    },
    TooManySegments {
        count: usize,
    },
    PacketExceedsLimit {
        actual: usize,
        limit: usize,
    },
    StrayContinuedPacket {
        serial: u32,
        sequence: u32,
    },
    OrphanContinuation {
        serial: u32,
        sequence: u32,
    },
    MissingBosPage {
        serial: u32,
    },
    SequenceGap {
        serial: u32,
        want: u32,
        got: u32,
    },
    StrayPageAfterEos {
        serial: u32,
        sequence: u32,
    },
    GranulePositionRegression {
        serial: u32,
        previous: u64,
        current: u64,
    },
    EmptyAudioPacket {
        serial: u32,
    },
    EncodeBufferOverflow,
}

impl fmt::Display for OggFlacSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PacketTooShort { actual, minimum } => {
                write!(
                    f,
                    "数据包长度不足：实际 {actual} 字节，至少需要 {minimum} 字节"
                )
            }
            Self::InvalidPacketType { found } => {
                write!(f, "无效的 Ogg FLAC 映射包类型标识：0x{found:02X}")
            }
            Self::InvalidOggFlacSignature => {
                write!(f, "缺少有效的 Ogg FLAC 映射签名 FLAC")
            }
            Self::UnsupportedMappingVersion { major, minor } => {
                write!(f, "不支持的 Ogg FLAC 映射版本：{major}.{minor}，仅支持 1.0")
            }
            Self::InvalidNativeFlacMarker => {
                write!(f, "缺少原生 FLAC 流标识 fLaC")
            }
            Self::InvalidFirstMetadataBlockType { found } => {
                write!(
                    f,
                    "首个元数据块必须为 STREAMINFO（类型 0），实际收到类型 {found}"
                )
            }
            Self::InvalidStreamInfoLength { found } => {
                write!(
                    f,
                    "STREAMINFO 载荷长度非法：实际 {found} 字节，必须为 34 字节"
                )
            }
            Self::InvalidBlockSizeRange { min_size, max_size } => {
                write!(f, "FLAC 块大小范围非法：最小 {min_size}，最大 {max_size}")
            }
            Self::InvalidFrameSizeRange { min_size, max_size } => {
                write!(f, "FLAC 帧大小范围非法：最小 {min_size}，最大 {max_size}")
            }
            Self::InvalidSampleRate { rate_hz } => {
                write!(f, "FLAC 采样率非法：{rate_hz} Hz，有效范围为 1..=655350")
            }
            Self::InvalidChannelCount { channels } => {
                write!(f, "FLAC 声道数非法：{channels}，有效范围为 1..=8")
            }
            Self::InvalidBitsPerSample { bits } => {
                write!(f, "FLAC 位深非法：{bits} 位，有效范围为 4..=32")
            }
            Self::MetadataLengthOverflow { length } => {
                write!(f, "元数据块长度超出 24 位上限：{length}")
            }
            Self::MetadataBoundaryMismatch { declared, actual } => {
                write!(
                    f,
                    "元数据块边界不对齐：声明 {declared} 字节，实际 {actual} 字节"
                )
            }
            Self::StrayMetadataAfterLast => {
                write!(f, "元数据结束标志置位后仍出现额外元数据头包")
            }
            Self::HeaderPacketCountMismatch { declared, observed } => {
                write!(
                    f,
                    "后续头包数量不匹配：映射头声明 {declared} 个，实际观测 {observed} 个"
                )
            }
            Self::HeaderPacketNotStarted => {
                write!(f, "逻辑流尚未解析 Ogg FLAC 1.0 标识头包")
            }
            Self::OggCapturePatternMissing => {
                write!(f, "未找到 Ogg 页面同步捕获标识 OggS")
            }
            Self::UnsupportedOggVersion { version } => {
                write!(f, "不支持的 Ogg 页面版本：{version}，仅支持版本 0")
            }
            Self::InvalidOggHeaderFlags { flags } => {
                write!(f, "Ogg 页面头标志位包含未定义位：0x{flags:02X}")
            }
            Self::OggPageTruncated { actual, required } => {
                write!(
                    f,
                    "Ogg 页面数据截断：实际 {actual} 字节，需要 {required} 字节"
                )
            }
            Self::OggCrcMismatch { stored, computed } => {
                write!(
                    f,
                    "Ogg 页面 CRC-32 校验失败：记录值 0x{stored:08X}，计算值 0x{computed:08X}"
                )
            }
            Self::TooManySegments { count } => {
                write!(f, "Ogg 页面分段数超出上限：实际 {count}，上限为 255")
            }
            Self::PacketExceedsLimit { actual, limit } => {
                write!(f, "重组数据包超出最大限制：{actual} 字节 > {limit} 字节")
            }
            Self::StrayContinuedPacket { serial, sequence } => {
                write!(f, "逻辑流 {serial} 页面 {sequence} 意外标记为续接包")
            }
            Self::OrphanContinuation { serial, sequence } => {
                write!(
                    f,
                    "逻辑流 {serial} 页面 {sequence} 缺少跨页续接标志导致前包悬空"
                )
            }
            Self::MissingBosPage { serial } => {
                write!(f, "逻辑流 {serial} 缺少起始页标志 BOS")
            }
            Self::SequenceGap { serial, want, got } => {
                write!(f, "逻辑流 {serial} 页序号不连续：期望 {want}，实际 {got}")
            }
            Self::StrayPageAfterEos { serial, sequence } => {
                write!(f, "逻辑流 {serial} 在结束页 EOS 之后仍出现页面 {sequence}")
            }
            Self::GranulePositionRegression {
                serial,
                previous,
                current,
            } => {
                write!(
                    f,
                    "逻辑流 {serial} 粒位置回退：先前 {previous}，当前 {current}"
                )
            }
            Self::EmptyAudioPacket { serial } => {
                write!(f, "逻辑流 {serial} 出现空音频数据包")
            }
            Self::EncodeBufferOverflow => {
                write!(f, "编码缓冲区长度超出协议表示范围")
            }
        }
    }
}

impl Error for OggFlacSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MetadataBlockType {
    StreamInfo,
    Padding,
    Application,
    SeekTable,
    VorbisComment,
    CueSheet,
    Picture,
    Reserved(u8),
}

impl MetadataBlockType {
    pub fn from_raw(value: u8) -> Self {
        match value & 0x7F {
            0 => Self::StreamInfo,
            1 => Self::Padding,
            2 => Self::Application,
            3 => Self::SeekTable,
            4 => Self::VorbisComment,
            5 => Self::CueSheet,
            6 => Self::Picture,
            other => Self::Reserved(other),
        }
    }

    pub fn to_raw(self) -> u8 {
        match self {
            Self::StreamInfo => 0,
            Self::Padding => 1,
            Self::Application => 2,
            Self::SeekTable => 3,
            Self::VorbisComment => 4,
            Self::CueSheet => 5,
            Self::Picture => 6,
            Self::Reserved(value) => value & 0x7F,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MetadataBlockHeader {
    pub is_last: bool,
    pub block_type: MetadataBlockType,
    pub length: u32,
}

impl MetadataBlockHeader {
    pub fn parse(bytes: &[u8]) -> Result<Self, OggFlacSpecError> {
        if bytes.len() < METADATA_HEADER_LEN {
            return Err(OggFlacSpecError::PacketTooShort {
                actual: bytes.len(),
                minimum: METADATA_HEADER_LEN,
            });
        }
        let is_last = (bytes[0] & 0x80) != 0;
        let block_type = MetadataBlockType::from_raw(bytes[0] & 0x7F);
        let length = (u32::from(bytes[1]) << 16) | (u32::from(bytes[2]) << 8) | u32::from(bytes[3]);
        Ok(Self {
            is_last,
            block_type,
            length,
        })
    }

    pub fn encode(&self) -> Result<[u8; METADATA_HEADER_LEN], OggFlacSpecError> {
        if self.length > MAX_U24 {
            return Err(OggFlacSpecError::MetadataLengthOverflow {
                length: self.length,
            });
        }
        let first = (if self.is_last { 0x80 } else { 0x00 }) | (self.block_type.to_raw() & 0x7F);
        Ok([
            first,
            ((self.length >> 16) & 0xFF) as u8,
            ((self.length >> 8) & 0xFF) as u8,
            (self.length & 0xFF) as u8,
        ])
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StreamInfo {
    pub min_block_size: u16,
    pub max_block_size: u16,
    pub min_frame_size: u32,
    pub max_frame_size: u32,
    pub sample_rate_hz: u32,
    pub channels: u8,
    pub bits_per_sample: u8,
    pub total_samples: u64,
    pub md5_signature: [u8; 16],
}

impl StreamInfo {
    pub fn validate(&self) -> Result<(), OggFlacSpecError> {
        if self.min_block_size < MIN_FLAC_BLOCK_SIZE || self.max_block_size < self.min_block_size {
            return Err(OggFlacSpecError::InvalidBlockSizeRange {
                min_size: self.min_block_size,
                max_size: self.max_block_size,
            });
        }
        if self.min_frame_size > MAX_U24 || self.max_frame_size > MAX_U24 {
            return Err(OggFlacSpecError::InvalidFrameSizeRange {
                min_size: self.min_frame_size,
                max_size: self.max_frame_size,
            });
        }
        if self.min_frame_size > 0
            && self.max_frame_size > 0
            && self.max_frame_size < self.min_frame_size
        {
            return Err(OggFlacSpecError::InvalidFrameSizeRange {
                min_size: self.min_frame_size,
                max_size: self.max_frame_size,
            });
        }
        if self.sample_rate_hz == 0 || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(OggFlacSpecError::InvalidSampleRate {
                rate_hz: self.sample_rate_hz,
            });
        }
        if self.channels == 0 || self.channels > 8 {
            return Err(OggFlacSpecError::InvalidChannelCount {
                channels: self.channels,
            });
        }
        if self.bits_per_sample < 4 || self.bits_per_sample > 32 {
            return Err(OggFlacSpecError::InvalidBitsPerSample {
                bits: self.bits_per_sample,
            });
        }
        Ok(())
    }

    pub fn parse(bytes: &[u8]) -> Result<Self, OggFlacSpecError> {
        if bytes.len() != STREAMINFO_PAYLOAD_LEN {
            return Err(OggFlacSpecError::InvalidStreamInfoLength { found: bytes.len() });
        }
        let min_block_size = u16::from_be_bytes([bytes[0], bytes[1]]);
        let max_block_size = u16::from_be_bytes([bytes[2], bytes[3]]);
        let min_frame_size =
            (u32::from(bytes[4]) << 16) | (u32::from(bytes[5]) << 8) | u32::from(bytes[6]);
        let max_frame_size =
            (u32::from(bytes[7]) << 16) | (u32::from(bytes[8]) << 8) | u32::from(bytes[9]);
        let sample_rate_hz = (u32::from(bytes[10]) << 12)
            | (u32::from(bytes[11]) << 4)
            | (u32::from(bytes[12]) >> 4);
        let channels = ((bytes[12] >> 1) & 0x07) + 1;
        let bits_per_sample = (((bytes[12] & 0x01) << 4) | (bytes[13] >> 4)) + 1;
        let total_samples = (u64::from(bytes[13] & 0x0F) << 32)
            | (u64::from(bytes[14]) << 24)
            | (u64::from(bytes[15]) << 16)
            | (u64::from(bytes[16]) << 8)
            | u64::from(bytes[17]);
        let mut md5_signature = [0u8; 16];
        md5_signature.copy_from_slice(&bytes[18..34]);
        let info = Self {
            min_block_size,
            max_block_size,
            min_frame_size,
            max_frame_size,
            sample_rate_hz,
            channels,
            bits_per_sample,
            total_samples,
            md5_signature,
        };
        info.validate()?;
        Ok(info)
    }

    pub fn encode(&self) -> Result<[u8; STREAMINFO_PAYLOAD_LEN], OggFlacSpecError> {
        self.validate()?;
        let mut out = [0u8; STREAMINFO_PAYLOAD_LEN];
        let min_bs = self.min_block_size.to_be_bytes();
        let max_bs = self.max_block_size.to_be_bytes();
        out[0] = min_bs[0];
        out[1] = min_bs[1];
        out[2] = max_bs[0];
        out[3] = max_bs[1];
        out[4] = ((self.min_frame_size >> 16) & 0xFF) as u8;
        out[5] = ((self.min_frame_size >> 8) & 0xFF) as u8;
        out[6] = (self.min_frame_size & 0xFF) as u8;
        out[7] = ((self.max_frame_size >> 16) & 0xFF) as u8;
        out[8] = ((self.max_frame_size >> 8) & 0xFF) as u8;
        out[9] = (self.max_frame_size & 0xFF) as u8;
        out[10] = ((self.sample_rate_hz >> 12) & 0xFF) as u8;
        out[11] = ((self.sample_rate_hz >> 4) & 0xFF) as u8;
        let ch_bits = self.channels.saturating_sub(1) & 0x07;
        let bps_bits = self.bits_per_sample.saturating_sub(1) & 0x1F;
        out[12] =
            (((self.sample_rate_hz & 0x0F) as u8) << 4) | (ch_bits << 1) | ((bps_bits >> 4) & 0x01);
        out[13] = ((bps_bits & 0x0F) << 4) | (((self.total_samples >> 32) & 0x0F) as u8);
        out[14] = ((self.total_samples >> 24) & 0xFF) as u8;
        out[15] = ((self.total_samples >> 16) & 0xFF) as u8;
        out[16] = ((self.total_samples >> 8) & 0xFF) as u8;
        out[17] = (self.total_samples & 0xFF) as u8;
        out[18..34].copy_from_slice(&self.md5_signature);
        Ok(out)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OggFlacIdentificationHeader {
    pub major_version: u8,
    pub minor_version: u8,
    pub header_packet_count: u16,
    pub stream_info_is_last: bool,
    pub stream_info: StreamInfo,
}

impl OggFlacIdentificationHeader {
    pub fn parse(packet: &[u8]) -> Result<Self, OggFlacSpecError> {
        if packet.len() < IDENTIFICATION_PACKET_MIN_LEN {
            return Err(OggFlacSpecError::PacketTooShort {
                actual: packet.len(),
                minimum: IDENTIFICATION_PACKET_MIN_LEN,
            });
        }
        if packet[0] != OGG_FLAC_PACKET_TYPE {
            return Err(OggFlacSpecError::InvalidPacketType { found: packet[0] });
        }
        if &packet[1..5] != OGG_FLAC_SIGNATURE {
            return Err(OggFlacSpecError::InvalidOggFlacSignature);
        }
        let major_version = packet[5];
        let minor_version = packet[6];
        if major_version != OGG_FLAC_MAJOR_VERSION || minor_version != OGG_FLAC_MINOR_VERSION {
            return Err(OggFlacSpecError::UnsupportedMappingVersion {
                major: major_version,
                minor: minor_version,
            });
        }
        let header_packet_count = u16::from_be_bytes([packet[7], packet[8]]);
        if &packet[9..13] != NATIVE_FLAC_MARKER {
            return Err(OggFlacSpecError::InvalidNativeFlacMarker);
        }
        let block_header = MetadataBlockHeader::parse(&packet[13..17])?;
        if block_header.block_type != MetadataBlockType::StreamInfo {
            return Err(OggFlacSpecError::InvalidFirstMetadataBlockType {
                found: block_header.block_type.to_raw(),
            });
        }
        if block_header.length as usize != STREAMINFO_PAYLOAD_LEN {
            return Err(OggFlacSpecError::InvalidStreamInfoLength {
                found: block_header.length as usize,
            });
        }
        if packet.len() != IDENTIFICATION_PACKET_MIN_LEN {
            return Err(OggFlacSpecError::MetadataBoundaryMismatch {
                declared: IDENTIFICATION_PACKET_MIN_LEN,
                actual: packet.len(),
            });
        }
        let stream_info = StreamInfo::parse(&packet[17..51])?;
        Ok(Self {
            major_version,
            minor_version,
            header_packet_count,
            stream_info_is_last: block_header.is_last,
            stream_info,
        })
    }

    pub fn encode(&self) -> Result<Vec<u8>, OggFlacSpecError> {
        if self.major_version != OGG_FLAC_MAJOR_VERSION
            || self.minor_version != OGG_FLAC_MINOR_VERSION
        {
            return Err(OggFlacSpecError::UnsupportedMappingVersion {
                major: self.major_version,
                minor: self.minor_version,
            });
        }
        let block_header = MetadataBlockHeader {
            is_last: self.stream_info_is_last,
            block_type: MetadataBlockType::StreamInfo,
            length: STREAMINFO_PAYLOAD_LEN as u32,
        };
        let encoded_block_header = block_header.encode()?;
        let encoded_info = self.stream_info.encode()?;
        let mut out = Vec::with_capacity(IDENTIFICATION_PACKET_MIN_LEN);
        out.push(OGG_FLAC_PACKET_TYPE);
        out.extend_from_slice(OGG_FLAC_SIGNATURE);
        out.push(self.major_version);
        out.push(self.minor_version);
        out.extend_from_slice(&self.header_packet_count.to_be_bytes());
        out.extend_from_slice(NATIVE_FLAC_MARKER);
        out.extend_from_slice(&encoded_block_header);
        out.extend_from_slice(&encoded_info);
        Ok(out)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OggFlacMetadataPacket {
    pub header: MetadataBlockHeader,
    pub payload: Vec<u8>,
}

impl OggFlacMetadataPacket {
    pub fn parse(packet: &[u8]) -> Result<Self, OggFlacSpecError> {
        let header = MetadataBlockHeader::parse(packet)?;
        let declared = METADATA_HEADER_LEN + header.length as usize;
        if packet.len() != declared {
            return Err(OggFlacSpecError::MetadataBoundaryMismatch {
                declared,
                actual: packet.len(),
            });
        }
        Ok(Self {
            header,
            payload: packet[METADATA_HEADER_LEN..].to_vec(),
        })
    }

    pub fn encode(&self) -> Result<Vec<u8>, OggFlacSpecError> {
        if self.payload.len() > MAX_U24 as usize {
            return Err(OggFlacSpecError::MetadataLengthOverflow {
                length: self.payload.len() as u32,
            });
        }
        let header = MetadataBlockHeader {
            is_last: self.header.is_last,
            block_type: self.header.block_type,
            length: self.payload.len() as u32,
        };
        let encoded_header = header.encode()?;
        let mut out = Vec::with_capacity(METADATA_HEADER_LEN + self.payload.len());
        out.extend_from_slice(&encoded_header);
        out.extend_from_slice(&self.payload);
        Ok(out)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeaderSequenceState {
    AwaitingIdentification,
    ReadingMetadata {
        declared_following: u16,
        observed_following: u16,
    },
    ReadyForAudio {
        declared_following: u16,
        observed_following: u16,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeaderSequenceTracker {
    state: HeaderSequenceState,
    identification: Option<OggFlacIdentificationHeader>,
    metadata_types: Vec<MetadataBlockType>,
}

impl HeaderSequenceTracker {
    pub fn new() -> Self {
        Self {
            state: HeaderSequenceState::AwaitingIdentification,
            identification: None,
            metadata_types: Vec::new(),
        }
    }

    pub fn state(&self) -> HeaderSequenceState {
        self.state
    }

    pub fn identification(&self) -> Option<&OggFlacIdentificationHeader> {
        self.identification.as_ref()
    }

    pub fn metadata_types(&self) -> &[MetadataBlockType] {
        &self.metadata_types
    }

    pub fn is_audio_ready(&self) -> bool {
        matches!(self.state, HeaderSequenceState::ReadyForAudio { .. })
    }

    pub fn ingest_packet(&mut self, packet: &[u8]) -> Result<PacketRole, OggFlacSpecError> {
        match self.state {
            HeaderSequenceState::AwaitingIdentification => {
                let id_header = OggFlacIdentificationHeader::parse(packet)?;
                let declared = id_header.header_packet_count;
                let is_last = id_header.stream_info_is_last;
                self.identification = Some(id_header);
                self.metadata_types.push(MetadataBlockType::StreamInfo);
                if is_last {
                    if declared != 0 {
                        return Err(OggFlacSpecError::HeaderPacketCountMismatch {
                            declared,
                            observed: 0,
                        });
                    }
                    self.state = HeaderSequenceState::ReadyForAudio {
                        declared_following: declared,
                        observed_following: 0,
                    };
                } else {
                    self.state = HeaderSequenceState::ReadingMetadata {
                        declared_following: declared,
                        observed_following: 0,
                    };
                }
                Ok(PacketRole::IdentificationHeader)
            }
            HeaderSequenceState::ReadingMetadata {
                declared_following,
                observed_following,
            } => {
                let meta = OggFlacMetadataPacket::parse(packet)?;
                let next_count = observed_following.saturating_add(1);
                self.metadata_types.push(meta.header.block_type);
                if meta.header.is_last {
                    if declared_following != 0 && next_count != declared_following {
                        return Err(OggFlacSpecError::HeaderPacketCountMismatch {
                            declared: declared_following,
                            observed: next_count,
                        });
                    }
                    self.state = HeaderSequenceState::ReadyForAudio {
                        declared_following,
                        observed_following: next_count,
                    };
                } else {
                    if declared_following != 0 && next_count > declared_following {
                        return Err(OggFlacSpecError::HeaderPacketCountMismatch {
                            declared: declared_following,
                            observed: next_count,
                        });
                    }
                    self.state = HeaderSequenceState::ReadingMetadata {
                        declared_following,
                        observed_following: next_count,
                    };
                }
                Ok(PacketRole::MetadataHeader(meta.header.block_type))
            }
            HeaderSequenceState::ReadyForAudio { .. } => {
                if packet.is_empty() {
                    return Err(OggFlacSpecError::PacketTooShort {
                        actual: 0,
                        minimum: 1,
                    });
                }
                Ok(PacketRole::AudioFrame)
            }
        }
    }
}

impl Default for HeaderSequenceTracker {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PacketRole {
    IdentificationHeader,
    MetadataHeader(MetadataBlockType),
    AudioFrame,
}

pub fn ogg_crc32(data: &[u8]) -> u32 {
    let mut crc: u32 = 0;
    for &byte in data {
        crc ^= u32::from(byte) << 24;
        for _ in 0..8 {
            if (crc & 0x8000_0000) != 0 {
                crc = (crc << 1) ^ OGG_CRC_POLY;
            } else {
                crc <<= 1;
            }
        }
    }
    crc
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OggPageHeader {
    pub version: u8,
    pub continued: bool,
    pub bos: bool,
    pub eos: bool,
    pub granule_position: u64,
    pub serial_number: u32,
    pub page_sequence: u32,
    pub crc_checksum: u32,
    pub segment_table: Vec<u8>,
}

impl OggPageHeader {
    pub fn total_header_len(&self) -> usize {
        OGG_HEADER_BASE_LEN + self.segment_table.len()
    }

    pub fn body_len(&self) -> usize {
        self.segment_table.iter().map(|&s| usize::from(s)).sum()
    }

    pub fn total_page_len(&self) -> usize {
        self.total_header_len() + self.body_len()
    }

    pub fn flags_byte(&self) -> u8 {
        let mut flags = 0u8;
        if self.continued {
            flags |= OGG_FLAG_CONTINUED;
        }
        if self.bos {
            flags |= OGG_FLAG_BOS;
        }
        if self.eos {
            flags |= OGG_FLAG_EOS;
        }
        flags
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OggPage {
    pub header: OggPageHeader,
    pub body: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PacketFragment {
    pub data: Vec<u8>,
    pub ends_packet: bool,
}

impl OggPage {
    pub fn new(
        serial_number: u32,
        page_sequence: u32,
        granule_position: u64,
        continued: bool,
        bos: bool,
        eos: bool,
        segment_table: Vec<u8>,
        body: Vec<u8>,
    ) -> Result<Self, OggFlacSpecError> {
        if segment_table.len() > MAX_OGG_SEGMENTS {
            return Err(OggFlacSpecError::TooManySegments {
                count: segment_table.len(),
            });
        }
        let declared_body: usize = segment_table.iter().map(|&s| usize::from(s)).sum();
        if declared_body != body.len() {
            return Err(OggFlacSpecError::OggPageTruncated {
                actual: body.len(),
                required: declared_body,
            });
        }
        let mut page = Self {
            header: OggPageHeader {
                version: OGG_VERSION_ZERO,
                continued,
                bos,
                eos,
                granule_position,
                serial_number,
                page_sequence,
                crc_checksum: 0,
                segment_table,
            },
            body,
        };
        let encoded = page.encode()?;
        let checksum = u32::from_le_bytes([encoded[22], encoded[23], encoded[24], encoded[25]]);
        page.header.crc_checksum = checksum;
        Ok(page)
    }

    pub fn from_packets(
        serial_number: u32,
        page_sequence: u32,
        granule_position: u64,
        bos: bool,
        eos: bool,
        packets: &[&[u8]],
    ) -> Result<Self, OggFlacSpecError> {
        let mut segment_table = Vec::new();
        let mut body = Vec::new();
        for packet in packets {
            let mut remaining = packet.len();
            while remaining >= 255 {
                segment_table.push(255);
                remaining -= 255;
            }
            segment_table.push(remaining as u8);
            body.extend_from_slice(packet);
        }
        Self::new(
            serial_number,
            page_sequence,
            granule_position,
            false,
            bos,
            eos,
            segment_table,
            body,
        )
    }

    pub fn encode(&self) -> Result<Vec<u8>, OggFlacSpecError> {
        if self.header.segment_table.len() > MAX_OGG_SEGMENTS {
            return Err(OggFlacSpecError::TooManySegments {
                count: self.header.segment_table.len(),
            });
        }
        let declared_body = self.header.body_len();
        if declared_body != self.body.len() {
            return Err(OggFlacSpecError::OggPageTruncated {
                actual: self.body.len(),
                required: declared_body,
            });
        }
        let mut out = Vec::with_capacity(self.header.total_page_len());
        out.extend_from_slice(OGG_CAPTURE_PATTERN);
        out.push(self.header.version);
        out.push(self.header.flags_byte());
        out.extend_from_slice(&self.header.granule_position.to_le_bytes());
        out.extend_from_slice(&self.header.serial_number.to_le_bytes());
        out.extend_from_slice(&self.header.page_sequence.to_le_bytes());
        out.extend_from_slice(&[0u8; 4]);
        out.push(self.header.segment_table.len() as u8);
        out.extend_from_slice(&self.header.segment_table);
        out.extend_from_slice(&self.body);
        let crc = ogg_crc32(&out);
        let crc_bytes = crc.to_le_bytes();
        out[22] = crc_bytes[0];
        out[23] = crc_bytes[1];
        out[24] = crc_bytes[2];
        out[25] = crc_bytes[3];
        Ok(out)
    }

    pub fn parse(bytes: &[u8]) -> Result<(Self, usize), OggFlacSpecError> {
        if bytes.len() < OGG_HEADER_BASE_LEN {
            return Err(OggFlacSpecError::OggPageTruncated {
                actual: bytes.len(),
                required: OGG_HEADER_BASE_LEN,
            });
        }
        if &bytes[0..4] != OGG_CAPTURE_PATTERN {
            return Err(OggFlacSpecError::OggCapturePatternMissing);
        }
        let version = bytes[4];
        if version != OGG_VERSION_ZERO {
            return Err(OggFlacSpecError::UnsupportedOggVersion { version });
        }
        let flags = bytes[5];
        if (flags & !(OGG_FLAG_CONTINUED | OGG_FLAG_BOS | OGG_FLAG_EOS)) != 0 {
            return Err(OggFlacSpecError::InvalidOggHeaderFlags { flags });
        }
        let granule_position = u64::from_le_bytes([
            bytes[6], bytes[7], bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13],
        ]);
        let serial_number = u32::from_le_bytes([bytes[14], bytes[15], bytes[16], bytes[17]]);
        let page_sequence = u32::from_le_bytes([bytes[18], bytes[19], bytes[20], bytes[21]]);
        let stored_crc = u32::from_le_bytes([bytes[22], bytes[23], bytes[24], bytes[25]]);
        let page_segments = usize::from(bytes[26]);
        let header_len = OGG_HEADER_BASE_LEN + page_segments;
        if bytes.len() < header_len {
            return Err(OggFlacSpecError::OggPageTruncated {
                actual: bytes.len(),
                required: header_len,
            });
        }
        let segment_table = bytes[OGG_HEADER_BASE_LEN..header_len].to_vec();
        let body_len: usize = segment_table.iter().map(|&s| usize::from(s)).sum();
        let total_len = header_len + body_len;
        if bytes.len() < total_len {
            return Err(OggFlacSpecError::OggPageTruncated {
                actual: bytes.len(),
                required: total_len,
            });
        }
        let mut crc_buf = bytes[..total_len].to_vec();
        crc_buf[22] = 0;
        crc_buf[23] = 0;
        crc_buf[24] = 0;
        crc_buf[25] = 0;
        let computed_crc = ogg_crc32(&crc_buf);
        if stored_crc != computed_crc {
            return Err(OggFlacSpecError::OggCrcMismatch {
                stored: stored_crc,
                computed: computed_crc,
            });
        }
        let page = Self {
            header: OggPageHeader {
                version,
                continued: (flags & OGG_FLAG_CONTINUED) != 0,
                bos: (flags & OGG_FLAG_BOS) != 0,
                eos: (flags & OGG_FLAG_EOS) != 0,
                granule_position,
                serial_number,
                page_sequence,
                crc_checksum: stored_crc,
                segment_table,
            },
            body: bytes[header_len..total_len].to_vec(),
        };
        Ok((page, total_len))
    }

    pub fn split_packet_fragments(&self) -> Vec<PacketFragment> {
        let mut fragments = Vec::new();
        let mut current = Vec::new();
        let mut offset = 0usize;
        for &lacing in &self.header.segment_table {
            let len = usize::from(lacing);
            let end = offset + len;
            current.extend_from_slice(&self.body[offset..end]);
            offset = end;
            if lacing < 255 {
                fragments.push(PacketFragment {
                    data: std::mem::take(&mut current),
                    ends_packet: true,
                });
            }
        }
        if !current.is_empty() {
            fragments.push(PacketFragment {
                data: current,
                ends_packet: false,
            });
        }
        fragments
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssembledPacket {
    pub serial_number: u32,
    pub granule_position: u64,
    pub role: PacketRole,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone)]
struct LogicalStreamState {
    started: bool,
    finished: bool,
    next_sequence: u32,
    last_granule: u64,
    pending_packet: Vec<u8>,
    has_pending: bool,
    header_tracker: HeaderSequenceTracker,
}

impl LogicalStreamState {
    fn new(start_sequence: u32) -> Self {
        Self {
            started: true,
            finished: false,
            next_sequence: start_sequence,
            last_granule: 0,
            pending_packet: Vec::new(),
            has_pending: false,
            header_tracker: HeaderSequenceTracker::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct PacketAssembler {
    max_packet_bytes: usize,
    streams: BTreeMap<u32, LogicalStreamState>,
}

impl PacketAssembler {
    pub fn new(max_packet_bytes: usize) -> Self {
        Self {
            max_packet_bytes: max_packet_bytes.max(IDENTIFICATION_PACKET_MIN_LEN),
            streams: BTreeMap::new(),
        }
    }

    pub fn active_serials(&self) -> BTreeSet<u32> {
        self.streams
            .iter()
            .filter(|(_, s)| !s.finished)
            .map(|(&serial, _)| serial)
            .collect()
    }

    pub fn is_stream_audio_ready(&self, serial: u32) -> bool {
        match self.streams.get(&serial) {
            Some(s) => s.header_tracker.is_audio_ready(),
            None => false,
        }
    }

    pub fn push_page(&mut self, page: &OggPage) -> Result<Vec<AssembledPacket>, OggFlacSpecError> {
        let serial = page.header.serial_number;
        let seq = page.header.page_sequence;
        let is_new = !self.streams.contains_key(&serial);
        if is_new {
            if !page.header.bos {
                return Err(OggFlacSpecError::MissingBosPage { serial });
            }
            self.streams.insert(serial, LogicalStreamState::new(seq));
        }

        let state = match self.streams.get_mut(&serial) {
            Some(s) => s,
            None => return Err(OggFlacSpecError::MissingBosPage { serial }),
        };

        if state.finished {
            return Err(OggFlacSpecError::StrayPageAfterEos {
                serial,
                sequence: seq,
            });
        }
        if state.started && seq != state.next_sequence {
            return Err(OggFlacSpecError::SequenceGap {
                serial,
                want: state.next_sequence,
                got: seq,
            });
        }
        if page.header.continued && !state.has_pending {
            return Err(OggFlacSpecError::StrayContinuedPacket {
                serial,
                sequence: seq,
            });
        }
        if !page.header.continued && state.has_pending {
            return Err(OggFlacSpecError::OrphanContinuation {
                serial,
                sequence: seq,
            });
        }

        let page_granule = page.header.granule_position;
        if page_granule != GRANULE_NO_FINISH && page_granule < state.last_granule {
            return Err(OggFlacSpecError::GranulePositionRegression {
                serial,
                previous: state.last_granule,
                current: page_granule,
            });
        }

        let fragments = page.split_packet_fragments();
        let mut completed = Vec::new();
        for fragment in fragments {
            let new_len = state
                .pending_packet
                .len()
                .saturating_add(fragment.data.len());
            if new_len > self.max_packet_bytes {
                state.pending_packet.clear();
                state.has_pending = false;
                return Err(OggFlacSpecError::PacketExceedsLimit {
                    actual: new_len,
                    limit: self.max_packet_bytes,
                });
            }
            state.pending_packet.extend_from_slice(&fragment.data);
            if fragment.ends_packet {
                let data = std::mem::take(&mut state.pending_packet);
                state.has_pending = false;
                let role = state.header_tracker.ingest_packet(&data)?;
                if role == PacketRole::AudioFrame && data.is_empty() {
                    return Err(OggFlacSpecError::EmptyAudioPacket { serial });
                }
                completed.push(AssembledPacket {
                    serial_number: serial,
                    granule_position: page_granule,
                    role,
                    data,
                });
            } else {
                state.has_pending = true;
            }
        }

        if page_granule != GRANULE_NO_FINISH {
            state.last_granule = page_granule;
        }
        state.next_sequence = seq.saturating_add(1);
        if page.header.eos {
            state.finished = true;
        }
        Ok(completed)
    }

    pub fn drop_pending_packet(&mut self, serial: u32) -> bool {
        if let Some(state) = self.streams.get_mut(&serial) {
            if state.has_pending {
                state.pending_packet.clear();
                state.has_pending = false;
                return true;
            }
        }
        false
    }

    pub fn sync_sequence(&mut self, serial: u32, next_sequence: u32) {
        if let Some(state) = self.streams.get_mut(&serial) {
            state.next_sequence = next_sequence;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AnomalyKind {
    LostSync,
    BadCrc,
    TruncatedPage,
    InvalidHeader,
    SequenceGap,
    PacketBoundaryError,
    MappingHeaderError,
    UnclosedStreamAtEof,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecoveryAction {
    Accept,
    ResyncToNextCapture,
    DropIncompletePacket,
    CloseStreamAsTruncated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecoveryHealth {
    Clean,
    RecoveredWithWarnings,
    Degraded,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamAnomaly {
    pub byte_offset: usize,
    pub serial_number: Option<u32>,
    pub kind: AnomalyKind,
    pub action: RecoveryAction,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamRecoveryReport {
    pub pages_accepted: usize,
    pub packets_assembled: usize,
    pub header_packets_verified: usize,
    pub audio_packets_seen: usize,
    pub bytes_skipped: usize,
    pub resync_count: usize,
    pub health: RecoveryHealth,
    pub anomaly_counts: BTreeMap<AnomalyKind, usize>,
    pub anomalies: Vec<StreamAnomaly>,
    pub packets: Vec<AssembledPacket>,
}

impl StreamRecoveryReport {
    fn record_anomaly(
        &mut self,
        byte_offset: usize,
        serial_number: Option<u32>,
        kind: AnomalyKind,
        action: RecoveryAction,
        message: String,
    ) {
        let count = self.anomaly_counts.entry(kind).or_insert(0);
        *count = count.saturating_add(1);
        self.anomalies.push(StreamAnomaly {
            byte_offset,
            serial_number,
            kind,
            action,
            message,
        });
    }

    fn record_assembled_packets(&mut self, assembled: Vec<AssembledPacket>) {
        self.pages_accepted = self.pages_accepted.saturating_add(1);
        for pkt in assembled {
            self.packets_assembled = self.packets_assembled.saturating_add(1);
            match pkt.role {
                PacketRole::IdentificationHeader | PacketRole::MetadataHeader(_) => {
                    self.header_packets_verified = self.header_packets_verified.saturating_add(1);
                }
                PacketRole::AudioFrame => {
                    self.audio_packets_seen = self.audio_packets_seen.saturating_add(1);
                }
            }
            self.packets.push(pkt);
        }
    }

    fn finalize_health(&mut self) {
        if self.pages_accepted == 0 {
            self.health = RecoveryHealth::Failed;
        } else if self.anomalies.is_empty() {
            self.health = RecoveryHealth::Clean;
        } else if self.header_packets_verified > 0 && self.anomalies.len() <= 3 {
            self.health = RecoveryHealth::RecoveredWithWarnings;
        } else {
            self.health = RecoveryHealth::Degraded;
        }
    }
}

pub fn find_next_capture_offset(data: &[u8], start: usize) -> Option<usize> {
    if start >= data.len() || data.len() - start < 4 {
        return None;
    }
    let slice = &data[start..];
    for i in 0..=slice.len() - 4 {
        if &slice[i..i + 4] == OGG_CAPTURE_PATTERN {
            return Some(start + i);
        }
    }
    None
}

pub fn recover_ogg_flac_stream(data: &[u8], max_packet_bytes: usize) -> StreamRecoveryReport {
    let mut assembler = PacketAssembler::new(max_packet_bytes);
    let mut report = StreamRecoveryReport {
        pages_accepted: 0,
        packets_assembled: 0,
        header_packets_verified: 0,
        audio_packets_seen: 0,
        bytes_skipped: 0,
        resync_count: 0,
        health: RecoveryHealth::Clean,
        anomaly_counts: BTreeMap::new(),
        anomalies: Vec::new(),
        packets: Vec::new(),
    };

    let mut offset = 0usize;
    while offset < data.len() {
        let Some(sync_pos) = find_next_capture_offset(data, offset) else {
            let skipped = data.len().saturating_sub(offset);
            if skipped > 0 {
                report.bytes_skipped = report.bytes_skipped.saturating_add(skipped);
                report.record_anomaly(
                    offset,
                    None,
                    AnomalyKind::LostSync,
                    RecoveryAction::ResyncToNextCapture,
                    format!("流末尾丢失 OggS 同步标识，跳过 {skipped} 字节"),
                );
            }
            break;
        };

        if sync_pos > offset {
            let skipped = sync_pos - offset;
            report.bytes_skipped = report.bytes_skipped.saturating_add(skipped);
            report.resync_count = report.resync_count.saturating_add(1);
            report.record_anomaly(
                offset,
                None,
                AnomalyKind::LostSync,
                RecoveryAction::ResyncToNextCapture,
                format!(
                    "偏移 {offset} 处丢失同步，已重同步至偏移 {sync_pos}（跳过 {skipped} 字节）"
                ),
            );
            offset = sync_pos;
        }

        match OggPage::parse(&data[offset..]) {
            Ok((page, consumed)) => {
                let serial = page.header.serial_number;
                let seq = page.header.page_sequence;
                match assembler.push_page(&page) {
                    Ok(assembled) => {
                        report.record_assembled_packets(assembled);
                    }
                    Err(err) => {
                        let (kind, action) = match err {
                            OggFlacSpecError::SequenceGap { .. } => {
                                assembler.drop_pending_packet(serial);
                                assembler.sync_sequence(serial, seq);
                                if let Ok(assembled) = assembler.push_page(&page) {
                                    report.record_assembled_packets(assembled);
                                }
                                (
                                    AnomalyKind::SequenceGap,
                                    RecoveryAction::DropIncompletePacket,
                                )
                            }
                            OggFlacSpecError::OrphanContinuation { .. }
                            | OggFlacSpecError::StrayContinuedPacket { .. }
                            | OggFlacSpecError::PacketExceedsLimit { .. } => {
                                assembler.drop_pending_packet(serial);
                                (
                                    AnomalyKind::PacketBoundaryError,
                                    RecoveryAction::DropIncompletePacket,
                                )
                            }
                            _ => (
                                AnomalyKind::MappingHeaderError,
                                RecoveryAction::ResyncToNextCapture,
                            ),
                        };
                        report.record_anomaly(offset, Some(serial), kind, action, err.to_string());
                    }
                }
                offset = offset.saturating_add(consumed);
            }
            Err(err) => {
                let kind = match err {
                    OggFlacSpecError::OggCrcMismatch { .. } => AnomalyKind::BadCrc,
                    OggFlacSpecError::OggPageTruncated { .. } => AnomalyKind::TruncatedPage,
                    _ => AnomalyKind::InvalidHeader,
                };
                let advance = 4usize.min(data.len().saturating_sub(offset));
                report.bytes_skipped = report.bytes_skipped.saturating_add(advance);
                report.resync_count = report.resync_count.saturating_add(1);
                report.record_anomaly(
                    offset,
                    None,
                    kind,
                    RecoveryAction::ResyncToNextCapture,
                    err.to_string(),
                );
                offset = offset.saturating_add(advance);
            }
        }
    }

    for serial in assembler.active_serials() {
        report.record_anomaly(
            data.len(),
            Some(serial),
            AnomalyKind::UnclosedStreamAtEof,
            RecoveryAction::CloseStreamAsTruncated,
            format!("逻辑流 {serial} 在文件末尾未收到 EOS 结束页"),
        );
    }

    report.finalize_health();
    report
}

#[cfg(test)]
mod tests;

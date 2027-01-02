use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const CAF_FILE_TYPE: [u8; 4] = *b"caff";
const CAF_FILE_VERSION_1: u16 = 1;
const CAF_FILE_HEADER_LEN: usize = 8;
const CAF_CHUNK_HEADER_LEN: usize = 12;
const CAF_DESC_PAYLOAD_LEN: usize = 32;
const CAF_PAKT_HEADER_LEN: usize = 24;
const CAF_CHAN_HEADER_LEN: usize = 12;
const CAF_CHANNEL_DESC_LEN: usize = 20;
const CAF_DATA_EDIT_COUNT_LEN: usize = 4;
const CAF_MAX_VARINT_BYTES: usize = 10;
const CAF_LPCM_FLAG_FLOAT: u32 = 1;
const CAF_LPCM_FLAG_LITTLE_ENDIAN: u32 = 2;

const CHUNK_DESC: [u8; 4] = *b"desc";
const CHUNK_PAKT: [u8; 4] = *b"pakt";
const CHUNK_CHAN: [u8; 4] = *b"chan";
const CHUNK_DATA: [u8; 4] = *b"data";

const LAYOUT_TAG_USE_CHANNEL_DESCRIPTIONS: u32 = 0;
const LAYOUT_TAG_USE_CHANNEL_BITMAP: u32 = 0x0001_0000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CafSpecError {
    BufferTooShort {
        context: &'static str,
        expected: usize,
        actual: usize,
    },
    InvalidMagic([u8; 4]),
    UnsupportedVersion(u16),
    InvalidChunkSize {
        chunk_type: [u8; 4],
        size: i64,
    },
    UndeterminedSizeNotTrailingData([u8; 4]),
    ChunkOutOfBounds {
        chunk_type: [u8; 4],
        end: u64,
        file_len: u64,
    },
    FirstChunkNotDesc([u8; 4]),
    DuplicateSingletonChunk([u8; 4]),
    MissingRequiredChunk([u8; 4]),
    InvalidSampleRate,
    InvalidChannelCount(u32),
    InvalidLpcmFormat {
        bytes_per_packet: u32,
        frames_per_packet: u32,
        channels_per_frame: u32,
        bits_per_channel: u32,
    },
    InvalidPacketTableHeader(&'static str),
    VarintTruncated,
    VarintOverflow,
    VarintNonCanonical,
    TrailingBytesInChunk {
        chunk_type: [u8; 4],
        remaining: usize,
    },
    FrameCountMismatch {
        expected: u64,
        actual: u64,
    },
    ArithmeticOverflow(&'static str),
    DataPayloadTooSmall {
        available: u64,
        required: u64,
    },
    ChannelLayoutCountMismatch {
        expected: u32,
        actual: u32,
    },
}

impl fmt::Display for CafSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BufferTooShort {
                context,
                expected,
                actual,
            } => write!(
                f,
                "解析{context}时缓冲区长度不足：需要 {expected} 字节，实际 {actual} 字节"
            ),
            Self::InvalidMagic(magic) => {
                write!(f, "无效的 CAF 文件魔数：{magic:?}，预期为 b\"caff\"")
            }
            Self::UnsupportedVersion(version) => {
                write!(f, "不支持的 CAF 文件版本：{version}，仅支持版本 1")
            }
            Self::InvalidChunkSize { chunk_type, size } => {
                write!(f, "块 {chunk_type:?} 的长度字段非法：{size}")
            }
            Self::UndeterminedSizeNotTrailingData(chunk_type) => {
                write!(
                    f,
                    "仅末尾的 data 块允许使用未定长度 -1，当前块为 {chunk_type:?}"
                )
            }
            Self::ChunkOutOfBounds {
                chunk_type,
                end,
                file_len,
            } => write!(
                f,
                "块 {chunk_type:?} 超出容器边界：结束偏移 {end}，总长度 {file_len}"
            ),
            Self::FirstChunkNotDesc(chunk_type) => {
                write!(f, "CAF 容器首个块必须为 desc，实际为 {chunk_type:?}")
            }
            Self::DuplicateSingletonChunk(chunk_type) => {
                write!(f, "单例块 {chunk_type:?} 重复出现")
            }
            Self::MissingRequiredChunk(chunk_type) => {
                write!(f, "缺少必需块：{chunk_type:?}")
            }
            Self::InvalidSampleRate => write!(f, "采样率必须为大于 0 的有限浮点数"),
            Self::InvalidChannelCount(channels) => {
                write!(f, "每帧声道数必须大于 0，实际为 {channels}")
            }
            Self::InvalidLpcmFormat {
                bytes_per_packet,
                frames_per_packet,
                channels_per_frame,
                bits_per_channel,
            } => write!(
                f,
                "LPCM 描述字段不一致：bytes_per_packet={bytes_per_packet}，frames_per_packet={frames_per_packet}，channels_per_frame={channels_per_frame}，bits_per_channel={bits_per_channel}"
            ),
            Self::InvalidPacketTableHeader(reason) => {
                write!(f, "pakt 块头字段非法：{reason}")
            }
            Self::VarintTruncated => write!(f, "变长整数序列被截断"),
            Self::VarintOverflow => write!(f, "变长整数超出 u64 表示范围"),
            Self::VarintNonCanonical => write!(f, "变长整数包含非规范的前导零续接字节"),
            Self::TrailingBytesInChunk {
                chunk_type,
                remaining,
            } => write!(f, "块 {chunk_type:?} 尾部存在未消费字节：{remaining} 字节"),
            Self::FrameCountMismatch { expected, actual } => {
                write!(
                    f,
                    "pakt 帧数校验失败：预期总帧数 {expected}，实际累加帧数 {actual}"
                )
            }
            Self::ArithmeticOverflow(context) => write!(f, "{context}发生整数溢出"),
            Self::DataPayloadTooSmall {
                available,
                required,
            } => write!(
                f,
                "data 块音频负载长度不足：可用 {available} 字节，pakt 索引至少需要 {required} 字节"
            ),
            Self::ChannelLayoutCountMismatch { expected, actual } => {
                write!(
                    f,
                    "chan 块声道数与 desc 不一致：预期 {expected}，实际 {actual}"
                )
            }
        }
    }
}

impl std::error::Error for CafSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CafFileHeader {
    pub file_type: [u8; 4],
    pub file_version: u16,
    pub file_flags: u16,
}

impl CafFileHeader {
    pub fn parse(bytes: &[u8]) -> Result<Self, CafSpecError> {
        if bytes.len() < CAF_FILE_HEADER_LEN {
            return Err(CafSpecError::BufferTooShort {
                context: "CAF 文件头",
                expected: CAF_FILE_HEADER_LEN,
                actual: bytes.len(),
            });
        }
        let file_type = [bytes[0], bytes[1], bytes[2], bytes[3]];
        if file_type != CAF_FILE_TYPE {
            return Err(CafSpecError::InvalidMagic(file_type));
        }
        let file_version = read_u16_be(bytes, 4, "CAF 文件版本")?;
        if file_version != CAF_FILE_VERSION_1 {
            return Err(CafSpecError::UnsupportedVersion(file_version));
        }
        let file_flags = read_u16_be(bytes, 6, "CAF 文件标志")?;
        Ok(Self {
            file_type,
            file_version,
            file_flags,
        })
    }

    pub fn encode(&self) -> [u8; 8] {
        let mut out = [0u8; CAF_FILE_HEADER_LEN];
        out[0..4].copy_from_slice(&self.file_type);
        out[4..6].copy_from_slice(&self.file_version.to_be_bytes());
        out[6..8].copy_from_slice(&self.file_flags.to_be_bytes());
        out
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CafChunkHeader {
    pub chunk_type: [u8; 4],
    pub chunk_size: i64,
}

impl CafChunkHeader {
    pub fn parse(bytes: &[u8]) -> Result<Self, CafSpecError> {
        if bytes.len() < CAF_CHUNK_HEADER_LEN {
            return Err(CafSpecError::BufferTooShort {
                context: "CAF 块头",
                expected: CAF_CHUNK_HEADER_LEN,
                actual: bytes.len(),
            });
        }
        let chunk_type = [bytes[0], bytes[1], bytes[2], bytes[3]];
        let chunk_size = read_i64_be(bytes, 4, "CAF 块长度")?;
        if chunk_size < -1 {
            return Err(CafSpecError::InvalidChunkSize {
                chunk_type,
                size: chunk_size,
            });
        }
        Ok(Self {
            chunk_type,
            chunk_size,
        })
    }

    pub fn encode(&self) -> [u8; 12] {
        let mut out = [0u8; CAF_CHUNK_HEADER_LEN];
        out[0..4].copy_from_slice(&self.chunk_type);
        out[4..12].copy_from_slice(&self.chunk_size.to_be_bytes());
        out
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CafChunkSpan {
    pub chunk_type: [u8; 4],
    pub header_offset: u64,
    pub payload_offset: u64,
    pub payload_size: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CafAudioDescription {
    pub sample_rate: f64,
    pub format_id: [u8; 4],
    pub format_flags: u32,
    pub bytes_per_packet: u32,
    pub frames_per_packet: u32,
    pub channels_per_frame: u32,
    pub bits_per_channel: u32,
}

impl CafAudioDescription {
    pub fn parse(payload: &[u8]) -> Result<Self, CafSpecError> {
        if payload.len() != CAF_DESC_PAYLOAD_LEN {
            return Err(CafSpecError::BufferTooShort {
                context: "desc 块负载",
                expected: CAF_DESC_PAYLOAD_LEN,
                actual: payload.len(),
            });
        }
        let sample_rate = read_f64_be(payload, 0, "desc 采样率")?;
        let format_id = [payload[8], payload[9], payload[10], payload[11]];
        let format_flags = read_u32_be(payload, 12, "desc 格式标志")?;
        let bytes_per_packet = read_u32_be(payload, 16, "desc 每包字节数")?;
        let frames_per_packet = read_u32_be(payload, 20, "desc 每包帧数")?;
        let channels_per_frame = read_u32_be(payload, 24, "desc 每帧声道数")?;
        let bits_per_channel = read_u32_be(payload, 28, "desc 每声道位深")?;
        let desc = Self {
            sample_rate,
            format_id,
            format_flags,
            bytes_per_packet,
            frames_per_packet,
            channels_per_frame,
            bits_per_channel,
        };
        desc.validate()?;
        Ok(desc)
    }

    pub fn validate(&self) -> Result<(), CafSpecError> {
        if !self.sample_rate.is_finite() || self.sample_rate <= 0.0 {
            return Err(CafSpecError::InvalidSampleRate);
        }
        if self.channels_per_frame == 0 {
            return Err(CafSpecError::InvalidChannelCount(self.channels_per_frame));
        }
        if self.is_lpcm() {
            let valid_bits = self.bits_per_channel > 0 && self.bits_per_channel.is_multiple_of(8);
            let expected_bytes = (self.bits_per_channel / 8)
                .checked_mul(self.channels_per_frame)
                .and_then(|v| v.checked_mul(self.frames_per_packet));
            if !valid_bits
                || self.bytes_per_packet == 0
                || self.frames_per_packet == 0
                || expected_bytes != Some(self.bytes_per_packet)
            {
                return Err(CafSpecError::InvalidLpcmFormat {
                    bytes_per_packet: self.bytes_per_packet,
                    frames_per_packet: self.frames_per_packet,
                    channels_per_frame: self.channels_per_frame,
                    bits_per_channel: self.bits_per_channel,
                });
            }
        }
        Ok(())
    }

    pub fn encode(&self) -> [u8; 32] {
        let mut out = [0u8; CAF_DESC_PAYLOAD_LEN];
        out[0..8].copy_from_slice(&self.sample_rate.to_be_bytes());
        out[8..12].copy_from_slice(&self.format_id);
        out[12..16].copy_from_slice(&self.format_flags.to_be_bytes());
        out[16..20].copy_from_slice(&self.bytes_per_packet.to_be_bytes());
        out[20..24].copy_from_slice(&self.frames_per_packet.to_be_bytes());
        out[24..28].copy_from_slice(&self.channels_per_frame.to_be_bytes());
        out[28..32].copy_from_slice(&self.bits_per_channel.to_be_bytes());
        out
    }

    pub fn is_lpcm(&self) -> bool {
        self.format_id == *b"lpcm"
    }

    pub fn lpcm_is_float(&self) -> bool {
        self.is_lpcm() && (self.format_flags & CAF_LPCM_FLAG_FLOAT) != 0
    }

    pub fn lpcm_is_little_endian(&self) -> bool {
        self.is_lpcm() && (self.format_flags & CAF_LPCM_FLAG_LITTLE_ENDIAN) != 0
    }

    pub fn is_variable_byte_packet(&self) -> bool {
        self.bytes_per_packet == 0
    }

    pub fn is_variable_frame_packet(&self) -> bool {
        self.frames_per_packet == 0
    }

    pub fn requires_packet_table(&self) -> bool {
        self.is_variable_byte_packet() || self.is_variable_frame_packet()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CafPacketTableMode {
    FixedSizeAndFrames {
        bytes_per_packet: u32,
        frames_per_packet: u32,
    },
    VariableBytesFixedFrames {
        frames_per_packet: u32,
    },
    FixedBytesVariableFrames {
        bytes_per_packet: u32,
    },
    VariableBytesAndFrames,
}

impl CafPacketTableMode {
    pub fn from_description(desc: &CafAudioDescription) -> Self {
        match (desc.bytes_per_packet, desc.frames_per_packet) {
            (0, 0) => Self::VariableBytesAndFrames,
            (0, frames_per_packet) => Self::VariableBytesFixedFrames { frames_per_packet },
            (bytes_per_packet, 0) => Self::FixedBytesVariableFrames { bytes_per_packet },
            (bytes_per_packet, frames_per_packet) => Self::FixedSizeAndFrames {
                bytes_per_packet,
                frames_per_packet,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CafPacketTableHeader {
    pub number_packets: u64,
    pub number_valid_frames: u64,
    pub priming_frames: u32,
    pub remainder_frames: u32,
}

impl CafPacketTableHeader {
    pub fn parse(payload: &[u8]) -> Result<Self, CafSpecError> {
        if payload.len() < CAF_PAKT_HEADER_LEN {
            return Err(CafSpecError::BufferTooShort {
                context: "pakt 块头",
                expected: CAF_PAKT_HEADER_LEN,
                actual: payload.len(),
            });
        }
        let number_packets_raw = read_i64_be(payload, 0, "pakt 包数量")?;
        if number_packets_raw < 0 {
            return Err(CafSpecError::InvalidPacketTableHeader(
                "number_packets 不能为负数",
            ));
        }
        let number_valid_frames_raw = read_i64_be(payload, 8, "pakt 有效帧数")?;
        if number_valid_frames_raw < 0 {
            return Err(CafSpecError::InvalidPacketTableHeader(
                "number_valid_frames 不能为负数",
            ));
        }
        let priming_frames_raw = read_i32_be(payload, 16, "pakt 预充帧数")?;
        if priming_frames_raw < 0 {
            return Err(CafSpecError::InvalidPacketTableHeader(
                "priming_frames 不能为负数",
            ));
        }
        let remainder_frames_raw = read_i32_be(payload, 20, "pakt 尾部填充帧数")?;
        if remainder_frames_raw < 0 {
            return Err(CafSpecError::InvalidPacketTableHeader(
                "remainder_frames 不能为负数",
            ));
        }
        Ok(Self {
            number_packets: number_packets_raw as u64,
            number_valid_frames: number_valid_frames_raw as u64,
            priming_frames: priming_frames_raw as u32,
            remainder_frames: remainder_frames_raw as u32,
        })
    }

    pub fn encode(&self) -> Result<[u8; 24], CafSpecError> {
        let number_packets = i64::try_from(self.number_packets)
            .map_err(|_| CafSpecError::InvalidPacketTableHeader("number_packets 超出 i64"))?;
        let number_valid_frames = i64::try_from(self.number_valid_frames)
            .map_err(|_| CafSpecError::InvalidPacketTableHeader("number_valid_frames 超出 i64"))?;
        let priming_frames = i32::try_from(self.priming_frames)
            .map_err(|_| CafSpecError::InvalidPacketTableHeader("priming_frames 超出 i32"))?;
        let remainder_frames = i32::try_from(self.remainder_frames)
            .map_err(|_| CafSpecError::InvalidPacketTableHeader("remainder_frames 超出 i32"))?;
        let mut out = [0u8; CAF_PAKT_HEADER_LEN];
        out[0..8].copy_from_slice(&number_packets.to_be_bytes());
        out[8..16].copy_from_slice(&number_valid_frames.to_be_bytes());
        out[16..20].copy_from_slice(&priming_frames.to_be_bytes());
        out[20..24].copy_from_slice(&remainder_frames.to_be_bytes());
        Ok(out)
    }

    pub fn expected_total_frames(&self) -> Result<u64, CafSpecError> {
        self.number_valid_frames
            .checked_add(u64::from(self.priming_frames))
            .and_then(|v| v.checked_add(u64::from(self.remainder_frames)))
            .ok_or(CafSpecError::ArithmeticOverflow("计算 pakt 预期总帧数"))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CafPacketEntry {
    pub packet_index: u64,
    pub byte_offset: u64,
    pub byte_size: u64,
    pub frame_offset: u64,
    pub frame_count: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CafPacketIndex {
    pub mode: CafPacketTableMode,
    pub header: CafPacketTableHeader,
    pub entries: Vec<CafPacketEntry>,
    pub total_audio_bytes: u64,
    pub total_encoded_frames: u64,
}

impl CafPacketIndex {
    pub fn parse(payload: &[u8], desc: &CafAudioDescription) -> Result<Self, CafSpecError> {
        let header = CafPacketTableHeader::parse(payload)?;
        let mode = CafPacketTableMode::from_description(desc);
        let mut cursor = CAF_PAKT_HEADER_LEN;
        let capacity = usize::try_from(header.number_packets)
            .map_err(|_| CafSpecError::InvalidPacketTableHeader("包数量超出当前平台寻址上限"))?;
        let mut entries = Vec::with_capacity(capacity.min(4096));
        let mut byte_offset = 0u64;
        let mut frame_offset = 0u64;

        for packet_index in 0..header.number_packets {
            let (byte_size, frame_count) = match mode {
                CafPacketTableMode::FixedSizeAndFrames {
                    bytes_per_packet,
                    frames_per_packet,
                } => (u64::from(bytes_per_packet), u64::from(frames_per_packet)),
                CafPacketTableMode::VariableBytesFixedFrames { frames_per_packet } => {
                    let size = decode_varint(payload, &mut cursor)?;
                    (size, u64::from(frames_per_packet))
                }
                CafPacketTableMode::FixedBytesVariableFrames { bytes_per_packet } => {
                    let frames = decode_varint(payload, &mut cursor)?;
                    (u64::from(bytes_per_packet), frames)
                }
                CafPacketTableMode::VariableBytesAndFrames => {
                    let size = decode_varint(payload, &mut cursor)?;
                    let frames = decode_varint(payload, &mut cursor)?;
                    (size, frames)
                }
            };

            let next_byte_offset = byte_offset
                .checked_add(byte_size)
                .ok_or(CafSpecError::ArithmeticOverflow("累加包字节偏移"))?;
            let next_frame_offset = frame_offset
                .checked_add(frame_count)
                .ok_or(CafSpecError::ArithmeticOverflow("累加包帧偏移"))?;

            entries.push(CafPacketEntry {
                packet_index,
                byte_offset,
                byte_size,
                frame_offset,
                frame_count,
            });
            byte_offset = next_byte_offset;
            frame_offset = next_frame_offset;
        }

        if cursor < payload.len() {
            return Err(CafSpecError::TrailingBytesInChunk {
                chunk_type: CHUNK_PAKT,
                remaining: payload.len() - cursor,
            });
        }

        let expected_total = header.expected_total_frames()?;
        if frame_offset != expected_total {
            return Err(CafSpecError::FrameCountMismatch {
                expected: expected_total,
                actual: frame_offset,
            });
        }

        Ok(Self {
            mode,
            header,
            entries,
            total_audio_bytes: byte_offset,
            total_encoded_frames: frame_offset,
        })
    }

    pub fn find_packet_by_frame(&self, frame: u64) -> Option<&CafPacketEntry> {
        if self.entries.is_empty() || frame >= self.total_encoded_frames {
            return None;
        }
        let idx = self
            .entries
            .partition_point(|entry| entry.frame_offset <= frame);
        if idx == 0 {
            return None;
        }
        let entry = &self.entries[idx - 1];
        let end = entry.frame_offset.checked_add(entry.frame_count)?;
        if frame < end { Some(entry) } else { None }
    }

    pub fn find_packet_by_byte_offset(&self, offset: u64) -> Option<&CafPacketEntry> {
        if self.entries.is_empty() || offset >= self.total_audio_bytes {
            return None;
        }
        let idx = self
            .entries
            .partition_point(|entry| entry.byte_offset <= offset);
        if idx == 0 {
            return None;
        }
        let entry = &self.entries[idx - 1];
        let end = entry.byte_offset.checked_add(entry.byte_size)?;
        if offset < end { Some(entry) } else { None }
    }

    pub fn valid_frame_range(&self) -> Result<(u64, u64), CafSpecError> {
        let start = u64::from(self.header.priming_frames);
        let end = start
            .checked_add(self.header.number_valid_frames)
            .ok_or(CafSpecError::ArithmeticOverflow("计算有效帧区间"))?;
        Ok((start, end))
    }
}

pub fn encode_varint(mut value: u64, out: &mut Vec<u8>) {
    let mut stack = [0u8; CAF_MAX_VARINT_BYTES];
    let mut count = 0usize;
    loop {
        stack[count] = (value & 0x7F) as u8;
        value >>= 7;
        count += 1;
        if value == 0 {
            break;
        }
    }
    while count > 0 {
        count -= 1;
        let mut byte = stack[count];
        if count > 0 {
            byte |= 0x80;
        }
        out.push(byte);
    }
}

pub fn decode_varint(bytes: &[u8], cursor: &mut usize) -> Result<u64, CafSpecError> {
    let start = *cursor;
    let mut value = 0u64;
    let mut idx = 0usize;
    loop {
        let pos = start
            .checked_add(idx)
            .ok_or(CafSpecError::ArithmeticOverflow("移动 varint 读取游标"))?;
        let byte = *bytes.get(pos).ok_or(CafSpecError::VarintTruncated)?;
        if idx == 0 && byte == 0x80 {
            return Err(CafSpecError::VarintNonCanonical);
        }
        if (value >> 57) != 0 {
            return Err(CafSpecError::VarintOverflow);
        }
        value = (value << 7) | u64::from(byte & 0x7F);
        idx += 1;
        if (byte & 0x80) == 0 {
            *cursor = start + idx;
            return Ok(value);
        }
        if idx >= CAF_MAX_VARINT_BYTES {
            return Err(CafSpecError::VarintOverflow);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CafChannelDescription {
    pub channel_label: u32,
    pub channel_flags: u32,
    pub coordinates: [f32; 3],
}

impl CafChannelDescription {
    pub fn parse(bytes: &[u8]) -> Result<Self, CafSpecError> {
        if bytes.len() < CAF_CHANNEL_DESC_LEN {
            return Err(CafSpecError::BufferTooShort {
                context: "chan 声道描述项",
                expected: CAF_CHANNEL_DESC_LEN,
                actual: bytes.len(),
            });
        }
        let channel_label = read_u32_be(bytes, 0, "声道标签")?;
        let channel_flags = read_u32_be(bytes, 4, "声道标志")?;
        let c0 = read_f32_be(bytes, 8, "声道坐标 X")?;
        let c1 = read_f32_be(bytes, 12, "声道坐标 Y")?;
        let c2 = read_f32_be(bytes, 16, "声道坐标 Z")?;
        Ok(Self {
            channel_label,
            channel_flags,
            coordinates: [c0, c1, c2],
        })
    }

    pub fn encode(&self) -> [u8; 20] {
        let mut out = [0u8; CAF_CHANNEL_DESC_LEN];
        out[0..4].copy_from_slice(&self.channel_label.to_be_bytes());
        out[4..8].copy_from_slice(&self.channel_flags.to_be_bytes());
        out[8..12].copy_from_slice(&self.coordinates[0].to_be_bytes());
        out[12..16].copy_from_slice(&self.coordinates[1].to_be_bytes());
        out[16..20].copy_from_slice(&self.coordinates[2].to_be_bytes());
        out
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CafChannelLayout {
    pub layout_tag: u32,
    pub channel_bitmap: u32,
    pub descriptions: Vec<CafChannelDescription>,
}

impl CafChannelLayout {
    pub fn parse(payload: &[u8]) -> Result<Self, CafSpecError> {
        if payload.len() < CAF_CHAN_HEADER_LEN {
            return Err(CafSpecError::BufferTooShort {
                context: "chan 块头",
                expected: CAF_CHAN_HEADER_LEN,
                actual: payload.len(),
            });
        }
        let layout_tag = read_u32_be(payload, 0, "chan 布局标签")?;
        let channel_bitmap = read_u32_be(payload, 4, "chan 声道位图")?;
        let desc_count = read_u32_be(payload, 8, "chan 描述项数量")?;
        let desc_count_usize = usize::try_from(desc_count)
            .map_err(|_| CafSpecError::ArithmeticOverflow("转换 chan 描述项数量"))?;
        let expected_len = desc_count_usize
            .checked_mul(CAF_CHANNEL_DESC_LEN)
            .and_then(|v| v.checked_add(CAF_CHAN_HEADER_LEN))
            .ok_or(CafSpecError::ArithmeticOverflow("计算 chan 块长度"))?;
        if payload.len() < expected_len {
            return Err(CafSpecError::BufferTooShort {
                context: "chan 块负载",
                expected: expected_len,
                actual: payload.len(),
            });
        }
        if payload.len() > expected_len {
            return Err(CafSpecError::TrailingBytesInChunk {
                chunk_type: CHUNK_CHAN,
                remaining: payload.len() - expected_len,
            });
        }
        let mut descriptions = Vec::with_capacity(desc_count_usize.min(256));
        for i in 0..desc_count_usize {
            let offset = CAF_CHAN_HEADER_LEN + i * CAF_CHANNEL_DESC_LEN;
            descriptions.push(CafChannelDescription::parse(
                &payload[offset..offset + CAF_CHANNEL_DESC_LEN],
            )?);
        }
        Ok(Self {
            layout_tag,
            channel_bitmap,
            descriptions,
        })
    }

    pub fn declared_channel_count(&self) -> u32 {
        match self.layout_tag {
            LAYOUT_TAG_USE_CHANNEL_DESCRIPTIONS => self.descriptions.len() as u32,
            LAYOUT_TAG_USE_CHANNEL_BITMAP => self.channel_bitmap.count_ones(),
            tag => tag & 0xFFFF,
        }
    }

    pub fn validate_against_description(
        &self,
        desc: &CafAudioDescription,
    ) -> Result<(), CafSpecError> {
        let actual = self.declared_channel_count();
        if actual != desc.channels_per_frame {
            return Err(CafSpecError::ChannelLayoutCountMismatch {
                expected: desc.channels_per_frame,
                actual,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CafLayoutReport {
    pub file_header: CafFileHeader,
    pub description: CafAudioDescription,
    pub packet_index: Option<CafPacketIndex>,
    pub channel_layout: Option<CafChannelLayout>,
    pub data_edit_count: u32,
    pub data_audio_offset: u64,
    pub data_audio_size: Option<u64>,
    pub chunk_spans: BTreeMap<[u8; 4], Vec<CafChunkSpan>>,
    pub present_chunk_types: BTreeSet<[u8; 4]>,
}

pub fn parse_caf_container(bytes: &[u8]) -> Result<CafLayoutReport, CafSpecError> {
    let file_header = CafFileHeader::parse(bytes)?;
    let file_len = bytes.len() as u64;
    let mut offset = CAF_FILE_HEADER_LEN;
    let mut is_first = true;
    let mut chunk_spans: BTreeMap<[u8; 4], Vec<CafChunkSpan>> = BTreeMap::new();
    let mut present_chunk_types: BTreeSet<[u8; 4]> = BTreeSet::new();

    let mut desc_payload: Option<&[u8]> = None;
    let mut pakt_payload: Option<&[u8]> = None;
    let mut chan_payload: Option<&[u8]> = None;
    let mut data_info: Option<(u32, u64, Option<u64>)> = None;

    while offset < bytes.len() {
        let header = CafChunkHeader::parse(&bytes[offset..])?;
        if is_first {
            if header.chunk_type != CHUNK_DESC {
                return Err(CafSpecError::FirstChunkNotDesc(header.chunk_type));
            }
            is_first = false;
        }
        if matches!(
            header.chunk_type,
            CHUNK_DESC | CHUNK_PAKT | CHUNK_CHAN | CHUNK_DATA
        ) && present_chunk_types.contains(&header.chunk_type)
        {
            return Err(CafSpecError::DuplicateSingletonChunk(header.chunk_type));
        }

        let payload_offset = offset
            .checked_add(CAF_CHUNK_HEADER_LEN)
            .ok_or(CafSpecError::ArithmeticOverflow("计算块负载偏移"))?;

        let (payload_size, payload_slice, next_offset) = if header.chunk_size == -1 {
            if header.chunk_type != CHUNK_DATA {
                return Err(CafSpecError::UndeterminedSizeNotTrailingData(
                    header.chunk_type,
                ));
            }
            (None, &bytes[payload_offset..], bytes.len())
        } else {
            let size_u64 = header.chunk_size as u64;
            let end_u64 = (payload_offset as u64)
                .checked_add(size_u64)
                .ok_or(CafSpecError::ArithmeticOverflow("计算块结束偏移"))?;
            if end_u64 > file_len {
                return Err(CafSpecError::ChunkOutOfBounds {
                    chunk_type: header.chunk_type,
                    end: end_u64,
                    file_len,
                });
            }
            let end_usize = usize::try_from(end_u64)
                .map_err(|_| CafSpecError::ArithmeticOverflow("转换块结束偏移"))?;
            (Some(size_u64), &bytes[payload_offset..end_usize], end_usize)
        };

        let span = CafChunkSpan {
            chunk_type: header.chunk_type,
            header_offset: offset as u64,
            payload_offset: payload_offset as u64,
            payload_size,
        };
        chunk_spans.entry(header.chunk_type).or_default().push(span);
        present_chunk_types.insert(header.chunk_type);

        match header.chunk_type {
            CHUNK_DESC => desc_payload = Some(payload_slice),
            CHUNK_PAKT => pakt_payload = Some(payload_slice),
            CHUNK_CHAN => chan_payload = Some(payload_slice),
            CHUNK_DATA => {
                if payload_slice.len() < CAF_DATA_EDIT_COUNT_LEN {
                    return Err(CafSpecError::BufferTooShort {
                        context: "data 块编辑计数",
                        expected: CAF_DATA_EDIT_COUNT_LEN,
                        actual: payload_slice.len(),
                    });
                }
                let edit_count = read_u32_be(payload_slice, 0, "data 块编辑计数")?;
                let audio_offset = (payload_offset as u64)
                    .checked_add(CAF_DATA_EDIT_COUNT_LEN as u64)
                    .ok_or(CafSpecError::ArithmeticOverflow("计算 data 音频偏移"))?;
                let audio_size =
                    payload_size.map(|sz| sz.saturating_sub(CAF_DATA_EDIT_COUNT_LEN as u64));
                data_info = Some((edit_count, audio_offset, audio_size));
            }
            _ => {}
        }

        offset = next_offset;
    }

    let desc_bytes = desc_payload.ok_or(CafSpecError::MissingRequiredChunk(CHUNK_DESC))?;
    let (data_edit_count, data_audio_offset, data_audio_size) =
        data_info.ok_or(CafSpecError::MissingRequiredChunk(CHUNK_DATA))?;

    let description = CafAudioDescription::parse(desc_bytes)?;

    let packet_index = if let Some(pakt_bytes) = pakt_payload {
        Some(CafPacketIndex::parse(pakt_bytes, &description)?)
    } else if description.requires_packet_table() {
        return Err(CafSpecError::MissingRequiredChunk(CHUNK_PAKT));
    } else {
        None
    };

    if let (Some(index), Some(audio_size)) = (&packet_index, data_audio_size)
        && audio_size < index.total_audio_bytes
    {
        return Err(CafSpecError::DataPayloadTooSmall {
            available: audio_size,
            required: index.total_audio_bytes,
        });
    }

    let channel_layout = if let Some(chan_bytes) = chan_payload {
        let layout = CafChannelLayout::parse(chan_bytes)?;
        layout.validate_against_description(&description)?;
        Some(layout)
    } else {
        None
    };

    Ok(CafLayoutReport {
        file_header,
        description,
        packet_index,
        channel_layout,
        data_edit_count,
        data_audio_offset,
        data_audio_size,
        chunk_spans,
        present_chunk_types,
    })
}

fn read_u16_be(bytes: &[u8], offset: usize, context: &'static str) -> Result<u16, CafSpecError> {
    let end = offset
        .checked_add(2)
        .ok_or(CafSpecError::ArithmeticOverflow(context))?;
    let slice = bytes.get(offset..end).ok_or(CafSpecError::BufferTooShort {
        context,
        expected: end,
        actual: bytes.len(),
    })?;
    Ok(u16::from_be_bytes([slice[0], slice[1]]))
}

fn read_u32_be(bytes: &[u8], offset: usize, context: &'static str) -> Result<u32, CafSpecError> {
    let end = offset
        .checked_add(4)
        .ok_or(CafSpecError::ArithmeticOverflow(context))?;
    let slice = bytes.get(offset..end).ok_or(CafSpecError::BufferTooShort {
        context,
        expected: end,
        actual: bytes.len(),
    })?;
    Ok(u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_i32_be(bytes: &[u8], offset: usize, context: &'static str) -> Result<i32, CafSpecError> {
    read_u32_be(bytes, offset, context).map(|v| v as i32)
}

fn read_i64_be(bytes: &[u8], offset: usize, context: &'static str) -> Result<i64, CafSpecError> {
    let end = offset
        .checked_add(8)
        .ok_or(CafSpecError::ArithmeticOverflow(context))?;
    let slice = bytes.get(offset..end).ok_or(CafSpecError::BufferTooShort {
        context,
        expected: end,
        actual: bytes.len(),
    })?;
    Ok(i64::from_be_bytes([
        slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
    ]))
}

fn read_f32_be(bytes: &[u8], offset: usize, context: &'static str) -> Result<f32, CafSpecError> {
    read_u32_be(bytes, offset, context).map(f32::from_bits)
}

fn read_f64_be(bytes: &[u8], offset: usize, context: &'static str) -> Result<f64, CafSpecError> {
    read_i64_be(bytes, offset, context).map(|v| f64::from_bits(v as u64))
}

#[cfg(test)]
mod tests;

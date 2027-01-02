use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const CAF_MAGIC: [u8; 4] = *b"caff";
const CAF_SUPPORTED_VERSION: u16 = 1;
const CAF_SUPPORTED_FLAGS: u16 = 0;
const CAF_FILE_HEADER_LEN: usize = 8;
const CAF_CHUNK_HEADER_LEN: usize = 12;
const CAF_DESC_PAYLOAD_LEN: usize = 32;
const CAF_DATA_EDIT_COUNT_LEN: usize = 4;
const CAF_PAKT_HEADER_LEN: usize = 24;
const CAF_VARINT_MAX_BYTES: usize = 10;

const CHUNK_DESC: [u8; 4] = *b"desc";
const CHUNK_DATA: [u8; 4] = *b"data";
const CHUNK_PAKT: [u8; 4] = *b"pakt";
const FORMAT_LPCM: [u8; 4] = *b"lpcm";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CafValidationError {
    TruncatedFileHeader {
        actual: usize,
    },
    InvalidMagic {
        actual: [u8; 4],
    },
    UnsupportedVersion {
        version: u16,
    },
    InvalidFileFlags {
        flags: u16,
    },
    TruncatedChunkHeader {
        offset: u64,
    },
    NegativeChunkSize {
        chunk_type: [u8; 4],
        size: i64,
    },
    IndefiniteDataChunkNotLast {
        offset: u64,
    },
    ChunkPayloadOverflow {
        chunk_type: [u8; 4],
        offset: u64,
    },
    ChunkOutOfBounds {
        chunk_type: [u8; 4],
        end: u64,
        file_len: u64,
    },
    FirstChunkNotDesc {
        actual: [u8; 4],
    },
    DuplicateChunk {
        chunk_type: [u8; 4],
    },
    MissingDescChunk,
    MissingDataChunk,
    MissingRequiredPacketTable,
    InvalidDescSize {
        actual: usize,
    },
    InvalidSampleRate {
        sample_rate_bits: u64,
    },
    InvalidChannelsPerFrame {
        channels: u32,
    },
    InvalidLpcmLayout {
        bytes_per_packet: u32,
        frames_per_packet: u32,
    },
    InvalidDataSize {
        actual: i64,
    },
    InvalidPacketTableHeaderSize {
        actual: usize,
    },
    NegativePacketCount {
        count: i64,
    },
    NegativeValidFrames {
        frames: i64,
    },
    NegativePrimingFrames {
        frames: i32,
    },
    NegativeRemainderFrames {
        frames: i32,
    },
    VarintTruncated {
        offset: usize,
    },
    VarintOverflow {
        offset: usize,
    },
    PacketCountOverflow,
    PacketByteOffsetOverflow {
        packet_index: usize,
    },
    PacketFrameOffsetOverflow {
        packet_index: usize,
    },
    PacketExceedsDataBounds {
        packet_index: usize,
        packet_end: u64,
        data_size: u64,
    },
    PacketFrameSumMismatch {
        encoded_frames: u64,
        expected_frames: u64,
    },
    TrailingPacketTableBytes {
        remaining: usize,
    },
    FrameOutOfRange {
        frame_index: u64,
        total_valid_frames: u64,
    },
    NonZeroPacketTableBodyForCbr {
        body_len: usize,
    },
    InvalidEntryOrder {
        packet_index: usize,
    },
}

impl CafValidationError {
    pub fn message(&self) -> String {
        match self {
            Self::TruncatedFileHeader { actual } => {
                format!(
                    "CAF 文件头长度不足，实际为 {} 字节，至少需要 8 字节",
                    actual
                )
            }
            Self::InvalidMagic { actual } => {
                format!("CAF 文件魔数无效，实际字节为 {:?}", actual)
            }
            Self::UnsupportedVersion { version } => {
                format!("不支持的 CAF 文件版本 {}，仅支持版本 1", version)
            }
            Self::InvalidFileFlags { flags } => {
                format!("CAF 文件标志位必须为 0，实际为 {}", flags)
            }
            Self::TruncatedChunkHeader { offset } => {
                format!("偏移 {} 处的块头长度不足 12 字节", offset)
            }
            Self::NegativeChunkSize { chunk_type, size } => {
                format!(
                    "块 {:?} 的长度 {} 非法，仅 data 块允许为 -1",
                    chunk_type, size
                )
            }
            Self::IndefiniteDataChunkNotLast { offset } => {
                format!("偏移 {} 处的不定长 data 块必须位于文件末尾", offset)
            }
            Self::ChunkPayloadOverflow { chunk_type, offset } => {
                format!(
                    "偏移 {} 处的块 {:?} 结束位置发生整数溢出",
                    offset, chunk_type
                )
            }
            Self::ChunkOutOfBounds {
                chunk_type,
                end,
                file_len,
            } => {
                format!(
                    "块 {:?} 结束位置 {} 超出文件总长度 {}",
                    chunk_type, end, file_len
                )
            }
            Self::FirstChunkNotDesc { actual } => {
                format!("CAF 首个块必须为 desc 块，实际为 {:?}", actual)
            }
            Self::DuplicateChunk { chunk_type } => {
                format!("检测到重复的唯一块 {:?}", chunk_type)
            }
            Self::MissingDescChunk => String::from("缺少必需的 desc 音频描述块"),
            Self::MissingDataChunk => String::from("缺少必需的 data 音频数据块"),
            Self::MissingRequiredPacketTable => {
                String::from("可变比特率或可变帧长格式缺少必需的 pakt 包表块")
            }
            Self::InvalidDescSize { actual } => {
                format!("desc 块长度必须为 32 字节，实际为 {} 字节", actual)
            }
            Self::InvalidSampleRate { sample_rate_bits } => {
                let sample_rate = f64::from_bits(*sample_rate_bits);
                format!("desc 采样率 {} 非法，必须为有限正数", sample_rate)
            }
            Self::InvalidChannelsPerFrame { channels } => {
                format!("desc 每帧声道数 {} 非法，必须大于 0", channels)
            }
            Self::InvalidLpcmLayout {
                bytes_per_packet,
                frames_per_packet,
            } => {
                format!(
                    "LPCM 格式要求包字节数与每包帧数均大于 0，实际为 bytes_per_packet={}，frames_per_packet={}",
                    bytes_per_packet, frames_per_packet
                )
            }
            Self::InvalidDataSize { actual } => {
                format!("data 块长度 {} 非法，必须为 -1 或不小于 4", actual)
            }
            Self::InvalidPacketTableHeaderSize { actual } => {
                format!(
                    "pakt 包表头长度不足，实际为 {} 字节，至少需要 24 字节",
                    actual
                )
            }
            Self::NegativePacketCount { count } => {
                format!("pakt 包数量 {} 非法，不能为负数", count)
            }
            Self::NegativeValidFrames { frames } => {
                format!("pakt 有效帧数 {} 非法，不能为负数", frames)
            }
            Self::NegativePrimingFrames { frames } => {
                format!("pakt 预热帧数 {} 非法，不能为负数", frames)
            }
            Self::NegativeRemainderFrames { frames } => {
                format!("pakt 尾随帧数 {} 非法，不能为负数", frames)
            }
            Self::VarintTruncated { offset } => {
                format!("pakt 偏移 {} 处的变长整数意外截断", offset)
            }
            Self::VarintOverflow { offset } => {
                format!("pakt 偏移 {} 处的变长整数超过 u64 范围", offset)
            }
            Self::PacketCountOverflow => String::from("pakt 包数量超出当前平台索引范围"),
            Self::PacketByteOffsetOverflow { packet_index } => {
                format!("第 {} 个包计算字节偏移时发生溢出", packet_index)
            }
            Self::PacketFrameOffsetOverflow { packet_index } => {
                format!("第 {} 个包计算帧偏移时发生溢出", packet_index)
            }
            Self::PacketExceedsDataBounds {
                packet_index,
                packet_end,
                data_size,
            } => {
                format!(
                    "第 {} 个包结束偏移 {} 超出 data 音频区大小 {}",
                    packet_index, packet_end, data_size
                )
            }
            Self::PacketFrameSumMismatch {
                encoded_frames,
                expected_frames,
            } => {
                format!(
                    "pakt 编码总帧数 {} 与有效帧加预热帧及尾随帧之和 {} 不一致",
                    encoded_frames, expected_frames
                )
            }
            Self::TrailingPacketTableBytes { remaining } => {
                format!("pakt 包表末尾存在 {} 字节未消费数据", remaining)
            }
            Self::FrameOutOfRange {
                frame_index,
                total_valid_frames,
            } => {
                format!(
                    "请求的帧索引 {} 超出有效帧范围 0..{}",
                    frame_index, total_valid_frames
                )
            }
            Self::NonZeroPacketTableBodyForCbr { body_len } => {
                format!(
                    "恒定字节与恒定帧长格式下 pakt 包表体应为空，实际包含 {} 字节",
                    body_len
                )
            }
            Self::InvalidEntryOrder { packet_index } => {
                format!("第 {} 个包的偏移或帧索引不满足单调递增约束", packet_index)
            }
        }
    }
}

impl fmt::Display for CafValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message())
    }
}

impl std::error::Error for CafValidationError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CafFileHeader {
    pub file_type: [u8; 4],
    pub file_version: u16,
    pub file_flags: u16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CafChunkSpan {
    pub chunk_type: [u8; 4],
    pub header_offset: u64,
    pub payload_offset: u64,
    pub declared_size: i64,
    pub resolved_size: u64,
}

#[derive(Clone, Debug, PartialEq)]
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
    pub fn is_cbr(&self) -> bool {
        self.bytes_per_packet > 0 && self.frames_per_packet > 0
    }

    pub fn is_vbr(&self) -> bool {
        self.bytes_per_packet == 0
    }

    pub fn is_vfp(&self) -> bool {
        self.frames_per_packet == 0
    }

    pub fn requires_packet_table(&self) -> bool {
        self.bytes_per_packet == 0 || self.frames_per_packet == 0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CafDataLayout {
    pub edit_count: u32,
    pub audio_data_offset: u64,
    pub audio_data_size: u64,
    pub is_indefinite: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CafPacketEntry {
    pub index: usize,
    pub byte_offset: u64,
    pub byte_size: u64,
    pub start_frame: u64,
    pub frame_count: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CafFrameLookup {
    pub packet_index: usize,
    pub packet_byte_offset: u64,
    pub packet_byte_size: u64,
    pub frame_offset_in_packet: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CafPacketTable {
    pub number_packets: u64,
    pub number_valid_frames: u64,
    pub priming_frames: u32,
    pub remainder_frames: u32,
    pub total_encoded_frames: u64,
    pub total_packet_bytes: u64,
    pub entries: Vec<CafPacketEntry>,
    pub frame_to_packet: BTreeMap<u64, usize>,
    pub packet_byte_starts: BTreeSet<u64>,
}

impl CafPacketTable {
    pub fn seek_valid_frame(
        &self,
        valid_frame_index: u64,
    ) -> Result<CafFrameLookup, CafValidationError> {
        if valid_frame_index >= self.number_valid_frames {
            return Err(CafValidationError::FrameOutOfRange {
                frame_index: valid_frame_index,
                total_valid_frames: self.number_valid_frames,
            });
        }
        let target_encoded_frame = u64::from(self.priming_frames)
            .checked_add(valid_frame_index)
            .ok_or(CafValidationError::PacketFrameOffsetOverflow { packet_index: 0 })?;

        let (_, &packet_index) = self
            .frame_to_packet
            .range(..=target_encoded_frame)
            .next_back()
            .ok_or(CafValidationError::FrameOutOfRange {
                frame_index: valid_frame_index,
                total_valid_frames: self.number_valid_frames,
            })?;

        let entry = self
            .entries
            .get(packet_index)
            .ok_or(CafValidationError::InvalidEntryOrder { packet_index })?;

        Ok(CafFrameLookup {
            packet_index,
            packet_byte_offset: entry.byte_offset,
            packet_byte_size: entry.byte_size,
            frame_offset_in_packet: target_encoded_frame - entry.start_frame,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct CafValidatedSpec {
    pub header: CafFileHeader,
    pub desc: CafAudioDescription,
    pub data: CafDataLayout,
    pub packet_table: Option<CafPacketTable>,
    pub chunks: Vec<CafChunkSpan>,
}

pub fn parse_file_header(bytes: &[u8]) -> Result<CafFileHeader, CafValidationError> {
    if bytes.len() < CAF_FILE_HEADER_LEN {
        return Err(CafValidationError::TruncatedFileHeader {
            actual: bytes.len(),
        });
    }
    let file_type = [bytes[0], bytes[1], bytes[2], bytes[3]];
    if file_type != CAF_MAGIC {
        return Err(CafValidationError::InvalidMagic { actual: file_type });
    }
    let file_version = u16::from_be_bytes([bytes[4], bytes[5]]);
    if file_version != CAF_SUPPORTED_VERSION {
        return Err(CafValidationError::UnsupportedVersion {
            version: file_version,
        });
    }
    let file_flags = u16::from_be_bytes([bytes[6], bytes[7]]);
    if file_flags != CAF_SUPPORTED_FLAGS {
        return Err(CafValidationError::InvalidFileFlags { flags: file_flags });
    }
    Ok(CafFileHeader {
        file_type,
        file_version,
        file_flags,
    })
}

pub fn parse_desc_payload(payload: &[u8]) -> Result<CafAudioDescription, CafValidationError> {
    if payload.len() != CAF_DESC_PAYLOAD_LEN {
        return Err(CafValidationError::InvalidDescSize {
            actual: payload.len(),
        });
    }
    let sample_rate = f64::from_be_bytes([
        payload[0], payload[1], payload[2], payload[3], payload[4], payload[5], payload[6],
        payload[7],
    ]);
    if !sample_rate.is_finite() || sample_rate <= 0.0 {
        return Err(CafValidationError::InvalidSampleRate {
            sample_rate_bits: sample_rate.to_bits(),
        });
    }
    let format_id = [payload[8], payload[9], payload[10], payload[11]];
    let format_flags = u32::from_be_bytes([payload[12], payload[13], payload[14], payload[15]]);
    let bytes_per_packet = u32::from_be_bytes([payload[16], payload[17], payload[18], payload[19]]);
    let frames_per_packet =
        u32::from_be_bytes([payload[20], payload[21], payload[22], payload[23]]);
    let channels_per_frame =
        u32::from_be_bytes([payload[24], payload[25], payload[26], payload[27]]);
    let bits_per_channel = u32::from_be_bytes([payload[28], payload[29], payload[30], payload[31]]);

    if channels_per_frame == 0 {
        return Err(CafValidationError::InvalidChannelsPerFrame {
            channels: channels_per_frame,
        });
    }
    if format_id == FORMAT_LPCM && (bytes_per_packet == 0 || frames_per_packet == 0) {
        return Err(CafValidationError::InvalidLpcmLayout {
            bytes_per_packet,
            frames_per_packet,
        });
    }

    Ok(CafAudioDescription {
        sample_rate,
        format_id,
        format_flags,
        bytes_per_packet,
        frames_per_packet,
        channels_per_frame,
        bits_per_channel,
    })
}

pub fn decode_caf_varint(data: &[u8], offset: &mut usize) -> Result<u64, CafValidationError> {
    let start_offset = *offset;
    let mut value: u64 = 0;
    for _ in 0..CAF_VARINT_MAX_BYTES {
        let Some(&byte) = data.get(*offset) else {
            return Err(CafValidationError::VarintTruncated { offset: *offset });
        };
        *offset += 1;
        if value > (u64::MAX >> 7) {
            return Err(CafValidationError::VarintOverflow {
                offset: start_offset,
            });
        }
        value = (value << 7) | u64::from(byte & 0x7F);
        if byte & 0x80 == 0 {
            return Ok(value);
        }
    }
    Err(CafValidationError::VarintOverflow {
        offset: start_offset,
    })
}

pub fn encode_caf_varint(mut value: u64, out: &mut Vec<u8>) {
    let mut buf = [0u8; CAF_VARINT_MAX_BYTES];
    let mut idx = CAF_VARINT_MAX_BYTES;
    idx -= 1;
    buf[idx] = (value & 0x7F) as u8;
    value >>= 7;
    while value > 0 {
        idx -= 1;
        buf[idx] = ((value & 0x7F) as u8) | 0x80;
        value >>= 7;
    }
    out.extend_from_slice(&buf[idx..]);
}

pub fn parse_data_layout(
    span: &CafChunkSpan,
    bytes: &[u8],
) -> Result<CafDataLayout, CafValidationError> {
    if span.declared_size != -1 && span.declared_size < CAF_DATA_EDIT_COUNT_LEN as i64 {
        return Err(CafValidationError::InvalidDataSize {
            actual: span.declared_size,
        });
    }
    if span.resolved_size < CAF_DATA_EDIT_COUNT_LEN as u64 {
        return Err(CafValidationError::InvalidDataSize {
            actual: span.resolved_size as i64,
        });
    }
    let start = span.payload_offset as usize;
    let edit_slice = bytes.get(start..start + CAF_DATA_EDIT_COUNT_LEN).ok_or(
        CafValidationError::ChunkOutOfBounds {
            chunk_type: CHUNK_DATA,
            end: span.payload_offset + CAF_DATA_EDIT_COUNT_LEN as u64,
            file_len: bytes.len() as u64,
        },
    )?;
    let edit_count =
        u32::from_be_bytes([edit_slice[0], edit_slice[1], edit_slice[2], edit_slice[3]]);
    Ok(CafDataLayout {
        edit_count,
        audio_data_offset: span.payload_offset + CAF_DATA_EDIT_COUNT_LEN as u64,
        audio_data_size: span.resolved_size - CAF_DATA_EDIT_COUNT_LEN as u64,
        is_indefinite: span.declared_size == -1,
    })
}

pub fn parse_and_validate_packet_table(
    payload: &[u8],
    desc: &CafAudioDescription,
    data_layout: &CafDataLayout,
) -> Result<CafPacketTable, CafValidationError> {
    if payload.len() < CAF_PAKT_HEADER_LEN {
        return Err(CafValidationError::InvalidPacketTableHeaderSize {
            actual: payload.len(),
        });
    }
    let number_packets_raw = i64::from_be_bytes([
        payload[0], payload[1], payload[2], payload[3], payload[4], payload[5], payload[6],
        payload[7],
    ]);
    let number_valid_frames_raw = i64::from_be_bytes([
        payload[8],
        payload[9],
        payload[10],
        payload[11],
        payload[12],
        payload[13],
        payload[14],
        payload[15],
    ]);
    let priming_frames_raw =
        i32::from_be_bytes([payload[16], payload[17], payload[18], payload[19]]);
    let remainder_frames_raw =
        i32::from_be_bytes([payload[20], payload[21], payload[22], payload[23]]);

    if number_packets_raw < 0 {
        return Err(CafValidationError::NegativePacketCount {
            count: number_packets_raw,
        });
    }
    if number_valid_frames_raw < 0 {
        return Err(CafValidationError::NegativeValidFrames {
            frames: number_valid_frames_raw,
        });
    }
    if priming_frames_raw < 0 {
        return Err(CafValidationError::NegativePrimingFrames {
            frames: priming_frames_raw,
        });
    }
    if remainder_frames_raw < 0 {
        return Err(CafValidationError::NegativeRemainderFrames {
            frames: remainder_frames_raw,
        });
    }

    let number_packets = number_packets_raw as u64;
    let number_valid_frames = number_valid_frames_raw as u64;
    let priming_frames = priming_frames_raw as u32;
    let remainder_frames = remainder_frames_raw as u32;

    let packet_count_usize =
        usize::try_from(number_packets).map_err(|_| CafValidationError::PacketCountOverflow)?;
    let body = &payload[CAF_PAKT_HEADER_LEN..];

    if desc.is_cbr() && !body.is_empty() {
        return Err(CafValidationError::NonZeroPacketTableBodyForCbr {
            body_len: body.len(),
        });
    }

    let mut cursor = 0usize;
    let mut entries = Vec::with_capacity(packet_count_usize);
    let mut frame_to_packet = BTreeMap::new();
    let mut packet_byte_starts = BTreeSet::new();

    let mut current_byte_offset = 0u64;
    let mut current_frame = 0u64;

    for packet_index in 0..packet_count_usize {
        let byte_size = if desc.bytes_per_packet == 0 {
            decode_caf_varint(body, &mut cursor)?
        } else {
            u64::from(desc.bytes_per_packet)
        };
        let frame_count = if desc.frames_per_packet == 0 {
            decode_caf_varint(body, &mut cursor)?
        } else {
            u64::from(desc.frames_per_packet)
        };

        let next_byte_offset = current_byte_offset
            .checked_add(byte_size)
            .ok_or(CafValidationError::PacketByteOffsetOverflow { packet_index })?;
        if next_byte_offset > data_layout.audio_data_size {
            return Err(CafValidationError::PacketExceedsDataBounds {
                packet_index,
                packet_end: next_byte_offset,
                data_size: data_layout.audio_data_size,
            });
        }

        let next_frame = current_frame
            .checked_add(frame_count)
            .ok_or(CafValidationError::PacketFrameOffsetOverflow { packet_index })?;

        if packet_index > 0 && current_byte_offset == 0 && byte_size > 0 {
            return Err(CafValidationError::InvalidEntryOrder { packet_index });
        }

        if frame_count > 0 {
            frame_to_packet.insert(current_frame, packet_index);
        }
        if byte_size > 0 {
            packet_byte_starts.insert(current_byte_offset);
        }

        entries.push(CafPacketEntry {
            index: packet_index,
            byte_offset: current_byte_offset,
            byte_size,
            start_frame: current_frame,
            frame_count,
        });

        current_byte_offset = next_byte_offset;
        current_frame = next_frame;
    }

    if cursor != body.len() {
        return Err(CafValidationError::TrailingPacketTableBytes {
            remaining: body.len() - cursor,
        });
    }

    let expected_frames = number_valid_frames
        .checked_add(u64::from(priming_frames))
        .and_then(|sum| sum.checked_add(u64::from(remainder_frames)))
        .ok_or(CafValidationError::PacketFrameOffsetOverflow {
            packet_index: packet_count_usize,
        })?;

    if current_frame != expected_frames {
        return Err(CafValidationError::PacketFrameSumMismatch {
            encoded_frames: current_frame,
            expected_frames,
        });
    }

    Ok(CafPacketTable {
        number_packets,
        number_valid_frames,
        priming_frames,
        remainder_frames,
        total_encoded_frames: current_frame,
        total_packet_bytes: current_byte_offset,
        entries,
        frame_to_packet,
        packet_byte_starts,
    })
}

pub fn validate_caf_bytes(bytes: &[u8]) -> Result<CafValidatedSpec, CafValidationError> {
    let header = parse_file_header(bytes)?;
    let file_len = bytes.len() as u64;
    let mut cursor = CAF_FILE_HEADER_LEN as u64;
    let mut chunks = Vec::new();
    let mut seen_unique = BTreeSet::new();

    let mut desc_span: Option<CafChunkSpan> = None;
    let mut data_span: Option<CafChunkSpan> = None;
    let mut pakt_span: Option<CafChunkSpan> = None;

    while cursor < file_len {
        let header_end = cursor
            .checked_add(CAF_CHUNK_HEADER_LEN as u64)
            .ok_or(CafValidationError::TruncatedChunkHeader { offset: cursor })?;
        if header_end > file_len {
            return Err(CafValidationError::TruncatedChunkHeader { offset: cursor });
        }
        let h_start = cursor as usize;
        let chunk_type = [
            bytes[h_start],
            bytes[h_start + 1],
            bytes[h_start + 2],
            bytes[h_start + 3],
        ];
        let declared_size = i64::from_be_bytes([
            bytes[h_start + 4],
            bytes[h_start + 5],
            bytes[h_start + 6],
            bytes[h_start + 7],
            bytes[h_start + 8],
            bytes[h_start + 9],
            bytes[h_start + 10],
            bytes[h_start + 11],
        ]);
        let payload_offset = header_end;

        if chunks.is_empty() && chunk_type != CHUNK_DESC {
            return Err(CafValidationError::FirstChunkNotDesc { actual: chunk_type });
        }

        let resolved_size = if declared_size == -1 {
            if chunk_type != CHUNK_DATA {
                return Err(CafValidationError::NegativeChunkSize {
                    chunk_type,
                    size: declared_size,
                });
            }
            file_len - payload_offset
        } else if declared_size < 0 {
            return Err(CafValidationError::NegativeChunkSize {
                chunk_type,
                size: declared_size,
            });
        } else {
            declared_size as u64
        };

        let chunk_end = payload_offset.checked_add(resolved_size).ok_or(
            CafValidationError::ChunkPayloadOverflow {
                chunk_type,
                offset: cursor,
            },
        )?;
        if chunk_end > file_len {
            return Err(CafValidationError::ChunkOutOfBounds {
                chunk_type,
                end: chunk_end,
                file_len,
            });
        }

        if declared_size == -1 && chunk_end != file_len {
            return Err(CafValidationError::IndefiniteDataChunkNotLast { offset: cursor });
        }

        if chunk_type == CHUNK_DESC || chunk_type == CHUNK_DATA || chunk_type == CHUNK_PAKT {
            if !seen_unique.insert(chunk_type) {
                return Err(CafValidationError::DuplicateChunk { chunk_type });
            }
        }

        let span = CafChunkSpan {
            chunk_type,
            header_offset: cursor,
            payload_offset,
            declared_size,
            resolved_size,
        };

        if chunk_type == CHUNK_DESC {
            desc_span = Some(span.clone());
        } else if chunk_type == CHUNK_DATA {
            data_span = Some(span.clone());
        } else if chunk_type == CHUNK_PAKT {
            pakt_span = Some(span.clone());
        }

        chunks.push(span);
        cursor = chunk_end;
    }

    let desc_s = desc_span.ok_or(CafValidationError::MissingDescChunk)?;
    let data_s = data_span.ok_or(CafValidationError::MissingDataChunk)?;

    let desc_payload = &bytes
        [desc_s.payload_offset as usize..(desc_s.payload_offset + desc_s.resolved_size) as usize];
    let desc = parse_desc_payload(desc_payload)?;
    let data = parse_data_layout(&data_s, bytes)?;

    let packet_table = match pakt_span {
        Some(pakt_s) => {
            let pakt_payload = &bytes[pakt_s.payload_offset as usize
                ..(pakt_s.payload_offset + pakt_s.resolved_size) as usize];
            Some(parse_and_validate_packet_table(pakt_payload, &desc, &data)?)
        }
        None => {
            if desc.requires_packet_table() {
                return Err(CafValidationError::MissingRequiredPacketTable);
            }
            None
        }
    };

    Ok(CafValidatedSpec {
        header,
        desc,
        data,
        packet_table,
        chunks,
    })
}

#[cfg(test)]
mod tests;

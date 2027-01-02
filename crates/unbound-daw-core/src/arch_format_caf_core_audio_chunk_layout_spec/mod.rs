use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const CAF_MAGIC: [u8; 4] = *b"caff";
const CAF_VERSION_1: u16 = 1;
const CAF_FILE_HEADER_LEN: usize = 8;
const CAF_CHUNK_HEADER_LEN: usize = 12;
const CAF_DESC_LEN: usize = 32;
const CAF_DATA_MIN_LEN: usize = 4;
const CAF_PAKT_HEADER_LEN: usize = 24;
const CAF_CHAN_HEADER_LEN: usize = 12;
const CAF_CHAN_DESC_LEN: usize = 20;

const CHUNK_DESC: [u8; 4] = *b"desc";
const CHUNK_DATA: [u8; 4] = *b"data";
const CHUNK_PAKT: [u8; 4] = *b"pakt";
const CHUNK_CHAN: [u8; 4] = *b"chan";

const LPCM_FORMAT_ID: [u8; 4] = *b"lpcm";
const LPCM_FLAG_IS_FLOAT: u32 = 1;
const LPCM_FLAG_IS_LITTLE_ENDIAN: u32 = 2;

const CHANNEL_LAYOUT_TAG_USE_DESCRIPTIONS: u32 = 0;
const CHANNEL_LAYOUT_TAG_USE_BITMAP: u32 = 0x0001_0000;
const MAX_BER_BYTES: usize = 10;
const MAX_CHANNEL_DESCRIPTIONS: usize = 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CafChunkKind {
    Desc,
    Data,
    Pakt,
    Chan,
    Other([u8; 4]),
}

impl CafChunkKind {
    pub fn from_fourcc(fourcc: [u8; 4]) -> Self {
        match fourcc {
            CHUNK_DESC => Self::Desc,
            CHUNK_DATA => Self::Data,
            CHUNK_PAKT => Self::Pakt,
            CHUNK_CHAN => Self::Chan,
            other => Self::Other(other),
        }
    }

    pub fn fourcc(&self) -> [u8; 4] {
        match self {
            Self::Desc => CHUNK_DESC,
            Self::Data => CHUNK_DATA,
            Self::Pakt => CHUNK_PAKT,
            Self::Chan => CHUNK_CHAN,
            Self::Other(code) => *code,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CafSpecError {
    TruncatedHeader {
        expected: usize,
        actual: usize,
    },
    InvalidMagic {
        found: [u8; 4],
    },
    UnsupportedVersion {
        version: u16,
    },
    NonZeroFileFlags {
        flags: u16,
    },
    TruncatedChunkHeader {
        offset: u64,
        available: usize,
    },
    InvalidChunkSize {
        chunk_type: [u8; 4],
        size: i64,
    },
    UnknownSizeNotAllowed {
        chunk_type: [u8; 4],
    },
    ChunkAfterUnknownSizeData {
        offset: u64,
        chunk_type: [u8; 4],
    },
    ChunkPayloadTruncated {
        chunk_type: [u8; 4],
        offset: u64,
        declared: u64,
        available: u64,
    },
    OffsetOverflow {
        offset: u64,
        delta: u64,
    },
    FirstChunkNotDesc {
        found: [u8; 4],
    },
    MissingDescChunk,
    MissingDataChunk,
    MissingPaktChunk,
    DuplicateChunk {
        chunk_type: [u8; 4],
    },
    InvalidDescSize {
        actual: u64,
    },
    InvalidSampleRate {
        bits: u64,
    },
    ZeroChannelsPerFrame,
    ZeroLpcmBitsPerChannel,
    InvalidDataSize {
        actual: u64,
    },
    InvalidPaktHeaderSize {
        actual: u64,
    },
    NegativePaktCount {
        field: &'static str,
        value: i64,
    },
    NegativePaktFrameOffset {
        field: &'static str,
        value: i32,
    },
    BerOverflow {
        packet_index: u64,
    },
    BerTruncated {
        packet_index: u64,
    },
    PacketCountMismatch {
        declared: u64,
        actual: u64,
    },
    PacketFrameSumMismatch {
        expected_total: u64,
        actual_total: u64,
    },
    PacketByteTotalExceedsData {
        packet_bytes: u64,
        data_bytes: u64,
    },
    InvalidPacketByteLength {
        packet_index: u64,
        value: u64,
    },
    InvalidPacketFrameCount {
        packet_index: u64,
        value: u64,
    },
    StreamAlreadyFinished,
    InvalidChanHeaderSize {
        actual: u64,
    },
    ChannelDescriptionCountOverflow {
        count: u32,
    },
    ChannelDescriptionLimitExceeded {
        count: u32,
        max: usize,
    },
    ChanPayloadSizeMismatch {
        declared: u64,
        expected: u64,
    },
    ChanLayoutCountMismatch {
        tag: u32,
        expected_channels: u32,
        actual_channels: u32,
    },
    ChanBitmapCountMismatch {
        bitmap: u32,
        expected_channels: u32,
        actual_channels: u32,
    },
    ChanDescriptionCountMismatch {
        count: u32,
        expected_channels: u32,
    },
    InvalidChannelCoordinate {
        index: usize,
        axis: usize,
    },
}

fn format_fourcc(code: [u8; 4]) -> String {
    let mut out = String::with_capacity(4);
    for b in code {
        if (0x20..=0x7E).contains(&b) {
            out.push(b as char);
        } else {
            out.push('.');
        }
    }
    out
}

impl fmt::Display for CafSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TruncatedHeader { expected, actual } => {
                write!(
                    f,
                    "CAF 文件头长度不足：需要 {expected} 字节，实际 {actual} 字节"
                )
            }
            Self::InvalidMagic { found } => {
                write!(
                    f,
                    "CAF 文件魔数无效：期望 caff，实际 {}",
                    format_fourcc(*found)
                )
            }
            Self::UnsupportedVersion { version } => {
                write!(f, "不支持的 CAF 文件版本：{version}，当前仅支持版本 1")
            }
            Self::NonZeroFileFlags { flags } => {
                write!(f, "CAF 版本 1 文件头标志位必须为 0，实际为 0x{flags:04x}")
            }
            Self::TruncatedChunkHeader { offset, available } => {
                write!(
                    f,
                    "偏移 {offset} 处 CAF 块头不完整：需要 {CAF_CHUNK_HEADER_LEN} 字节，剩余 {available} 字节"
                )
            }
            Self::InvalidChunkSize { chunk_type, size } => {
                write!(
                    f,
                    "CAF 块 {} 的 64 位长度非法：{size}",
                    format_fourcc(*chunk_type)
                )
            }
            Self::UnknownSizeNotAllowed { chunk_type } => {
                write!(
                    f,
                    "CAF 块 {} 不允许使用 -1 未知流式长度，仅 data 块允许",
                    format_fourcc(*chunk_type)
                )
            }
            Self::ChunkAfterUnknownSizeData { offset, chunk_type } => {
                write!(
                    f,
                    "未知长度 data 块之后不允许再出现块：偏移 {offset} 发现块 {}",
                    format_fourcc(*chunk_type)
                )
            }
            Self::ChunkPayloadTruncated {
                chunk_type,
                offset,
                declared,
                available,
            } => {
                write!(
                    f,
                    "偏移 {offset} 处 CAF 块 {} 载荷被截断：声明 {declared} 字节，剩余 {available} 字节",
                    format_fourcc(*chunk_type)
                )
            }
            Self::OffsetOverflow { offset, delta } => {
                write!(f, "CAF 偏移量计算溢出：基址 {offset}，增量 {delta}")
            }
            Self::FirstChunkNotDesc { found } => {
                write!(
                    f,
                    "CAF 文件的首个块必须为 desc，实际为 {}",
                    format_fourcc(*found)
                )
            }
            Self::MissingDescChunk => write!(f, "CAF 文件缺少必需的 desc 块"),
            Self::MissingDataChunk => write!(f, "CAF 文件缺少必需的 data 块"),
            Self::MissingPaktChunk => {
                write!(f, "可变包大小或可变帧数音频格式缺少必需的 pakt 包表块")
            }
            Self::DuplicateChunk { chunk_type } => {
                write!(
                    f,
                    "CAF 文件包含重复的关键块：{}",
                    format_fourcc(*chunk_type)
                )
            }
            Self::InvalidDescSize { actual } => {
                write!(
                    f,
                    "desc 块长度必须为 {CAF_DESC_LEN} 字节，实际为 {actual} 字节"
                )
            }
            Self::InvalidSampleRate { bits } => {
                write!(
                    f,
                    "desc 块采样率无效（IEEE-754 位模式 0x{bits:016x}），必须为有限正数"
                )
            }
            Self::ZeroChannelsPerFrame => write!(f, "desc 块每帧声道数不能为 0"),
            Self::ZeroLpcmBitsPerChannel => write!(f, "LPCM 格式的每声道位深不能为 0"),
            Self::InvalidDataSize { actual } => {
                write!(
                    f,
                    "data 块长度至少需要 {CAF_DATA_MIN_LEN} 字节以容纳编辑计数，实际为 {actual} 字节"
                )
            }
            Self::InvalidPaktHeaderSize { actual } => {
                write!(
                    f,
                    "pakt 块长度至少需要 {CAF_PAKT_HEADER_LEN} 字节，实际为 {actual} 字节"
                )
            }
            Self::NegativePaktCount { field, value } => {
                write!(f, "pakt 块字段 {field} 不能为负数：{value}")
            }
            Self::NegativePaktFrameOffset { field, value } => {
                write!(f, "pakt 块字段 {field} 不能为负数：{value}")
            }
            Self::BerOverflow { packet_index } => {
                write!(f, "包表索引 {packet_index} 的 BER 变长整数超过 64 位上限")
            }
            Self::BerTruncated { packet_index } => {
                write!(
                    f,
                    "包表索引 {packet_index} 的 BER 变长整数在流结束时仍未完结"
                )
            }
            Self::PacketCountMismatch { declared, actual } => {
                write!(
                    f,
                    "pakt 包数量不一致：头部声明 {declared} 个，实际解码 {actual} 个"
                )
            }
            Self::PacketFrameSumMismatch {
                expected_total,
                actual_total,
            } => {
                write!(
                    f,
                    "pakt 包表帧数总和不一致：期望 {expected_total} 帧，实际累计 {actual_total} 帧"
                )
            }
            Self::PacketByteTotalExceedsData {
                packet_bytes,
                data_bytes,
            } => {
                write!(
                    f,
                    "pakt 包表字节总和（{packet_bytes}）超出 data 块音频载荷大小（{data_bytes}）"
                )
            }
            Self::InvalidPacketByteLength {
                packet_index,
                value,
            } => {
                write!(f, "包表索引 {packet_index} 的字节长度无效：{value}")
            }
            Self::InvalidPacketFrameCount {
                packet_index,
                value,
            } => {
                write!(f, "包表索引 {packet_index} 的帧数无效：{value}")
            }
            Self::StreamAlreadyFinished => write!(f, "流式包表校验器已结束，不能继续写入数据"),
            Self::InvalidChanHeaderSize { actual } => {
                write!(
                    f,
                    "chan 块长度至少需要 {CAF_CHAN_HEADER_LEN} 字节，实际为 {actual} 字节"
                )
            }
            Self::ChannelDescriptionCountOverflow { count } => {
                write!(f, "chan 块声道描述数量（{count}）导致长度计算溢出")
            }
            Self::ChannelDescriptionLimitExceeded { count, max } => {
                write!(f, "chan 块声道描述数量（{count}）超过允许上限 {max}")
            }
            Self::ChanPayloadSizeMismatch { declared, expected } => {
                write!(
                    f,
                    "chan 块长度不匹配：声明 {declared} 字节，按声道描述计算应为 {expected} 字节"
                )
            }
            Self::ChanLayoutCountMismatch {
                tag,
                expected_channels,
                actual_channels,
            } => {
                write!(
                    f,
                    "chan 块布局标签 0x{tag:08x} 的声道数（{actual_channels}）与 desc 声道数（{expected_channels}）不一致"
                )
            }
            Self::ChanBitmapCountMismatch {
                bitmap,
                expected_channels,
                actual_channels,
            } => {
                write!(
                    f,
                    "chan 块声道位图 0x{bitmap:08x} 置位数（{actual_channels}）与 desc 声道数（{expected_channels}）不一致"
                )
            }
            Self::ChanDescriptionCountMismatch {
                count,
                expected_channels,
            } => {
                write!(
                    f,
                    "chan 块声道描述数量（{count}）与 desc 声道数（{expected_channels}）不一致"
                )
            }
            Self::InvalidChannelCoordinate { index, axis } => {
                write!(
                    f,
                    "chan 块第 {index} 个声道描述的第 {axis} 维坐标不是有限浮点数"
                )
            }
        }
    }
}

impl Error for CafSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CafFileHeader {
    pub file_type: [u8; 4],
    pub version: u16,
    pub flags: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CafChunkHeader {
    pub chunk_type: [u8; 4],
    pub kind: CafChunkKind,
    pub raw_size: i64,
    pub header_offset: u64,
    pub payload_offset: u64,
}

impl CafChunkHeader {
    pub fn is_unknown_size(&self) -> bool {
        self.raw_size == -1
    }

    pub fn payload_len(&self) -> Option<u64> {
        if self.raw_size >= 0 {
            Some(self.raw_size as u64)
        } else {
            None
        }
    }

    pub fn next_chunk_offset(&self) -> Result<Option<u64>, CafSpecError> {
        match self.payload_len() {
            Some(len) => {
                self.payload_offset
                    .checked_add(len)
                    .map(Some)
                    .ok_or(CafSpecError::OffsetOverflow {
                        offset: self.payload_offset,
                        delta: len,
                    })
            }
            None => Ok(None),
        }
    }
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
    pub fn is_lpcm(&self) -> bool {
        self.format_id == LPCM_FORMAT_ID
    }

    pub fn is_float_lpcm(&self) -> bool {
        self.is_lpcm() && (self.format_flags & LPCM_FLAG_IS_FLOAT) != 0
    }

    pub fn is_little_endian_lpcm(&self) -> bool {
        self.is_lpcm() && (self.format_flags & LPCM_FLAG_IS_LITTLE_ENDIAN) != 0
    }

    pub fn needs_packet_byte_sizes(&self) -> bool {
        self.bytes_per_packet == 0
    }

    pub fn needs_packet_frame_counts(&self) -> bool {
        self.frames_per_packet == 0
    }

    pub fn requires_packet_table(&self) -> bool {
        self.needs_packet_byte_sizes() || self.needs_packet_frame_counts()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CafDataChunk {
    pub edit_count: u32,
    pub audio_data_offset: u64,
    pub audio_data_len: Option<u64>,
    pub is_streaming_unknown: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CafPacketTableHeader {
    pub number_packets: u64,
    pub number_valid_frames: u64,
    pub priming_frames: u32,
    pub remainder_frames: u32,
}

impl CafPacketTableHeader {
    pub fn expected_total_frames(&self) -> Result<u64, CafSpecError> {
        let with_priming = self
            .number_valid_frames
            .checked_add(u64::from(self.priming_frames))
            .ok_or(CafSpecError::OffsetOverflow {
                offset: self.number_valid_frames,
                delta: u64::from(self.priming_frames),
            })?;
        with_priming
            .checked_add(u64::from(self.remainder_frames))
            .ok_or(CafSpecError::OffsetOverflow {
                offset: with_priming,
                delta: u64::from(self.remainder_frames),
            })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CafPacketEntry {
    pub index: u64,
    pub byte_size: u64,
    pub frame_count: u64,
    pub data_offset: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CafPacketStreamSummary {
    pub packets_decoded: u64,
    pub total_bytes: u64,
    pub total_frames: u64,
    pub number_valid_frames: u64,
    pub priming_frames: u32,
    pub remainder_frames: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CafPacketTableStreamer {
    header: CafPacketTableHeader,
    fixed_bytes_per_packet: Option<u64>,
    fixed_frames_per_packet: Option<u64>,
    ber_accum: u64,
    ber_bytes_read: usize,
    pending_byte_size: Option<u64>,
    expecting_frame_count: bool,
    packets_decoded: u64,
    total_bytes: u64,
    total_frames: u64,
    finished: bool,
}

impl CafPacketTableStreamer {
    pub fn new(header: CafPacketTableHeader, desc: &CafAudioDescription) -> Self {
        let fixed_bytes_per_packet = if desc.bytes_per_packet > 0 {
            Some(u64::from(desc.bytes_per_packet))
        } else {
            None
        };
        let fixed_frames_per_packet = if desc.frames_per_packet > 0 {
            Some(u64::from(desc.frames_per_packet))
        } else {
            None
        };
        Self {
            header,
            fixed_bytes_per_packet,
            fixed_frames_per_packet,
            ber_accum: 0,
            ber_bytes_read: 0,
            pending_byte_size: None,
            expecting_frame_count: false,
            packets_decoded: 0,
            total_bytes: 0,
            total_frames: 0,
            finished: false,
        }
    }

    pub fn packets_decoded(&self) -> u64 {
        self.packets_decoded
    }

    pub fn total_bytes(&self) -> u64 {
        self.total_bytes
    }

    pub fn total_frames(&self) -> u64 {
        self.total_frames
    }

    pub fn push_bytes(&mut self, chunk: &[u8]) -> Result<Vec<CafPacketEntry>, CafSpecError> {
        if self.finished {
            return Err(CafSpecError::StreamAlreadyFinished);
        }
        if self.fixed_bytes_per_packet.is_some() && self.fixed_frames_per_packet.is_some() {
            return Ok(Vec::new());
        }
        let mut entries = Vec::new();
        for &byte in chunk {
            if self.packets_decoded >= self.header.number_packets {
                return Err(CafSpecError::PacketCountMismatch {
                    declared: self.header.number_packets,
                    actual: self.packets_decoded.saturating_add(1),
                });
            }
            if self.ber_bytes_read >= MAX_BER_BYTES {
                return Err(CafSpecError::BerOverflow {
                    packet_index: self.packets_decoded,
                });
            }
            let payload_bits = u64::from(byte & 0x7F);
            let shifted = self
                .ber_accum
                .checked_mul(128)
                .ok_or(CafSpecError::BerOverflow {
                    packet_index: self.packets_decoded,
                })?;
            self.ber_accum =
                shifted
                    .checked_add(payload_bits)
                    .ok_or(CafSpecError::BerOverflow {
                        packet_index: self.packets_decoded,
                    })?;
            self.ber_bytes_read += 1;

            if (byte & 0x80) != 0 {
                continue;
            }

            let decoded = self.ber_accum;
            self.ber_accum = 0;
            self.ber_bytes_read = 0;

            let (byte_size, frame_count) =
                match (self.fixed_bytes_per_packet, self.fixed_frames_per_packet) {
                    (None, Some(fixed_frames)) => (decoded, fixed_frames),
                    (Some(fixed_bytes), None) => (fixed_bytes, decoded),
                    (None, None) => {
                        if !self.expecting_frame_count {
                            self.pending_byte_size = Some(decoded);
                            self.expecting_frame_count = true;
                            continue;
                        }
                        let size = self.pending_byte_size.take().unwrap_or(0);
                        self.expecting_frame_count = false;
                        (size, decoded)
                    }
                    (Some(fixed_bytes), Some(fixed_frames)) => (fixed_bytes, fixed_frames),
                };

            let entry = self.record_packet(byte_size, frame_count)?;
            entries.push(entry);
        }
        Ok(entries)
    }

    fn record_packet(
        &mut self,
        byte_size: u64,
        frame_count: u64,
    ) -> Result<CafPacketEntry, CafSpecError> {
        let index = self.packets_decoded;
        if byte_size == 0 {
            return Err(CafSpecError::InvalidPacketByteLength {
                packet_index: index,
                value: byte_size,
            });
        }
        if frame_count == 0 {
            return Err(CafSpecError::InvalidPacketFrameCount {
                packet_index: index,
                value: frame_count,
            });
        }
        let data_offset = self.total_bytes;
        self.total_bytes =
            self.total_bytes
                .checked_add(byte_size)
                .ok_or(CafSpecError::OffsetOverflow {
                    offset: self.total_bytes,
                    delta: byte_size,
                })?;
        self.total_frames =
            self.total_frames
                .checked_add(frame_count)
                .ok_or(CafSpecError::OffsetOverflow {
                    offset: self.total_frames,
                    delta: frame_count,
                })?;
        self.packets_decoded =
            self.packets_decoded
                .checked_add(1)
                .ok_or(CafSpecError::OffsetOverflow {
                    offset: self.packets_decoded,
                    delta: 1,
                })?;
        Ok(CafPacketEntry {
            index,
            byte_size,
            frame_count,
            data_offset,
        })
    }

    pub fn finish(
        mut self,
        available_audio_bytes: Option<u64>,
    ) -> Result<CafPacketStreamSummary, CafSpecError> {
        if self.finished {
            return Err(CafSpecError::StreamAlreadyFinished);
        }
        self.finished = true;

        if self.ber_bytes_read > 0 || self.expecting_frame_count {
            return Err(CafSpecError::BerTruncated {
                packet_index: self.packets_decoded,
            });
        }

        if let (Some(fixed_bytes), Some(fixed_frames)) =
            (self.fixed_bytes_per_packet, self.fixed_frames_per_packet)
        {
            self.packets_decoded = self.header.number_packets;
            self.total_bytes = self.header.number_packets.checked_mul(fixed_bytes).ok_or(
                CafSpecError::OffsetOverflow {
                    offset: self.header.number_packets,
                    delta: fixed_bytes,
                },
            )?;
            self.total_frames = self.header.number_packets.checked_mul(fixed_frames).ok_or(
                CafSpecError::OffsetOverflow {
                    offset: self.header.number_packets,
                    delta: fixed_frames,
                },
            )?;
        }

        if self.packets_decoded != self.header.number_packets {
            return Err(CafSpecError::PacketCountMismatch {
                declared: self.header.number_packets,
                actual: self.packets_decoded,
            });
        }

        let expected_total_frames = self.header.expected_total_frames()?;
        if expected_total_frames != self.total_frames {
            return Err(CafSpecError::PacketFrameSumMismatch {
                expected_total: expected_total_frames,
                actual_total: self.total_frames,
            });
        }

        if let Some(data_bytes) = available_audio_bytes
            && self.total_bytes > data_bytes
        {
            return Err(CafSpecError::PacketByteTotalExceedsData {
                packet_bytes: self.total_bytes,
                data_bytes,
            });
        }

        Ok(CafPacketStreamSummary {
            packets_decoded: self.packets_decoded,
            total_bytes: self.total_bytes,
            total_frames: self.total_frames,
            number_valid_frames: self.header.number_valid_frames,
            priming_frames: self.header.priming_frames,
            remainder_frames: self.header.remainder_frames,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CafChannelDescription {
    pub label: u32,
    pub flags: u32,
    pub coordinates: [f32; 3],
}

#[derive(Debug, Clone, PartialEq)]
pub struct CafChannelLayout {
    pub layout_tag: u32,
    pub channel_bitmap: u32,
    pub descriptions: Vec<CafChannelDescription>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CafLayoutSummary {
    pub file_header: CafFileHeader,
    pub description: CafAudioDescription,
    pub data: CafDataChunk,
    pub packet_table: Option<CafPacketStreamSummary>,
    pub channel_layout: Option<CafChannelLayout>,
    pub chunk_counts: BTreeMap<[u8; 4], usize>,
    pub seen_order: Vec<CafChunkHeader>,
    pub has_unknown_size_data: bool,
}

fn read_fourcc(bytes: &[u8], offset: usize) -> Option<[u8; 4]> {
    let slice = bytes.get(offset..offset.checked_add(4)?)?;
    Some([slice[0], slice[1], slice[2], slice[3]])
}

fn read_u16_be(bytes: &[u8], offset: usize) -> Option<u16> {
    let slice = bytes.get(offset..offset.checked_add(2)?)?;
    Some(u16::from_be_bytes([slice[0], slice[1]]))
}

fn read_u32_be(bytes: &[u8], offset: usize) -> Option<u32> {
    let slice = bytes.get(offset..offset.checked_add(4)?)?;
    Some(u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_i32_be(bytes: &[u8], offset: usize) -> Option<i32> {
    read_u32_be(bytes, offset).map(|v| i32::from_be_bytes(v.to_be_bytes()))
}

fn read_u64_be(bytes: &[u8], offset: usize) -> Option<u64> {
    let slice = bytes.get(offset..offset.checked_add(8)?)?;
    Some(u64::from_be_bytes([
        slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
    ]))
}

fn read_i64_be(bytes: &[u8], offset: usize) -> Option<i64> {
    read_u64_be(bytes, offset).map(|v| i64::from_be_bytes(v.to_be_bytes()))
}

fn read_f32_be(bytes: &[u8], offset: usize) -> Option<f32> {
    read_u32_be(bytes, offset).map(f32::from_bits)
}

fn read_f64_be(bytes: &[u8], offset: usize) -> Option<f64> {
    read_u64_be(bytes, offset).map(f64::from_bits)
}

pub fn encode_ber_u64(mut value: u64, out: &mut Vec<u8>) {
    let mut stack = [0u8; MAX_BER_BYTES];
    let mut len = 0usize;
    loop {
        let mut byte = (value & 0x7F) as u8;
        if len > 0 {
            byte |= 0x80;
        }
        if len < MAX_BER_BYTES {
            stack[len] = byte;
            len += 1;
        }
        value >>= 7;
        if value == 0 {
            break;
        }
    }
    for idx in (0..len).rev() {
        out.push(stack[idx]);
    }
}

pub fn parse_file_header(bytes: &[u8]) -> Result<CafFileHeader, CafSpecError> {
    if bytes.len() < CAF_FILE_HEADER_LEN {
        return Err(CafSpecError::TruncatedHeader {
            expected: CAF_FILE_HEADER_LEN,
            actual: bytes.len(),
        });
    }
    let file_type = read_fourcc(bytes, 0).ok_or(CafSpecError::TruncatedHeader {
        expected: CAF_FILE_HEADER_LEN,
        actual: bytes.len(),
    })?;
    if file_type != CAF_MAGIC {
        return Err(CafSpecError::InvalidMagic { found: file_type });
    }
    let version = read_u16_be(bytes, 4).ok_or(CafSpecError::TruncatedHeader {
        expected: CAF_FILE_HEADER_LEN,
        actual: bytes.len(),
    })?;
    if version != CAF_VERSION_1 {
        return Err(CafSpecError::UnsupportedVersion { version });
    }
    let flags = read_u16_be(bytes, 6).ok_or(CafSpecError::TruncatedHeader {
        expected: CAF_FILE_HEADER_LEN,
        actual: bytes.len(),
    })?;
    if flags != 0 {
        return Err(CafSpecError::NonZeroFileFlags { flags });
    }
    Ok(CafFileHeader {
        file_type,
        version,
        flags,
    })
}

pub fn parse_chunk_header(bytes: &[u8], offset: u64) -> Result<CafChunkHeader, CafSpecError> {
    if bytes.len() < CAF_CHUNK_HEADER_LEN {
        return Err(CafSpecError::TruncatedChunkHeader {
            offset,
            available: bytes.len(),
        });
    }
    let chunk_type = read_fourcc(bytes, 0).ok_or(CafSpecError::TruncatedChunkHeader {
        offset,
        available: bytes.len(),
    })?;
    let raw_size = read_i64_be(bytes, 4).ok_or(CafSpecError::TruncatedChunkHeader {
        offset,
        available: bytes.len(),
    })?;
    let kind = CafChunkKind::from_fourcc(chunk_type);
    if raw_size < -1 {
        return Err(CafSpecError::InvalidChunkSize {
            chunk_type,
            size: raw_size,
        });
    }
    if raw_size == -1 && kind != CafChunkKind::Data {
        return Err(CafSpecError::UnknownSizeNotAllowed { chunk_type });
    }
    let payload_offset =
        offset
            .checked_add(CAF_CHUNK_HEADER_LEN as u64)
            .ok_or(CafSpecError::OffsetOverflow {
                offset,
                delta: CAF_CHUNK_HEADER_LEN as u64,
            })?;
    Ok(CafChunkHeader {
        chunk_type,
        kind,
        raw_size,
        header_offset: offset,
        payload_offset,
    })
}

pub fn parse_desc_chunk(payload: &[u8]) -> Result<CafAudioDescription, CafSpecError> {
    if payload.len() != CAF_DESC_LEN {
        return Err(CafSpecError::InvalidDescSize {
            actual: payload.len() as u64,
        });
    }
    let sample_rate_bits = read_u64_be(payload, 0).ok_or(CafSpecError::InvalidDescSize {
        actual: payload.len() as u64,
    })?;
    let sample_rate = read_f64_be(payload, 0).ok_or(CafSpecError::InvalidDescSize {
        actual: payload.len() as u64,
    })?;
    if !sample_rate.is_finite() || sample_rate <= 0.0 {
        return Err(CafSpecError::InvalidSampleRate {
            bits: sample_rate_bits,
        });
    }
    let format_id = read_fourcc(payload, 8).ok_or(CafSpecError::InvalidDescSize {
        actual: payload.len() as u64,
    })?;
    let format_flags = read_u32_be(payload, 12).ok_or(CafSpecError::InvalidDescSize {
        actual: payload.len() as u64,
    })?;
    let bytes_per_packet = read_u32_be(payload, 16).ok_or(CafSpecError::InvalidDescSize {
        actual: payload.len() as u64,
    })?;
    let frames_per_packet = read_u32_be(payload, 20).ok_or(CafSpecError::InvalidDescSize {
        actual: payload.len() as u64,
    })?;
    let channels_per_frame = read_u32_be(payload, 24).ok_or(CafSpecError::InvalidDescSize {
        actual: payload.len() as u64,
    })?;
    let bits_per_channel = read_u32_be(payload, 28).ok_or(CafSpecError::InvalidDescSize {
        actual: payload.len() as u64,
    })?;
    if channels_per_frame == 0 {
        return Err(CafSpecError::ZeroChannelsPerFrame);
    }
    if format_id == LPCM_FORMAT_ID && bits_per_channel == 0 {
        return Err(CafSpecError::ZeroLpcmBitsPerChannel);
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

pub fn parse_data_chunk_header(
    payload: &[u8],
    payload_offset: u64,
    declared_size: i64,
) -> Result<CafDataChunk, CafSpecError> {
    if declared_size < -1 {
        return Err(CafSpecError::InvalidChunkSize {
            chunk_type: CHUNK_DATA,
            size: declared_size,
        });
    }
    if payload.len() < CAF_DATA_MIN_LEN {
        return Err(CafSpecError::InvalidDataSize {
            actual: payload.len() as u64,
        });
    }
    let edit_count = read_u32_be(payload, 0).ok_or(CafSpecError::InvalidDataSize {
        actual: payload.len() as u64,
    })?;
    let audio_data_offset = payload_offset.checked_add(CAF_DATA_MIN_LEN as u64).ok_or(
        CafSpecError::OffsetOverflow {
            offset: payload_offset,
            delta: CAF_DATA_MIN_LEN as u64,
        },
    )?;
    let (audio_data_len, is_streaming_unknown) = if declared_size == -1 {
        (Some((payload.len() - CAF_DATA_MIN_LEN) as u64), true)
    } else {
        let declared_u64 = declared_size as u64;
        if declared_u64 < CAF_DATA_MIN_LEN as u64 {
            return Err(CafSpecError::InvalidDataSize {
                actual: declared_u64,
            });
        }
        (Some(declared_u64 - CAF_DATA_MIN_LEN as u64), false)
    };
    Ok(CafDataChunk {
        edit_count,
        audio_data_offset,
        audio_data_len,
        is_streaming_unknown,
    })
}

pub fn parse_pakt_header(payload: &[u8]) -> Result<CafPacketTableHeader, CafSpecError> {
    if payload.len() < CAF_PAKT_HEADER_LEN {
        return Err(CafSpecError::InvalidPaktHeaderSize {
            actual: payload.len() as u64,
        });
    }
    let raw_packets = read_i64_be(payload, 0).ok_or(CafSpecError::InvalidPaktHeaderSize {
        actual: payload.len() as u64,
    })?;
    if raw_packets < 0 {
        return Err(CafSpecError::NegativePaktCount {
            field: "mNumberPackets",
            value: raw_packets,
        });
    }
    let raw_valid_frames = read_i64_be(payload, 8).ok_or(CafSpecError::InvalidPaktHeaderSize {
        actual: payload.len() as u64,
    })?;
    if raw_valid_frames < 0 {
        return Err(CafSpecError::NegativePaktCount {
            field: "mNumberValidFrames",
            value: raw_valid_frames,
        });
    }
    let raw_priming = read_i32_be(payload, 16).ok_or(CafSpecError::InvalidPaktHeaderSize {
        actual: payload.len() as u64,
    })?;
    if raw_priming < 0 {
        return Err(CafSpecError::NegativePaktFrameOffset {
            field: "mPrimingFrames",
            value: raw_priming,
        });
    }
    let raw_remainder = read_i32_be(payload, 20).ok_or(CafSpecError::InvalidPaktHeaderSize {
        actual: payload.len() as u64,
    })?;
    if raw_remainder < 0 {
        return Err(CafSpecError::NegativePaktFrameOffset {
            field: "mRemainderFrames",
            value: raw_remainder,
        });
    }
    Ok(CafPacketTableHeader {
        number_packets: raw_packets as u64,
        number_valid_frames: raw_valid_frames as u64,
        priming_frames: raw_priming as u32,
        remainder_frames: raw_remainder as u32,
    })
}

pub fn parse_chan_chunk(
    payload: &[u8],
    desc: &CafAudioDescription,
) -> Result<CafChannelLayout, CafSpecError> {
    if payload.len() < CAF_CHAN_HEADER_LEN {
        return Err(CafSpecError::InvalidChanHeaderSize {
            actual: payload.len() as u64,
        });
    }
    let layout_tag = read_u32_be(payload, 0).ok_or(CafSpecError::InvalidChanHeaderSize {
        actual: payload.len() as u64,
    })?;
    let channel_bitmap = read_u32_be(payload, 4).ok_or(CafSpecError::InvalidChanHeaderSize {
        actual: payload.len() as u64,
    })?;
    let description_count = read_u32_be(payload, 8).ok_or(CafSpecError::InvalidChanHeaderSize {
        actual: payload.len() as u64,
    })?;

    if description_count as usize > MAX_CHANNEL_DESCRIPTIONS {
        return Err(CafSpecError::ChannelDescriptionLimitExceeded {
            count: description_count,
            max: MAX_CHANNEL_DESCRIPTIONS,
        });
    }

    let desc_bytes = (description_count as u64)
        .checked_mul(CAF_CHAN_DESC_LEN as u64)
        .ok_or(CafSpecError::ChannelDescriptionCountOverflow {
            count: description_count,
        })?;
    let expected_size = (CAF_CHAN_HEADER_LEN as u64).checked_add(desc_bytes).ok_or(
        CafSpecError::ChannelDescriptionCountOverflow {
            count: description_count,
        },
    )?;
    if payload.len() as u64 != expected_size {
        return Err(CafSpecError::ChanPayloadSizeMismatch {
            declared: payload.len() as u64,
            expected: expected_size,
        });
    }

    if layout_tag == CHANNEL_LAYOUT_TAG_USE_DESCRIPTIONS {
        if description_count != desc.channels_per_frame {
            return Err(CafSpecError::ChanDescriptionCountMismatch {
                count: description_count,
                expected_channels: desc.channels_per_frame,
            });
        }
    } else if layout_tag == CHANNEL_LAYOUT_TAG_USE_BITMAP {
        let bit_count = channel_bitmap.count_ones();
        if bit_count != desc.channels_per_frame {
            return Err(CafSpecError::ChanBitmapCountMismatch {
                bitmap: channel_bitmap,
                expected_channels: desc.channels_per_frame,
                actual_channels: bit_count,
            });
        }
    } else {
        let tag_channels = layout_tag & 0xFFFF;
        if tag_channels != desc.channels_per_frame {
            return Err(CafSpecError::ChanLayoutCountMismatch {
                tag: layout_tag,
                expected_channels: desc.channels_per_frame,
                actual_channels: tag_channels,
            });
        }
    }

    let mut descriptions = Vec::with_capacity(description_count as usize);
    for idx in 0..description_count as usize {
        let base = CAF_CHAN_HEADER_LEN + idx * CAF_CHAN_DESC_LEN;
        let label = read_u32_be(payload, base).ok_or(CafSpecError::ChanPayloadSizeMismatch {
            declared: payload.len() as u64,
            expected: expected_size,
        })?;
        let flags =
            read_u32_be(payload, base + 4).ok_or(CafSpecError::ChanPayloadSizeMismatch {
                declared: payload.len() as u64,
                expected: expected_size,
            })?;
        let x = read_f32_be(payload, base + 8).ok_or(CafSpecError::ChanPayloadSizeMismatch {
            declared: payload.len() as u64,
            expected: expected_size,
        })?;
        let y = read_f32_be(payload, base + 12).ok_or(CafSpecError::ChanPayloadSizeMismatch {
            declared: payload.len() as u64,
            expected: expected_size,
        })?;
        let z = read_f32_be(payload, base + 16).ok_or(CafSpecError::ChanPayloadSizeMismatch {
            declared: payload.len() as u64,
            expected: expected_size,
        })?;
        let coordinates = [x, y, z];
        for (axis, coord) in coordinates.iter().enumerate() {
            if !coord.is_finite() {
                return Err(CafSpecError::InvalidChannelCoordinate { index: idx, axis });
            }
        }
        descriptions.push(CafChannelDescription {
            label,
            flags,
            coordinates,
        });
    }

    Ok(CafChannelLayout {
        layout_tag,
        channel_bitmap,
        descriptions,
    })
}

pub fn validate_caf_chunk_catalog(
    headers: &[CafChunkHeader],
) -> Result<BTreeSet<[u8; 4]>, CafSpecError> {
    let first = headers.first().ok_or(CafSpecError::MissingDescChunk)?;
    if first.kind != CafChunkKind::Desc {
        return Err(CafSpecError::FirstChunkNotDesc {
            found: first.chunk_type,
        });
    }

    let mut unique_keys = BTreeSet::new();
    let mut saw_unknown_data = false;

    for header in headers {
        if saw_unknown_data {
            return Err(CafSpecError::ChunkAfterUnknownSizeData {
                offset: header.header_offset,
                chunk_type: header.chunk_type,
            });
        }
        if matches!(
            header.kind,
            CafChunkKind::Desc | CafChunkKind::Data | CafChunkKind::Pakt | CafChunkKind::Chan
        ) && !unique_keys.insert(header.chunk_type)
        {
            return Err(CafSpecError::DuplicateChunk {
                chunk_type: header.chunk_type,
            });
        }
        if header.is_unknown_size() {
            if header.kind != CafChunkKind::Data {
                return Err(CafSpecError::UnknownSizeNotAllowed {
                    chunk_type: header.chunk_type,
                });
            }
            saw_unknown_data = true;
        }
    }

    if !unique_keys.contains(&CHUNK_DATA) {
        return Err(CafSpecError::MissingDataChunk);
    }

    Ok(unique_keys)
}

pub fn parse_caf_container(bytes: &[u8]) -> Result<CafLayoutSummary, CafSpecError> {
    let file_header = parse_file_header(bytes)?;
    let mut cursor = CAF_FILE_HEADER_LEN;
    let mut seen_order = Vec::new();
    let mut chunk_counts = BTreeMap::new();

    let mut description: Option<CafAudioDescription> = None;
    let mut data: Option<CafDataChunk> = None;
    let mut raw_pakt_payload: Option<&[u8]> = None;
    let mut raw_chan_payload: Option<&[u8]> = None;
    let mut has_unknown_size_data = false;

    while cursor < bytes.len() {
        let header = parse_chunk_header(&bytes[cursor..], cursor as u64)?;
        if has_unknown_size_data {
            return Err(CafSpecError::ChunkAfterUnknownSizeData {
                offset: header.header_offset,
                chunk_type: header.chunk_type,
            });
        }

        let payload_start =
            cursor
                .checked_add(CAF_CHUNK_HEADER_LEN)
                .ok_or(CafSpecError::OffsetOverflow {
                    offset: cursor as u64,
                    delta: CAF_CHUNK_HEADER_LEN as u64,
                })?;
        let remaining = bytes.len().saturating_sub(payload_start);

        let payload = if header.is_unknown_size() {
            has_unknown_size_data = true;
            &bytes[payload_start..]
        } else {
            let declared = header.payload_len().unwrap_or(0);
            if declared > remaining as u64 {
                return Err(CafSpecError::ChunkPayloadTruncated {
                    chunk_type: header.chunk_type,
                    offset: header.payload_offset,
                    declared,
                    available: remaining as u64,
                });
            }
            let payload_end = payload_start.checked_add(declared as usize).ok_or(
                CafSpecError::OffsetOverflow {
                    offset: payload_start as u64,
                    delta: declared,
                },
            )?;
            &bytes[payload_start..payload_end]
        };

        let count_entry = chunk_counts.entry(header.chunk_type).or_insert(0usize);
        *count_entry += 1;

        if seen_order.is_empty() && header.kind != CafChunkKind::Desc {
            return Err(CafSpecError::FirstChunkNotDesc {
                found: header.chunk_type,
            });
        }

        match header.kind {
            CafChunkKind::Desc => {
                if description.is_some() {
                    return Err(CafSpecError::DuplicateChunk {
                        chunk_type: header.chunk_type,
                    });
                }
                description = Some(parse_desc_chunk(payload)?);
            }
            CafChunkKind::Data => {
                if data.is_some() {
                    return Err(CafSpecError::DuplicateChunk {
                        chunk_type: header.chunk_type,
                    });
                }
                data = Some(parse_data_chunk_header(
                    payload,
                    header.payload_offset,
                    header.raw_size,
                )?);
            }
            CafChunkKind::Pakt => {
                if raw_pakt_payload.is_some() {
                    return Err(CafSpecError::DuplicateChunk {
                        chunk_type: header.chunk_type,
                    });
                }
                raw_pakt_payload = Some(payload);
            }
            CafChunkKind::Chan => {
                if raw_chan_payload.is_some() {
                    return Err(CafSpecError::DuplicateChunk {
                        chunk_type: header.chunk_type,
                    });
                }
                raw_chan_payload = Some(payload);
            }
            CafChunkKind::Other(_) => {}
        }

        seen_order.push(header);

        if header.is_unknown_size() {
            break;
        }
        cursor = payload_start + payload.len();
    }

    let _catalog = validate_caf_chunk_catalog(&seen_order)?;
    let desc = description.ok_or(CafSpecError::MissingDescChunk)?;
    let data_chunk = data.ok_or(CafSpecError::MissingDataChunk)?;

    let packet_table = match raw_pakt_payload {
        Some(payload) => {
            let pakt_header = parse_pakt_header(payload)?;
            let mut streamer = CafPacketTableStreamer::new(pakt_header, &desc);
            let _entries = streamer.push_bytes(&payload[CAF_PAKT_HEADER_LEN..])?;
            Some(streamer.finish(data_chunk.audio_data_len)?)
        }
        None => {
            if desc.requires_packet_table() {
                return Err(CafSpecError::MissingPaktChunk);
            }
            None
        }
    };

    let channel_layout = match raw_chan_payload {
        Some(payload) => Some(parse_chan_chunk(payload, &desc)?),
        None => None,
    };

    Ok(CafLayoutSummary {
        file_header,
        description: desc,
        data: data_chunk,
        packet_table,
        channel_layout,
        chunk_counts,
        seen_order,
        has_unknown_size_data,
    })
}

#[cfg(test)]
mod tests;

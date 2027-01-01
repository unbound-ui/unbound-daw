use std::collections::BTreeMap;
use std::fmt;

const CAF_FILE_MAGIC: [u8; 4] = *b"caff";
const CAF_FILE_VERSION_V1: u16 = 1;
const CAF_FILE_FLAGS_V1: u16 = 0;
const CAF_FILE_HEADER_LEN: usize = 8;
const CAF_CHUNK_HEADER_LEN: usize = 12;
const CAF_DESC_PAYLOAD_LEN: usize = 32;
const CAF_DATA_EDIT_COUNT_LEN: usize = 4;
const CAF_PAKT_HEADER_LEN: usize = 24;
const CAF_CHAN_HEADER_LEN: usize = 12;
const CAF_CHAN_DESC_LEN: usize = 20;
const CAF_UNKNOWN_CHUNK_SIZE: i64 = -1;

const FOURCC_DESC: [u8; 4] = *b"desc";
const FOURCC_DATA: [u8; 4] = *b"data";
const FOURCC_PAKT: [u8; 4] = *b"pakt";
const FOURCC_CHAN: [u8; 4] = *b"chan";
const FOURCC_INFO: [u8; 4] = *b"info";
const FOURCC_FREE: [u8; 4] = *b"free";

const FORMAT_LPCM: [u8; 4] = *b"lpcm";
const FORMAT_ALAC: [u8; 4] = *b"alac";
const FORMAT_AAC: [u8; 4] = *b"aac ";

const LPCM_FLAG_IS_FLOAT: u32 = 0x0000_0001;
const LPCM_FLAG_IS_LITTLE_ENDIAN: u32 = 0x0000_0002;
const LPCM_KNOWN_FLAGS_MASK: u32 = LPCM_FLAG_IS_FLOAT | LPCM_FLAG_IS_LITTLE_ENDIAN;

const LAYOUT_TAG_USE_CHANNEL_DESCRIPTIONS: u32 = 0x0000_0000;
const LAYOUT_TAG_USE_CHANNEL_BITMAP: u32 = 0x0001_0000;
const LAYOUT_TAG_MONO: u32 = 0x0064_0001;
const LAYOUT_TAG_STEREO: u32 = 0x0065_0002;
const LAYOUT_TAG_STEREO_HEADPHONES: u32 = 0x0066_0002;
const LAYOUT_TAG_QUADRAPHONIC: u32 = 0x006C_0004;
const LAYOUT_TAG_SURROUND_5_1: u32 = 0x0079_0006;
const LAYOUT_TAG_SURROUND_7_1: u32 = 0x0080_0008;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CafSpecError {
    InputTooShort {
        context: &'static str,
        expected_min: usize,
        actual: usize,
    },
    InvalidFileMagic([u8; 4]),
    UnsupportedFileVersion(u16),
    NonZeroFileFlags(u16),
    InvalidChunkSize {
        chunk_type: [u8; 4],
        size: i64,
    },
    UnknownSizeChunkNotAtEnd {
        chunk_type: [u8; 4],
        offset: usize,
    },
    UnknownSizeNotAllowedForChunk([u8; 4]),
    ChunkPayloadTruncated {
        chunk_type: [u8; 4],
        declared: usize,
        available: usize,
    },
    MissingDescChunk,
    DescChunkNotFirst {
        first_chunk: [u8; 4],
    },
    DuplicateChunk([u8; 4]),
    MissingDataChunk,
    InvalidDescPayloadLength(usize),
    InvalidSampleRate,
    InvalidChannelCount(u32),
    InvalidBitsPerChannel(u32),
    InvalidLpcmFormatFlags(u32),
    InvalidLpcmFloatBitDepth(u32),
    InconsistentLpcmPacketGeometry {
        bytes_per_packet: u32,
        frames_per_packet: u32,
        channels_per_frame: u32,
        bits_per_channel: u32,
    },
    InvalidDataChunkLength(usize),
    InvalidPacketTableHeader {
        field: &'static str,
        value: i64,
    },
    PacketTableRequired,
    VlqTruncated,
    VlqOverflow,
    VlqNonCanonicalLeadingZero,
    PacketTableTrailingBytes(usize),
    PacketBytesExceedData {
        table_total_bytes: u64,
        data_audio_bytes: usize,
    },
    PacketFrameCountMismatch {
        declared_valid: u64,
        priming: u64,
        remainder: u64,
        packet_sum_frames: u64,
    },
    InvalidChannelLayoutLength {
        expected: usize,
        actual: usize,
    },
    ChannelCountMismatch {
        desc_channels: u32,
        chan_channels: u32,
    },
    InvalidChannelBitmapZero,
    InfoMissingNullTerminator {
        entry_index: usize,
    },
    InfoInvalidUtf8 {
        entry_index: usize,
    },
    InfoEmptyKey {
        entry_index: usize,
    },
    InfoDuplicateKey(String),
    InfoTrailingBytes(usize),
    InfoKeyOrValueContainsNull(String),
    NumericOverflow(&'static str),
}

impl fmt::Display for CafSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InputTooShort {
                context,
                expected_min,
                actual,
            } => write!(
                f,
                "{context}长度不足：至少需要 {expected_min} 字节，实际仅 {actual} 字节"
            ),
            Self::InvalidFileMagic(magic) => write!(
                f,
                "CAF 文件魔数无效：期望 caff，实际为 {:02X} {:02X} {:02X} {:02X}",
                magic[0], magic[1], magic[2], magic[3]
            ),
            Self::UnsupportedFileVersion(version) => {
                write!(f, "不支持的 CAF 文件版本：期望 1，实际为 {version}")
            }
            Self::NonZeroFileFlags(flags) => {
                write!(f, "CAF v1 文件保留标志必须为 0，实际为 0x{flags:04X}")
            }
            Self::InvalidChunkSize { chunk_type, size } => write!(
                f,
                "块 {} 的声明长度非法：{}（仅允许 >= 0 或 -1）",
                format_fourcc(*chunk_type),
                size
            ),
            Self::UnknownSizeChunkNotAtEnd { chunk_type, offset } => write!(
                f,
                "块 {}（偏移 {offset}）声明未知长度 -1，但不是文件末尾块",
                format_fourcc(*chunk_type)
            ),
            Self::UnknownSizeNotAllowedForChunk(chunk_type) => write!(
                f,
                "块 {} 不允许声明未知长度 -1，仅末尾 data 块支持流式未知长度",
                format_fourcc(*chunk_type)
            ),
            Self::ChunkPayloadTruncated {
                chunk_type,
                declared,
                available,
            } => write!(
                f,
                "块 {} 负载被截断：声明 {declared} 字节，剩余仅 {available} 字节",
                format_fourcc(*chunk_type)
            ),
            Self::MissingDescChunk => write!(f, "CAF 容器缺少必需的 desc 音频描述块"),
            Self::DescChunkNotFirst { first_chunk } => write!(
                f,
                "CAF v1 规范要求首个块必须为 desc，实际首个块为 {}",
                format_fourcc(*first_chunk)
            ),
            Self::DuplicateChunk(chunk_type) => {
                write!(
                    f,
                    "CAF 容器中不允许重复出现 {} 块",
                    format_fourcc(*chunk_type)
                )
            }
            Self::MissingDataChunk => write!(f, "CAF 容器缺少必需的 data 音频数据块"),
            Self::InvalidDescPayloadLength(actual) => {
                write!(f, "desc 块负载长度必须固定为 32 字节，实际为 {actual} 字节")
            }
            Self::InvalidSampleRate => write!(f, "desc 块采样率非法：必须为有限正浮点数"),
            Self::InvalidChannelCount(ch) => write!(f, "desc 块声道数非法：{ch}（必须大于 0）"),
            Self::InvalidBitsPerChannel(bits) => {
                write!(f, "desc 块每声道位深非法：{bits}（LPCM 必须大于 0）")
            }
            Self::InvalidLpcmFormatFlags(flags) => {
                write!(f, "LPCM 格式标志包含未定义位：0x{flags:08X}")
            }
            Self::InvalidLpcmFloatBitDepth(bits) => {
                write!(f, "浮点 LPCM 仅支持 32 或 64 位深，实际为 {bits} 位")
            }
            Self::InconsistentLpcmPacketGeometry {
                bytes_per_packet,
                frames_per_packet,
                channels_per_frame,
                bits_per_channel,
            } => write!(
                f,
                "LPCM 包几何参数不一致：每包 {bytes_per_packet} 字节、每包 {frames_per_packet} 帧、{channels_per_frame} 声道、{bits_per_channel} 位深"
            ),
            Self::InvalidDataChunkLength(actual) => write!(
                f,
                "data 块负载长度不足：至少需要 4 字节 editCount，实际为 {actual} 字节"
            ),
            Self::InvalidPacketTableHeader { field, value } => {
                write!(f, "pakt 块头字段 {field} 不能为负数：{value}")
            }
            Self::PacketTableRequired => {
                write!(f, "变长音频格式（每包字节或帧数为 0）必须提供 pakt 包表块")
            }
            Self::VlqTruncated => write!(f, "pakt 块中的 VLQ 变长整数在结束前被截断"),
            Self::VlqOverflow => write!(f, "pakt 块中的 VLQ 变长整数超出 64 位无符号整数范围"),
            Self::VlqNonCanonicalLeadingZero => {
                write!(f, "pakt 块中的 VLQ 变长整数包含非规范冗余前导零字节 0x80")
            }
            Self::PacketTableTrailingBytes(rem) => {
                write!(f, "pakt 块解析完成后仍残留 {rem} 字节未消费数据")
            }
            Self::PacketBytesExceedData {
                table_total_bytes,
                data_audio_bytes,
            } => write!(
                f,
                "pakt 块声明的总包字节数 {table_total_bytes} 超过 data 块实际音频字节数 {data_audio_bytes}"
            ),
            Self::PacketFrameCountMismatch {
                declared_valid,
                priming,
                remainder,
                packet_sum_frames,
            } => write!(
                f,
                "pakt 块帧数校验失败：有效帧 {declared_valid} + 预热帧 {priming} + 余量帧 {remainder} 与包总帧数 {packet_sum_frames} 不一致"
            ),
            Self::InvalidChannelLayoutLength { expected, actual } => write!(
                f,
                "chan 块长度不匹配：期望 {expected} 字节，实际 {actual} 字节"
            ),
            Self::ChannelCountMismatch {
                desc_channels,
                chan_channels,
            } => write!(
                f,
                "chan 块声明的声道数 {chan_channels} 与 desc 块声道数 {desc_channels} 不一致"
            ),
            Self::InvalidChannelBitmapZero => {
                write!(f, "chan 块采用声道位图标签时，声道位图不能为 0")
            }
            Self::InfoMissingNullTerminator { entry_index } => {
                write!(f, "info 块第 {entry_index} 条元数据缺少空字节终止符")
            }
            Self::InfoInvalidUtf8 { entry_index } => {
                write!(f, "info 块第 {entry_index} 条元数据不是合法的 UTF-8 字符串")
            }
            Self::InfoEmptyKey { entry_index } => {
                write!(f, "info 块第 {entry_index} 条元数据的键名不能为空")
            }
            Self::InfoDuplicateKey(key) => {
                write!(f, "info 块中存在重复的元数据键：{key}")
            }
            Self::InfoTrailingBytes(rem) => {
                write!(f, "info 块解析完成后仍残留 {rem} 字节未消费数据")
            }
            Self::InfoKeyOrValueContainsNull(key) => {
                write!(f, "info 块键或值不能包含空字节：{key}")
            }
            Self::NumericOverflow(context) => write!(f, "{context}发生整数溢出"),
        }
    }
}

impl std::error::Error for CafSpecError {}

fn format_fourcc(bytes: [u8; 4]) -> String {
    let mut out = String::with_capacity(4);
    for b in bytes {
        if (0x20..=0x7E).contains(&b) {
            out.push(b as char);
        } else {
            out.push('?');
        }
    }
    out
}

fn read_array_4(
    bytes: &[u8],
    offset: usize,
    context: &'static str,
) -> Result<[u8; 4], CafSpecError> {
    let end = offset
        .checked_add(4)
        .ok_or(CafSpecError::NumericOverflow(context))?;
    if bytes.len() < end {
        return Err(CafSpecError::InputTooShort {
            context,
            expected_min: end,
            actual: bytes.len(),
        });
    }
    Ok([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ])
}

fn read_u16_be(bytes: &[u8], offset: usize, context: &'static str) -> Result<u16, CafSpecError> {
    let end = offset
        .checked_add(2)
        .ok_or(CafSpecError::NumericOverflow(context))?;
    if bytes.len() < end {
        return Err(CafSpecError::InputTooShort {
            context,
            expected_min: end,
            actual: bytes.len(),
        });
    }
    Ok(u16::from_be_bytes([bytes[offset], bytes[offset + 1]]))
}

fn read_u32_be(bytes: &[u8], offset: usize, context: &'static str) -> Result<u32, CafSpecError> {
    Ok(u32::from_be_bytes(read_array_4(bytes, offset, context)?))
}

fn read_i32_be(bytes: &[u8], offset: usize, context: &'static str) -> Result<i32, CafSpecError> {
    Ok(i32::from_be_bytes(read_array_4(bytes, offset, context)?))
}

fn read_f32_be(bytes: &[u8], offset: usize, context: &'static str) -> Result<f32, CafSpecError> {
    Ok(f32::from_be_bytes(read_array_4(bytes, offset, context)?))
}

fn read_i64_be(bytes: &[u8], offset: usize, context: &'static str) -> Result<i64, CafSpecError> {
    let end = offset
        .checked_add(8)
        .ok_or(CafSpecError::NumericOverflow(context))?;
    if bytes.len() < end {
        return Err(CafSpecError::InputTooShort {
            context,
            expected_min: end,
            actual: bytes.len(),
        });
    }
    Ok(i64::from_be_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
        bytes[offset + 4],
        bytes[offset + 5],
        bytes[offset + 6],
        bytes[offset + 7],
    ]))
}

fn read_f64_be(bytes: &[u8], offset: usize, context: &'static str) -> Result<f64, CafSpecError> {
    let end = offset
        .checked_add(8)
        .ok_or(CafSpecError::NumericOverflow(context))?;
    if bytes.len() < end {
        return Err(CafSpecError::InputTooShort {
            context,
            expected_min: end,
            actual: bytes.len(),
        });
    }
    Ok(f64::from_be_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
        bytes[offset + 4],
        bytes[offset + 5],
        bytes[offset + 6],
        bytes[offset + 7],
    ]))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CafFileHeader {
    pub file_type: [u8; 4],
    pub file_version: u16,
    pub file_flags: u16,
}

impl CafFileHeader {
    pub fn magic_bytes() -> [u8; 4] {
        CAF_FILE_MAGIC
    }

    pub fn header_len() -> usize {
        CAF_FILE_HEADER_LEN
    }

    pub fn new_v1() -> Self {
        Self {
            file_type: CAF_FILE_MAGIC,
            file_version: CAF_FILE_VERSION_V1,
            file_flags: CAF_FILE_FLAGS_V1,
        }
    }

    pub fn validate(&self) -> Result<(), CafSpecError> {
        if self.file_type != CAF_FILE_MAGIC {
            return Err(CafSpecError::InvalidFileMagic(self.file_type));
        }
        if self.file_version != CAF_FILE_VERSION_V1 {
            return Err(CafSpecError::UnsupportedFileVersion(self.file_version));
        }
        if self.file_flags != CAF_FILE_FLAGS_V1 {
            return Err(CafSpecError::NonZeroFileFlags(self.file_flags));
        }
        Ok(())
    }

    pub fn parse(bytes: &[u8]) -> Result<Self, CafSpecError> {
        if bytes.len() < CAF_FILE_HEADER_LEN {
            return Err(CafSpecError::InputTooShort {
                context: "CAF 文件头",
                expected_min: CAF_FILE_HEADER_LEN,
                actual: bytes.len(),
            });
        }
        let header = Self {
            file_type: read_array_4(bytes, 0, "CAF 文件头魔数")?,
            file_version: read_u16_be(bytes, 4, "CAF 文件头版本")?,
            file_flags: read_u16_be(bytes, 6, "CAF 文件头标志")?,
        };
        header.validate()?;
        Ok(header)
    }

    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), CafSpecError> {
        self.validate()?;
        out.extend_from_slice(&self.file_type);
        out.extend_from_slice(&self.file_version.to_be_bytes());
        out.extend_from_slice(&self.file_flags.to_be_bytes());
        Ok(())
    }

    pub fn to_bytes(&self) -> Result<[u8; 8], CafSpecError> {
        self.validate()?;
        let v = self.file_version.to_be_bytes();
        let fl = self.file_flags.to_be_bytes();
        Ok([
            self.file_type[0],
            self.file_type[1],
            self.file_type[2],
            self.file_type[3],
            v[0],
            v[1],
            fl[0],
            fl[1],
        ])
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CafChunkType {
    Desc,
    Data,
    Pakt,
    Chan,
    Info,
    Free,
    Unknown([u8; 4]),
}

impl CafChunkType {
    pub fn from_fourcc(fourcc: [u8; 4]) -> Self {
        match fourcc {
            FOURCC_DESC => Self::Desc,
            FOURCC_DATA => Self::Data,
            FOURCC_PAKT => Self::Pakt,
            FOURCC_CHAN => Self::Chan,
            FOURCC_INFO => Self::Info,
            FOURCC_FREE => Self::Free,
            other => Self::Unknown(other),
        }
    }

    pub fn to_fourcc(self) -> [u8; 4] {
        match self {
            Self::Desc => FOURCC_DESC,
            Self::Data => FOURCC_DATA,
            Self::Pakt => FOURCC_PAKT,
            Self::Chan => FOURCC_CHAN,
            Self::Info => FOURCC_INFO,
            Self::Free => FOURCC_FREE,
            Self::Unknown(other) => other,
        }
    }

    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::Desc => "音频描述块 (desc)",
            Self::Data => "音频数据块 (data)",
            Self::Pakt => "包表块 (pakt)",
            Self::Chan => "声道布局块 (chan)",
            Self::Info => "元数据信息块 (info)",
            Self::Free => "空闲填充块 (free)",
            Self::Unknown(_) => "未知扩展块",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CafChunkHeader {
    pub chunk_type: CafChunkType,
    pub chunk_size: i64,
}

impl CafChunkHeader {
    pub fn header_len() -> usize {
        CAF_CHUNK_HEADER_LEN
    }

    pub fn unknown_size_sentinel() -> i64 {
        CAF_UNKNOWN_CHUNK_SIZE
    }

    pub fn is_unknown_size(&self) -> bool {
        self.chunk_size == CAF_UNKNOWN_CHUNK_SIZE
    }

    pub fn parse(bytes: &[u8]) -> Result<Self, CafSpecError> {
        if bytes.len() < CAF_CHUNK_HEADER_LEN {
            return Err(CafSpecError::InputTooShort {
                context: "CAF 块头",
                expected_min: CAF_CHUNK_HEADER_LEN,
                actual: bytes.len(),
            });
        }
        let raw_type = read_array_4(bytes, 0, "CAF 块类型")?;
        let size = read_i64_be(bytes, 4, "CAF 块长度")?;
        if size < CAF_UNKNOWN_CHUNK_SIZE {
            return Err(CafSpecError::InvalidChunkSize {
                chunk_type: raw_type,
                size,
            });
        }
        Ok(Self {
            chunk_type: CafChunkType::from_fourcc(raw_type),
            chunk_size: size,
        })
    }

    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), CafSpecError> {
        if self.chunk_size < CAF_UNKNOWN_CHUNK_SIZE {
            return Err(CafSpecError::InvalidChunkSize {
                chunk_type: self.chunk_type.to_fourcc(),
                size: self.chunk_size,
            });
        }
        out.extend_from_slice(&self.chunk_type.to_fourcc());
        out.extend_from_slice(&self.chunk_size.to_be_bytes());
        Ok(())
    }

    pub fn to_bytes(&self) -> Result<[u8; 12], CafSpecError> {
        let mut buf = Vec::with_capacity(CAF_CHUNK_HEADER_LEN);
        self.encode(&mut buf)?;
        Ok([
            buf[0], buf[1], buf[2], buf[3], buf[4], buf[5], buf[6], buf[7], buf[8], buf[9],
            buf[10], buf[11],
        ])
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CafChunkDirectoryEntry {
    pub chunk_type: CafChunkType,
    pub header_offset: usize,
    pub payload_offset: usize,
    pub declared_size: i64,
    pub payload_len: usize,
    pub is_streaming_unknown_size: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CafChunkDirectory {
    pub header: CafFileHeader,
    pub entries: Vec<CafChunkDirectoryEntry>,
}

impl CafChunkDirectory {
    pub fn parse(bytes: &[u8]) -> Result<Self, CafSpecError> {
        let header = CafFileHeader::parse(bytes)?;
        let mut cursor = CAF_FILE_HEADER_LEN;
        let mut entries = Vec::new();
        let mut seen_unknown_size = false;

        while cursor < bytes.len() {
            if seen_unknown_size {
                if let Some(prev) = entries.last() {
                    let prev_entry: &CafChunkDirectoryEntry = prev;
                    return Err(CafSpecError::UnknownSizeChunkNotAtEnd {
                        chunk_type: prev_entry.chunk_type.to_fourcc(),
                        offset: prev_entry.header_offset,
                    });
                }
            }
            let chunk_header = CafChunkHeader::parse(&bytes[cursor..])?;
            let payload_offset = cursor
                .checked_add(CAF_CHUNK_HEADER_LEN)
                .ok_or(CafSpecError::NumericOverflow("块负载偏移"))?;

            let (payload_len, is_streaming_unknown_size) = if chunk_header.is_unknown_size() {
                if chunk_header.chunk_type != CafChunkType::Data {
                    return Err(CafSpecError::UnknownSizeNotAllowedForChunk(
                        chunk_header.chunk_type.to_fourcc(),
                    ));
                }
                seen_unknown_size = true;
                (bytes.len() - payload_offset, true)
            } else {
                let declared = usize::try_from(chunk_header.chunk_size)
                    .map_err(|_| CafSpecError::NumericOverflow("块声明长度转换"))?;
                let available = bytes.len() - payload_offset;
                if declared > available {
                    return Err(CafSpecError::ChunkPayloadTruncated {
                        chunk_type: chunk_header.chunk_type.to_fourcc(),
                        declared,
                        available,
                    });
                }
                (declared, false)
            };

            entries.push(CafChunkDirectoryEntry {
                chunk_type: chunk_header.chunk_type,
                header_offset: cursor,
                payload_offset,
                declared_size: chunk_header.chunk_size,
                payload_len,
                is_streaming_unknown_size,
            });

            cursor = payload_offset
                .checked_add(payload_len)
                .ok_or(CafSpecError::NumericOverflow("块目录游标"))?;
        }

        let directory = Self { header, entries };
        directory.validate_structure()?;
        Ok(directory)
    }

    pub fn validate_structure(&self) -> Result<(), CafSpecError> {
        let Some(first) = self.entries.first() else {
            return Err(CafSpecError::MissingDescChunk);
        };
        if first.chunk_type != CafChunkType::Desc {
            return Err(CafSpecError::DescChunkNotFirst {
                first_chunk: first.chunk_type.to_fourcc(),
            });
        }

        let mut desc_count = 0usize;
        let mut data_count = 0usize;
        let mut pakt_count = 0usize;
        let mut chan_count = 0usize;
        let mut info_count = 0usize;

        for (idx, entry) in self.entries.iter().enumerate() {
            if entry.is_streaming_unknown_size && idx + 1 != self.entries.len() {
                return Err(CafSpecError::UnknownSizeChunkNotAtEnd {
                    chunk_type: entry.chunk_type.to_fourcc(),
                    offset: entry.header_offset,
                });
            }
            match entry.chunk_type {
                CafChunkType::Desc => desc_count += 1,
                CafChunkType::Data => data_count += 1,
                CafChunkType::Pakt => pakt_count += 1,
                CafChunkType::Chan => chan_count += 1,
                CafChunkType::Info => info_count += 1,
                CafChunkType::Free | CafChunkType::Unknown(_) => {}
            }
        }

        if desc_count == 0 {
            return Err(CafSpecError::MissingDescChunk);
        }
        if desc_count > 1 {
            return Err(CafSpecError::DuplicateChunk(FOURCC_DESC));
        }
        if data_count == 0 {
            return Err(CafSpecError::MissingDataChunk);
        }
        if data_count > 1 {
            return Err(CafSpecError::DuplicateChunk(FOURCC_DATA));
        }
        if pakt_count > 1 {
            return Err(CafSpecError::DuplicateChunk(FOURCC_PAKT));
        }
        if chan_count > 1 {
            return Err(CafSpecError::DuplicateChunk(FOURCC_CHAN));
        }
        if info_count > 1 {
            return Err(CafSpecError::DuplicateChunk(FOURCC_INFO));
        }

        Ok(())
    }

    pub fn first_by_type(&self, chunk_type: CafChunkType) -> Option<&CafChunkDirectoryEntry> {
        self.entries.iter().find(|e| e.chunk_type == chunk_type)
    }

    pub fn all_by_type(&self, chunk_type: CafChunkType) -> Vec<&CafChunkDirectoryEntry> {
        self.entries
            .iter()
            .filter(|e| e.chunk_type == chunk_type)
            .collect()
    }

    pub fn payload_slice<'a>(
        &self,
        raw: &'a [u8],
        entry: &CafChunkDirectoryEntry,
    ) -> Result<&'a [u8], CafSpecError> {
        let end = entry
            .payload_offset
            .checked_add(entry.payload_len)
            .ok_or(CafSpecError::NumericOverflow("块负载切片结束偏移"))?;
        if raw.len() < end {
            return Err(CafSpecError::ChunkPayloadTruncated {
                chunk_type: entry.chunk_type.to_fourcc(),
                declared: entry.payload_len,
                available: raw.len().saturating_sub(entry.payload_offset),
            });
        }
        Ok(&raw[entry.payload_offset..end])
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CafAudioFormatId {
    Lpcm,
    Alac,
    Aac,
    Custom([u8; 4]),
}

impl CafAudioFormatId {
    pub fn from_fourcc(fourcc: [u8; 4]) -> Self {
        match fourcc {
            FORMAT_LPCM => Self::Lpcm,
            FORMAT_ALAC => Self::Alac,
            FORMAT_AAC => Self::Aac,
            other => Self::Custom(other),
        }
    }

    pub fn to_fourcc(self) -> [u8; 4] {
        match self {
            Self::Lpcm => FORMAT_LPCM,
            Self::Alac => FORMAT_ALAC,
            Self::Aac => FORMAT_AAC,
            Self::Custom(other) => other,
        }
    }

    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::Lpcm => "线性脉冲编码调制 (lpcm)",
            Self::Alac => "苹果无损音频编解码 (alac)",
            Self::Aac => "高级音频编码 (aac )",
            Self::Custom(_) => "自定义音频编码格式",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CafLpcmFlags {
    pub is_float: bool,
    pub is_little_endian: bool,
}

impl CafLpcmFlags {
    pub fn from_raw(flags: u32) -> Result<Self, CafSpecError> {
        if (flags & !LPCM_KNOWN_FLAGS_MASK) != 0 {
            return Err(CafSpecError::InvalidLpcmFormatFlags(flags));
        }
        Ok(Self {
            is_float: (flags & LPCM_FLAG_IS_FLOAT) != 0,
            is_little_endian: (flags & LPCM_FLAG_IS_LITTLE_ENDIAN) != 0,
        })
    }

    pub fn to_raw(self) -> u32 {
        let mut raw = 0u32;
        if self.is_float {
            raw |= LPCM_FLAG_IS_FLOAT;
        }
        if self.is_little_endian {
            raw |= LPCM_FLAG_IS_LITTLE_ENDIAN;
        }
        raw
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CafAudioDescription {
    pub sample_rate: f64,
    pub format_id: CafAudioFormatId,
    pub format_flags: u32,
    pub bytes_per_packet: u32,
    pub frames_per_packet: u32,
    pub channels_per_frame: u32,
    pub bits_per_channel: u32,
}

impl CafAudioDescription {
    pub fn payload_len() -> usize {
        CAF_DESC_PAYLOAD_LEN
    }

    pub fn new_lpcm(
        sample_rate: f64,
        channels_per_frame: u32,
        bits_per_channel: u32,
        is_float: bool,
        is_little_endian: bool,
    ) -> Result<Self, CafSpecError> {
        let bytes_per_sample = bits_per_channel.div_ceil(8);
        let bytes_per_packet = bytes_per_sample
            .checked_mul(channels_per_frame)
            .ok_or(CafSpecError::NumericOverflow("LPCM 每包字节数"))?;
        let flags = CafLpcmFlags {
            is_float,
            is_little_endian,
        };
        let desc = Self {
            sample_rate,
            format_id: CafAudioFormatId::Lpcm,
            format_flags: flags.to_raw(),
            bytes_per_packet,
            frames_per_packet: 1,
            channels_per_frame,
            bits_per_channel,
        };
        desc.validate()?;
        Ok(desc)
    }

    pub fn new_alac(
        sample_rate: f64,
        channels_per_frame: u32,
        frames_per_packet: u32,
        bits_per_channel: u32,
    ) -> Result<Self, CafSpecError> {
        let format_flags = match bits_per_channel {
            16 => 1,
            20 => 2,
            24 => 3,
            32 => 4,
            _ => 0,
        };
        let desc = Self {
            sample_rate,
            format_id: CafAudioFormatId::Alac,
            format_flags,
            bytes_per_packet: 0,
            frames_per_packet,
            channels_per_frame,
            bits_per_channel,
        };
        desc.validate()?;
        Ok(desc)
    }

    pub fn new_aac(
        sample_rate: f64,
        channels_per_frame: u32,
        frames_per_packet: u32,
    ) -> Result<Self, CafSpecError> {
        let desc = Self {
            sample_rate,
            format_id: CafAudioFormatId::Aac,
            format_flags: 0,
            bytes_per_packet: 0,
            frames_per_packet,
            channels_per_frame,
            bits_per_channel: 0,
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
        if self.format_id == CafAudioFormatId::Lpcm {
            let lpcm_flags = CafLpcmFlags::from_raw(self.format_flags)?;
            if self.bits_per_channel == 0 {
                return Err(CafSpecError::InvalidBitsPerChannel(self.bits_per_channel));
            }
            if lpcm_flags.is_float && self.bits_per_channel != 32 && self.bits_per_channel != 64 {
                return Err(CafSpecError::InvalidLpcmFloatBitDepth(
                    self.bits_per_channel,
                ));
            }
            if self.frames_per_packet == 0 || self.bytes_per_packet == 0 {
                return Err(CafSpecError::InconsistentLpcmPacketGeometry {
                    bytes_per_packet: self.bytes_per_packet,
                    frames_per_packet: self.frames_per_packet,
                    channels_per_frame: self.channels_per_frame,
                    bits_per_channel: self.bits_per_channel,
                });
            }
            let min_bytes_per_sample = u64::from(self.bits_per_channel.div_ceil(8));
            let min_bytes_per_packet = min_bytes_per_sample
                .checked_mul(u64::from(self.channels_per_frame))
                .and_then(|v| v.checked_mul(u64::from(self.frames_per_packet)))
                .ok_or(CafSpecError::NumericOverflow("LPCM 包最小字节数"))?;
            if u64::from(self.bytes_per_packet) < min_bytes_per_packet {
                return Err(CafSpecError::InconsistentLpcmPacketGeometry {
                    bytes_per_packet: self.bytes_per_packet,
                    frames_per_packet: self.frames_per_packet,
                    channels_per_frame: self.channels_per_frame,
                    bits_per_channel: self.bits_per_channel,
                });
            }
        }
        Ok(())
    }

    pub fn lpcm_flags(&self) -> Result<Option<CafLpcmFlags>, CafSpecError> {
        if self.format_id != CafAudioFormatId::Lpcm {
            return Ok(None);
        }
        Ok(Some(CafLpcmFlags::from_raw(self.format_flags)?))
    }

    pub fn is_constant_bitrate(&self) -> bool {
        self.bytes_per_packet > 0 && self.frames_per_packet > 0
    }

    pub fn requires_packet_table(&self) -> bool {
        self.bytes_per_packet == 0 || self.frames_per_packet == 0
    }

    pub fn duration_seconds(&self, total_frames: u64) -> Result<f64, CafSpecError> {
        if !self.sample_rate.is_finite() || self.sample_rate <= 0.0 {
            return Err(CafSpecError::InvalidSampleRate);
        }
        Ok(total_frames as f64 / self.sample_rate)
    }

    pub fn parse(payload: &[u8]) -> Result<Self, CafSpecError> {
        if payload.len() != CAF_DESC_PAYLOAD_LEN {
            return Err(CafSpecError::InvalidDescPayloadLength(payload.len()));
        }
        let desc = Self {
            sample_rate: read_f64_be(payload, 0, "desc 采样率")?,
            format_id: CafAudioFormatId::from_fourcc(read_array_4(payload, 8, "desc 格式标识")?),
            format_flags: read_u32_be(payload, 12, "desc 格式标志")?,
            bytes_per_packet: read_u32_be(payload, 16, "desc 每包字节数")?,
            frames_per_packet: read_u32_be(payload, 20, "desc 每包帧数")?,
            channels_per_frame: read_u32_be(payload, 24, "desc 声道数")?,
            bits_per_channel: read_u32_be(payload, 28, "desc 每声道位深")?,
        };
        desc.validate()?;
        Ok(desc)
    }

    pub fn encode_payload(&self, out: &mut Vec<u8>) -> Result<(), CafSpecError> {
        self.validate()?;
        out.extend_from_slice(&self.sample_rate.to_be_bytes());
        out.extend_from_slice(&self.format_id.to_fourcc());
        out.extend_from_slice(&self.format_flags.to_be_bytes());
        out.extend_from_slice(&self.bytes_per_packet.to_be_bytes());
        out.extend_from_slice(&self.frames_per_packet.to_be_bytes());
        out.extend_from_slice(&self.channels_per_frame.to_be_bytes());
        out.extend_from_slice(&self.bits_per_channel.to_be_bytes());
        Ok(())
    }

    pub fn encode_chunk(&self, out: &mut Vec<u8>) -> Result<(), CafSpecError> {
        let header = CafChunkHeader {
            chunk_type: CafChunkType::Desc,
            chunk_size: CAF_DESC_PAYLOAD_LEN as i64,
        };
        header.encode(out)?;
        self.encode_payload(out)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CafDataChunk {
    pub edit_count: u32,
    pub audio_bytes: Vec<u8>,
    pub is_unknown_size: bool,
}

impl CafDataChunk {
    pub fn new(edit_count: u32, audio_bytes: Vec<u8>, is_unknown_size: bool) -> Self {
        Self {
            edit_count,
            audio_bytes,
            is_unknown_size,
        }
    }

    pub fn parse(payload: &[u8], is_unknown_size: bool) -> Result<Self, CafSpecError> {
        if payload.len() < CAF_DATA_EDIT_COUNT_LEN {
            return Err(CafSpecError::InvalidDataChunkLength(payload.len()));
        }
        let edit_count = read_u32_be(payload, 0, "data 块编辑计数")?;
        let audio_bytes = payload[CAF_DATA_EDIT_COUNT_LEN..].to_vec();
        Ok(Self {
            edit_count,
            audio_bytes,
            is_unknown_size,
        })
    }

    pub fn encode_payload(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.edit_count.to_be_bytes());
        out.extend_from_slice(&self.audio_bytes);
    }

    pub fn encode_chunk(&self, out: &mut Vec<u8>) -> Result<(), CafSpecError> {
        let chunk_size = if self.is_unknown_size {
            CAF_UNKNOWN_CHUNK_SIZE
        } else {
            let total = CAF_DATA_EDIT_COUNT_LEN
                .checked_add(self.audio_bytes.len())
                .ok_or(CafSpecError::NumericOverflow("data 块总长度"))?;
            i64::try_from(total).map_err(|_| CafSpecError::NumericOverflow("data 块长度转换"))?
        };
        let header = CafChunkHeader {
            chunk_type: CafChunkType::Data,
            chunk_size,
        };
        header.encode(out)?;
        self.encode_payload(out);
        Ok(())
    }

    pub fn cbr_packet_count(&self, desc: &CafAudioDescription) -> Option<u64> {
        if !desc.is_constant_bitrate() {
            return None;
        }
        Some(self.audio_bytes.len() as u64 / u64::from(desc.bytes_per_packet))
    }

    pub fn cbr_frame_count(&self, desc: &CafAudioDescription) -> Option<u64> {
        let packets = self.cbr_packet_count(desc)?;
        packets.checked_mul(u64::from(desc.frames_per_packet))
    }
}

pub fn encode_vlq(value: u64, out: &mut Vec<u8>) {
    let mut stack = [0u8; 10];
    let mut len = 0usize;
    let mut current = value;
    loop {
        stack[len] = (current & 0x7F) as u8;
        len += 1;
        current >>= 7;
        if current == 0 {
            break;
        }
    }
    for idx in (0..len).rev() {
        let mut byte = stack[idx];
        if idx > 0 {
            byte |= 0x80;
        }
        out.push(byte);
    }
}

pub fn decode_vlq(bytes: &[u8]) -> Result<(u64, usize), CafSpecError> {
    if bytes.is_empty() {
        return Err(CafSpecError::VlqTruncated);
    }
    if bytes[0] == 0x80 {
        return Err(CafSpecError::VlqNonCanonicalLeadingZero);
    }
    let mut acc = 0u64;
    for (idx, &byte) in bytes.iter().enumerate() {
        if idx == 9 && (acc >> 57) != 0 {
            return Err(CafSpecError::VlqOverflow);
        }
        let shifted = acc.checked_shl(7);
        if acc > (u64::MAX >> 7) {
            return Err(CafSpecError::VlqOverflow);
        }
        let base = match shifted {
            Some(v) => v,
            None => return Err(CafSpecError::VlqOverflow),
        };
        acc = base | u64::from(byte & 0x7F);
        if (byte & 0x80) == 0 {
            return Ok((acc, idx + 1));
        }
    }
    Err(CafSpecError::VlqTruncated)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CafPacketEntry {
    pub packet_bytes: u64,
    pub packet_frames: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CafFrameLocation {
    pub packet_index: usize,
    pub packet_byte_offset: u64,
    pub packet_bytes: u64,
    pub frame_offset_in_packet: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CafPacketTable {
    pub number_packets: i64,
    pub number_valid_frames: i64,
    pub priming_frames: i32,
    pub remainder_frames: i32,
    pub entries: Vec<CafPacketEntry>,
}

impl CafPacketTable {
    pub fn header_len() -> usize {
        CAF_PAKT_HEADER_LEN
    }

    pub fn parse(payload: &[u8], desc: &CafAudioDescription) -> Result<Self, CafSpecError> {
        if payload.len() < CAF_PAKT_HEADER_LEN {
            return Err(CafSpecError::InputTooShort {
                context: "pakt 块头",
                expected_min: CAF_PAKT_HEADER_LEN,
                actual: payload.len(),
            });
        }
        let number_packets = read_i64_be(payload, 0, "pakt 包数量")?;
        let number_valid_frames = read_i64_be(payload, 8, "pakt 有效帧数")?;
        let priming_frames = read_i32_be(payload, 16, "pakt 预热帧数")?;
        let remainder_frames = read_i32_be(payload, 20, "pakt 余量帧数")?;

        if number_packets < 0 {
            return Err(CafSpecError::InvalidPacketTableHeader {
                field: "mNumberPackets",
                value: number_packets,
            });
        }
        if number_valid_frames < 0 {
            return Err(CafSpecError::InvalidPacketTableHeader {
                field: "mNumberValidFrames",
                value: number_valid_frames,
            });
        }
        if priming_frames < 0 {
            return Err(CafSpecError::InvalidPacketTableHeader {
                field: "mPrimingFrames",
                value: i64::from(priming_frames),
            });
        }
        if remainder_frames < 0 {
            return Err(CafSpecError::InvalidPacketTableHeader {
                field: "mRemainderFrames",
                value: i64::from(remainder_frames),
            });
        }

        let packet_count = usize::try_from(number_packets)
            .map_err(|_| CafSpecError::NumericOverflow("pakt 包数量转换"))?;
        let variable_bytes = desc.bytes_per_packet == 0;
        let variable_frames = desc.frames_per_packet == 0;

        let mut cursor = CAF_PAKT_HEADER_LEN;
        let mut entries = Vec::new();

        if variable_bytes || variable_frames {
            entries.reserve(packet_count);
            for _ in 0..packet_count {
                let packet_bytes = if variable_bytes {
                    let (val, consumed) = decode_vlq(&payload[cursor..])?;
                    cursor += consumed;
                    val
                } else {
                    u64::from(desc.bytes_per_packet)
                };

                let packet_frames = if variable_frames {
                    let (val, consumed) = decode_vlq(&payload[cursor..])?;
                    cursor += consumed;
                    val
                } else {
                    u64::from(desc.frames_per_packet)
                };

                entries.push(CafPacketEntry {
                    packet_bytes,
                    packet_frames,
                });
            }
        }

        if cursor < payload.len() {
            return Err(CafSpecError::PacketTableTrailingBytes(
                payload.len() - cursor,
            ));
        }

        let table = Self {
            number_packets,
            number_valid_frames,
            priming_frames,
            remainder_frames,
            entries,
        };
        table.validate(desc, None)?;
        Ok(table)
    }

    pub fn validate(
        &self,
        desc: &CafAudioDescription,
        data_audio_bytes: Option<usize>,
    ) -> Result<(), CafSpecError> {
        if self.number_packets < 0 {
            return Err(CafSpecError::InvalidPacketTableHeader {
                field: "mNumberPackets",
                value: self.number_packets,
            });
        }
        if self.number_valid_frames < 0 {
            return Err(CafSpecError::InvalidPacketTableHeader {
                field: "mNumberValidFrames",
                value: self.number_valid_frames,
            });
        }
        if self.priming_frames < 0 {
            return Err(CafSpecError::InvalidPacketTableHeader {
                field: "mPrimingFrames",
                value: i64::from(self.priming_frames),
            });
        }
        if self.remainder_frames < 0 {
            return Err(CafSpecError::InvalidPacketTableHeader {
                field: "mRemainderFrames",
                value: i64::from(self.remainder_frames),
            });
        }

        let packet_count = u64::try_from(self.number_packets)
            .map_err(|_| CafSpecError::NumericOverflow("pakt 包数量"))?;

        let (total_bytes, total_frames) = if desc.requires_packet_table() {
            if self.entries.len() as u64 != packet_count {
                return Err(CafSpecError::InvalidPacketTableHeader {
                    field: "mNumberPackets",
                    value: self.number_packets,
                });
            }
            (self.total_encoded_bytes()?, self.total_encoded_frames()?)
        } else {
            let total_b = packet_count
                .checked_mul(u64::from(desc.bytes_per_packet))
                .ok_or(CafSpecError::NumericOverflow("CBR 包总字节数"))?;
            let total_f = packet_count
                .checked_mul(u64::from(desc.frames_per_packet))
                .ok_or(CafSpecError::NumericOverflow("CBR 包总帧数"))?;
            (total_b, total_f)
        };

        if let Some(actual_audio_bytes) = data_audio_bytes {
            if total_bytes > actual_audio_bytes as u64 {
                return Err(CafSpecError::PacketBytesExceedData {
                    table_total_bytes: total_bytes,
                    data_audio_bytes: actual_audio_bytes,
                });
            }
        }

        let valid = u64::try_from(self.number_valid_frames)
            .map_err(|_| CafSpecError::NumericOverflow("pakt 有效帧数"))?;
        let priming = u64::try_from(self.priming_frames)
            .map_err(|_| CafSpecError::NumericOverflow("pakt 预热帧数"))?;
        let remainder = u64::try_from(self.remainder_frames)
            .map_err(|_| CafSpecError::NumericOverflow("pakt 余量帧数"))?;

        let expected_sum = valid
            .checked_add(priming)
            .and_then(|v| v.checked_add(remainder))
            .ok_or(CafSpecError::NumericOverflow("pakt 总帧数求和"))?;

        if total_frames != expected_sum {
            return Err(CafSpecError::PacketFrameCountMismatch {
                declared_valid: valid,
                priming,
                remainder,
                packet_sum_frames: total_frames,
            });
        }

        Ok(())
    }

    pub fn total_encoded_bytes(&self) -> Result<u64, CafSpecError> {
        let mut sum = 0u64;
        for entry in &self.entries {
            sum = sum
                .checked_add(entry.packet_bytes)
                .ok_or(CafSpecError::NumericOverflow("pakt 包字节累加"))?;
        }
        Ok(sum)
    }

    pub fn total_encoded_frames(&self) -> Result<u64, CafSpecError> {
        let mut sum = 0u64;
        for entry in &self.entries {
            sum = sum
                .checked_add(entry.packet_frames)
                .ok_or(CafSpecError::NumericOverflow("pakt 包帧数累加"))?;
        }
        Ok(sum)
    }

    pub fn packet_byte_offset(&self, packet_index: usize) -> Result<Option<u64>, CafSpecError> {
        if packet_index >= self.entries.len() {
            return Ok(None);
        }
        let mut offset = 0u64;
        for entry in &self.entries[..packet_index] {
            offset = offset
                .checked_add(entry.packet_bytes)
                .ok_or(CafSpecError::NumericOverflow("pakt 包字节偏移累加"))?;
        }
        Ok(Some(offset))
    }

    pub fn locate_valid_frame(
        &self,
        valid_frame_index: u64,
    ) -> Result<Option<CafFrameLocation>, CafSpecError> {
        if self.number_valid_frames <= 0 || valid_frame_index >= self.number_valid_frames as u64 {
            return Ok(None);
        }
        let priming = u64::try_from(self.priming_frames)
            .map_err(|_| CafSpecError::NumericOverflow("pakt 预热帧转换"))?;
        let target_raw_frame = valid_frame_index
            .checked_add(priming)
            .ok_or(CafSpecError::NumericOverflow("pakt 原始帧寻址"))?;

        let mut frame_cursor = 0u64;
        let mut byte_cursor = 0u64;

        for (idx, entry) in self.entries.iter().enumerate() {
            let next_frame = frame_cursor
                .checked_add(entry.packet_frames)
                .ok_or(CafSpecError::NumericOverflow("pakt 帧游标累加"))?;
            if target_raw_frame < next_frame {
                return Ok(Some(CafFrameLocation {
                    packet_index: idx,
                    packet_byte_offset: byte_cursor,
                    packet_bytes: entry.packet_bytes,
                    frame_offset_in_packet: target_raw_frame - frame_cursor,
                }));
            }
            frame_cursor = next_frame;
            byte_cursor = byte_cursor
                .checked_add(entry.packet_bytes)
                .ok_or(CafSpecError::NumericOverflow("pakt 字节游标累加"))?;
        }
        Ok(None)
    }

    pub fn encode_payload(
        &self,
        desc: &CafAudioDescription,
        out: &mut Vec<u8>,
    ) -> Result<(), CafSpecError> {
        self.validate(desc, None)?;
        out.extend_from_slice(&self.number_packets.to_be_bytes());
        out.extend_from_slice(&self.number_valid_frames.to_be_bytes());
        out.extend_from_slice(&self.priming_frames.to_be_bytes());
        out.extend_from_slice(&self.remainder_frames.to_be_bytes());

        let variable_bytes = desc.bytes_per_packet == 0;
        let variable_frames = desc.frames_per_packet == 0;

        if variable_bytes || variable_frames {
            for entry in &self.entries {
                if variable_bytes {
                    encode_vlq(entry.packet_bytes, out);
                }
                if variable_frames {
                    encode_vlq(entry.packet_frames, out);
                }
            }
        }
        Ok(())
    }

    pub fn encode_chunk(
        &self,
        desc: &CafAudioDescription,
        out: &mut Vec<u8>,
    ) -> Result<(), CafSpecError> {
        let mut payload = Vec::new();
        self.encode_payload(desc, &mut payload)?;
        let header = CafChunkHeader {
            chunk_type: CafChunkType::Pakt,
            chunk_size: i64::try_from(payload.len())
                .map_err(|_| CafSpecError::NumericOverflow("pakt 块长度转换"))?,
        };
        header.encode(out)?;
        out.extend_from_slice(&payload);
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CafChannelLayoutTag {
    UseChannelDescriptions,
    UseChannelBitmap,
    Mono,
    Stereo,
    StereoHeadphones,
    Quadraphonic,
    Surround51,
    Surround71,
    Custom(u32),
}

impl CafChannelLayoutTag {
    pub fn from_u32(tag: u32) -> Self {
        match tag {
            LAYOUT_TAG_USE_CHANNEL_DESCRIPTIONS => Self::UseChannelDescriptions,
            LAYOUT_TAG_USE_CHANNEL_BITMAP => Self::UseChannelBitmap,
            LAYOUT_TAG_MONO => Self::Mono,
            LAYOUT_TAG_STEREO => Self::Stereo,
            LAYOUT_TAG_STEREO_HEADPHONES => Self::StereoHeadphones,
            LAYOUT_TAG_QUADRAPHONIC => Self::Quadraphonic,
            LAYOUT_TAG_SURROUND_5_1 => Self::Surround51,
            LAYOUT_TAG_SURROUND_7_1 => Self::Surround71,
            other => Self::Custom(other),
        }
    }

    pub fn to_u32(self) -> u32 {
        match self {
            Self::UseChannelDescriptions => LAYOUT_TAG_USE_CHANNEL_DESCRIPTIONS,
            Self::UseChannelBitmap => LAYOUT_TAG_USE_CHANNEL_BITMAP,
            Self::Mono => LAYOUT_TAG_MONO,
            Self::Stereo => LAYOUT_TAG_STEREO,
            Self::StereoHeadphones => LAYOUT_TAG_STEREO_HEADPHONES,
            Self::Quadraphonic => LAYOUT_TAG_QUADRAPHONIC,
            Self::Surround51 => LAYOUT_TAG_SURROUND_5_1,
            Self::Surround71 => LAYOUT_TAG_SURROUND_7_1,
            Self::Custom(other) => other,
        }
    }

    pub fn implied_channel_count(self) -> Option<u32> {
        match self {
            Self::UseChannelDescriptions | Self::UseChannelBitmap => None,
            other => {
                let low16 = other.to_u32() & 0x0000_FFFF;
                if low16 == 0 || low16 == 0xFFFF {
                    None
                } else {
                    Some(low16)
                }
            }
        }
    }

    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::UseChannelDescriptions => "使用声道描述列表",
            Self::UseChannelBitmap => "使用声道位图",
            Self::Mono => "单声道 (1.0)",
            Self::Stereo => "立体声 (2.0)",
            Self::StereoHeadphones => "耳机双声道 (2.0)",
            Self::Quadraphonic => "四声道环绕 (4.0)",
            Self::Surround51 => "5.1 环绕声",
            Self::Surround71 => "7.1 环绕声",
            Self::Custom(_) => "自定义声道布局标签",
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
        if bytes.len() < CAF_CHAN_DESC_LEN {
            return Err(CafSpecError::InputTooShort {
                context: "chan 声道描述项",
                expected_min: CAF_CHAN_DESC_LEN,
                actual: bytes.len(),
            });
        }
        Ok(Self {
            channel_label: read_u32_be(bytes, 0, "声道标签")?,
            channel_flags: read_u32_be(bytes, 4, "声道标志")?,
            coordinates: [
                read_f32_be(bytes, 8, "声道坐标 X")?,
                read_f32_be(bytes, 12, "声道坐标 Y")?,
                read_f32_be(bytes, 16, "声道坐标 Z")?,
            ],
        })
    }

    pub fn encode(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.channel_label.to_be_bytes());
        out.extend_from_slice(&self.channel_flags.to_be_bytes());
        for coord in self.coordinates {
            out.extend_from_slice(&coord.to_be_bytes());
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CafChannelLayout {
    pub layout_tag: CafChannelLayoutTag,
    pub channel_bitmap: u32,
    pub descriptions: Vec<CafChannelDescription>,
}

impl CafChannelLayout {
    pub fn from_tag(layout_tag: CafChannelLayoutTag) -> Self {
        Self {
            layout_tag,
            channel_bitmap: 0,
            descriptions: Vec::new(),
        }
    }

    pub fn from_bitmap(channel_bitmap: u32) -> Result<Self, CafSpecError> {
        if channel_bitmap == 0 {
            return Err(CafSpecError::InvalidChannelBitmapZero);
        }
        Ok(Self {
            layout_tag: CafChannelLayoutTag::UseChannelBitmap,
            channel_bitmap,
            descriptions: Vec::new(),
        })
    }

    pub fn from_descriptions(descriptions: Vec<CafChannelDescription>) -> Self {
        Self {
            layout_tag: CafChannelLayoutTag::UseChannelDescriptions,
            channel_bitmap: 0,
            descriptions,
        }
    }

    pub fn declared_channel_count(&self) -> Result<Option<u32>, CafSpecError> {
        match self.layout_tag {
            CafChannelLayoutTag::UseChannelDescriptions => Ok(Some(
                u32::try_from(self.descriptions.len())
                    .map_err(|_| CafSpecError::NumericOverflow("声道描述数量转换"))?,
            )),
            CafChannelLayoutTag::UseChannelBitmap => {
                if self.channel_bitmap == 0 {
                    return Err(CafSpecError::InvalidChannelBitmapZero);
                }
                Ok(Some(self.channel_bitmap.count_ones()))
            }
            tag => Ok(tag.implied_channel_count()),
        }
    }

    pub fn validate_against_desc(&self, desc: &CafAudioDescription) -> Result<(), CafSpecError> {
        if let Some(chan_channels) = self.declared_channel_count()? {
            if chan_channels != desc.channels_per_frame {
                return Err(CafSpecError::ChannelCountMismatch {
                    desc_channels: desc.channels_per_frame,
                    chan_channels,
                });
            }
        }
        Ok(())
    }

    pub fn parse(payload: &[u8]) -> Result<Self, CafSpecError> {
        if payload.len() < CAF_CHAN_HEADER_LEN {
            return Err(CafSpecError::InputTooShort {
                context: "chan 块头",
                expected_min: CAF_CHAN_HEADER_LEN,
                actual: payload.len(),
            });
        }
        let layout_tag = CafChannelLayoutTag::from_u32(read_u32_be(payload, 0, "chan 布局标签")?);
        let channel_bitmap = read_u32_be(payload, 4, "chan 声道位图")?;
        let num_descriptions = read_u32_be(payload, 8, "chan 声道描述数量")?;

        let desc_bytes = (num_descriptions as usize)
            .checked_mul(CAF_CHAN_DESC_LEN)
            .ok_or(CafSpecError::NumericOverflow("chan 块描述表长度"))?;
        let expected_len = CAF_CHAN_HEADER_LEN
            .checked_add(desc_bytes)
            .ok_or(CafSpecError::NumericOverflow("chan 块总长度"))?;

        if payload.len() != expected_len {
            return Err(CafSpecError::InvalidChannelLayoutLength {
                expected: expected_len,
                actual: payload.len(),
            });
        }

        let mut descriptions = Vec::with_capacity(num_descriptions as usize);
        let mut offset = CAF_CHAN_HEADER_LEN;
        for _ in 0..num_descriptions {
            descriptions.push(CafChannelDescription::parse(&payload[offset..])?);
            offset += CAF_CHAN_DESC_LEN;
        }

        let layout = Self {
            layout_tag,
            channel_bitmap,
            descriptions,
        };
        let _ = layout.declared_channel_count()?;
        Ok(layout)
    }

    pub fn encode_payload(&self, out: &mut Vec<u8>) -> Result<(), CafSpecError> {
        let _ = self.declared_channel_count()?;
        let num_desc = u32::try_from(self.descriptions.len())
            .map_err(|_| CafSpecError::NumericOverflow("chan 声道描述数转换"))?;
        out.extend_from_slice(&self.layout_tag.to_u32().to_be_bytes());
        out.extend_from_slice(&self.channel_bitmap.to_be_bytes());
        out.extend_from_slice(&num_desc.to_be_bytes());
        for desc in &self.descriptions {
            desc.encode(out);
        }
        Ok(())
    }

    pub fn encode_chunk(&self, out: &mut Vec<u8>) -> Result<(), CafSpecError> {
        let mut payload = Vec::new();
        self.encode_payload(&mut payload)?;
        let header = CafChunkHeader {
            chunk_type: CafChunkType::Chan,
            chunk_size: i64::try_from(payload.len())
                .map_err(|_| CafSpecError::NumericOverflow("chan 块长度转换"))?,
        };
        header.encode(out)?;
        out.extend_from_slice(&payload);
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CafInfoChunk {
    pub entries: BTreeMap<String, String>,
}

impl CafInfoChunk {
    pub fn key_title() -> &'static str {
        "title"
    }

    pub fn key_artist() -> &'static str {
        "artist"
    }

    pub fn key_album() -> &'static str {
        "album"
    }

    pub fn key_tempo() -> &'static str {
        "tempo"
    }

    pub fn key_key_signature() -> &'static str {
        "key signature"
    }

    pub fn key_time_signature() -> &'static str {
        "time signature"
    }

    pub fn key_encoding_application() -> &'static str {
        "encoding application"
    }

    pub fn new() -> Self {
        Self {
            entries: BTreeMap::new(),
        }
    }

    pub fn insert(&mut self, key: String, value: String) -> Result<Option<String>, CafSpecError> {
        if key.is_empty() {
            return Err(CafSpecError::InfoEmptyKey { entry_index: 0 });
        }
        if key.as_bytes().contains(&0) || value.as_bytes().contains(&0) {
            return Err(CafSpecError::InfoKeyOrValueContainsNull(key));
        }
        Ok(self.entries.insert(key, value))
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.entries.get(key).map(String::as_str)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn parse(payload: &[u8]) -> Result<Self, CafSpecError> {
        if payload.len() < 4 {
            return Err(CafSpecError::InputTooShort {
                context: "info 块条目数头",
                expected_min: 4,
                actual: payload.len(),
            });
        }
        let num_entries = read_u32_be(payload, 0, "info 块条目数")?;
        let mut cursor = 4usize;
        let mut entries = BTreeMap::new();

        for idx in 0..(num_entries as usize) {
            let (key, next_cursor) = read_c_string_utf8(payload, cursor, idx)?;
            if key.is_empty() {
                return Err(CafSpecError::InfoEmptyKey { entry_index: idx });
            }
            let (val, after_val) = read_c_string_utf8(payload, next_cursor, idx)?;
            cursor = after_val;
            if entries.contains_key(&key) {
                return Err(CafSpecError::InfoDuplicateKey(key));
            }
            entries.insert(key, val);
        }

        if cursor < payload.len() {
            return Err(CafSpecError::InfoTrailingBytes(payload.len() - cursor));
        }

        Ok(Self { entries })
    }

    pub fn encode_payload(&self, out: &mut Vec<u8>) -> Result<(), CafSpecError> {
        let count = u32::try_from(self.entries.len())
            .map_err(|_| CafSpecError::NumericOverflow("info 条目数转换"))?;
        out.extend_from_slice(&count.to_be_bytes());
        for (key, value) in &self.entries {
            if key.is_empty() {
                return Err(CafSpecError::InfoEmptyKey { entry_index: 0 });
            }
            if key.as_bytes().contains(&0) || value.as_bytes().contains(&0) {
                return Err(CafSpecError::InfoKeyOrValueContainsNull(key.clone()));
            }
            out.extend_from_slice(key.as_bytes());
            out.push(0);
            out.extend_from_slice(value.as_bytes());
            out.push(0);
        }
        Ok(())
    }

    pub fn encode_chunk(&self, out: &mut Vec<u8>) -> Result<(), CafSpecError> {
        let mut payload = Vec::new();
        self.encode_payload(&mut payload)?;
        let header = CafChunkHeader {
            chunk_type: CafChunkType::Info,
            chunk_size: i64::try_from(payload.len())
                .map_err(|_| CafSpecError::NumericOverflow("info 块长度转换"))?,
        };
        header.encode(out)?;
        out.extend_from_slice(&payload);
        Ok(())
    }
}

fn read_c_string_utf8(
    bytes: &[u8],
    start: usize,
    entry_index: usize,
) -> Result<(String, usize), CafSpecError> {
    if start >= bytes.len() {
        return Err(CafSpecError::InfoMissingNullTerminator { entry_index });
    }
    let slice = &bytes[start..];
    let Some(rel_nul) = slice.iter().position(|&b| b == 0) else {
        return Err(CafSpecError::InfoMissingNullTerminator { entry_index });
    };
    let text = std::str::from_utf8(&slice[..rel_nul])
        .map_err(|_| CafSpecError::InfoInvalidUtf8 { entry_index })?;
    Ok((text.to_owned(), start + rel_nul + 1))
}

#[derive(Debug, Clone, PartialEq)]
pub struct CafContainer {
    pub header: CafFileHeader,
    pub desc: CafAudioDescription,
    pub data: CafDataChunk,
    pub pakt: Option<CafPacketTable>,
    pub chan: Option<CafChannelLayout>,
    pub info: Option<CafInfoChunk>,
    pub extra_chunks: Vec<(CafChunkType, Vec<u8>)>,
}

impl CafContainer {
    pub fn parse(bytes: &[u8]) -> Result<Self, CafSpecError> {
        let directory = CafChunkDirectory::parse(bytes)?;

        let desc_entry = directory
            .first_by_type(CafChunkType::Desc)
            .ok_or(CafSpecError::MissingDescChunk)?;
        let desc = CafAudioDescription::parse(directory.payload_slice(bytes, desc_entry)?)?;

        let data_entry = directory
            .first_by_type(CafChunkType::Data)
            .ok_or(CafSpecError::MissingDataChunk)?;
        let data = CafDataChunk::parse(
            directory.payload_slice(bytes, data_entry)?,
            data_entry.is_streaming_unknown_size,
        )?;

        let pakt = match directory.first_by_type(CafChunkType::Pakt) {
            Some(entry) => {
                let table = CafPacketTable::parse(directory.payload_slice(bytes, entry)?, &desc)?;
                Some(table)
            }
            None => None,
        };

        let chan = match directory.first_by_type(CafChunkType::Chan) {
            Some(entry) => Some(CafChannelLayout::parse(
                directory.payload_slice(bytes, entry)?,
            )?),
            None => None,
        };

        let info = match directory.first_by_type(CafChunkType::Info) {
            Some(entry) => Some(CafInfoChunk::parse(directory.payload_slice(bytes, entry)?)?),
            None => None,
        };

        let mut extra_chunks = Vec::new();
        for entry in &directory.entries {
            match entry.chunk_type {
                CafChunkType::Desc
                | CafChunkType::Data
                | CafChunkType::Pakt
                | CafChunkType::Chan
                | CafChunkType::Info => {}
                other => {
                    extra_chunks.push((other, directory.payload_slice(bytes, entry)?.to_vec()));
                }
            }
        }

        let container = Self {
            header: directory.header,
            desc,
            data,
            pakt,
            chan,
            info,
            extra_chunks,
        };
        container.validate()?;
        Ok(container)
    }

    pub fn validate(&self) -> Result<(), CafSpecError> {
        self.header.validate()?;
        self.desc.validate()?;
        if self.desc.requires_packet_table() && self.pakt.is_none() {
            return Err(CafSpecError::PacketTableRequired);
        }
        if let Some(pakt) = &self.pakt {
            pakt.validate(&self.desc, Some(self.data.audio_bytes.len()))?;
        }
        if let Some(chan) = &self.chan {
            chan.validate_against_desc(&self.desc)?;
        }
        Ok(())
    }

    pub fn encode(&self) -> Result<Vec<u8>, CafSpecError> {
        self.validate()?;
        let mut out = Vec::new();
        self.header.encode(&mut out)?;
        self.desc.encode_chunk(&mut out)?;

        if let Some(chan) = &self.chan {
            chan.encode_chunk(&mut out)?;
        }
        if let Some(info) = &self.info {
            info.encode_chunk(&mut out)?;
        }
        if let Some(pakt) = &self.pakt {
            pakt.encode_chunk(&self.desc, &mut out)?;
        }
        for (chunk_type, payload) in &self.extra_chunks {
            let chunk_header = CafChunkHeader {
                chunk_type: *chunk_type,
                chunk_size: i64::try_from(payload.len())
                    .map_err(|_| CafSpecError::NumericOverflow("扩展块长度转换"))?,
            };
            chunk_header.encode(&mut out)?;
            out.extend_from_slice(payload);
        }

        self.data.encode_chunk(&mut out)?;
        Ok(out)
    }

    pub fn effective_valid_frames(&self) -> Result<u64, CafSpecError> {
        if let Some(pakt) = &self.pakt {
            return u64::try_from(pakt.number_valid_frames)
                .map_err(|_| CafSpecError::NumericOverflow("有效帧数转换"));
        }
        self.data
            .cbr_frame_count(&self.desc)
            .ok_or(CafSpecError::PacketTableRequired)
    }

    pub fn duration_seconds(&self) -> Result<f64, CafSpecError> {
        let frames = self.effective_valid_frames()?;
        self.desc.duration_seconds(frames)
    }
}

#[cfg(test)]
mod tests;

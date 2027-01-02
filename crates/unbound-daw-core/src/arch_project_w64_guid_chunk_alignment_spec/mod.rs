use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const W64_ALIGNMENT_BYTES: u64 = 8;
const W64_GUID_BYTES: usize = 16;
const W64_CHUNK_HEADER_BYTES: u64 = 24;
const W64_RIFF_HEADER_BYTES: u64 = 40;
const W64_FOUR_GIB_BOUNDARY: u64 = 1_u64 << 32;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0100_0000_01b3;

const GUID_RIFF: [u8; W64_GUID_BYTES] = [
    0x72, 0x69, 0x66, 0x66, 0x2e, 0x91, 0xcf, 0x11, 0xa5, 0xd6, 0x28, 0xdb, 0x04, 0xc1, 0x00, 0x00,
];
const GUID_WAVE: [u8; W64_GUID_BYTES] = [
    0x77, 0x61, 0x76, 0x65, 0xf3, 0xac, 0xd3, 0x11, 0x8c, 0xd1, 0x00, 0xc0, 0x4f, 0x8e, 0xdb, 0x8a,
];
const GUID_FMT: [u8; W64_GUID_BYTES] = [
    0x66, 0x6d, 0x74, 0x20, 0xf3, 0xac, 0xd3, 0x11, 0x8c, 0xd1, 0x00, 0xc0, 0x4f, 0x8e, 0xdb, 0x8a,
];
const GUID_FACT: [u8; W64_GUID_BYTES] = [
    0x66, 0x61, 0x63, 0x74, 0xf3, 0xac, 0xd3, 0x11, 0x8c, 0xd1, 0x00, 0xc0, 0x4f, 0x8e, 0xdb, 0x8a,
];
const GUID_DATA: [u8; W64_GUID_BYTES] = [
    0x64, 0x61, 0x74, 0x61, 0xf3, 0xac, 0xd3, 0x11, 0x8c, 0xd1, 0x00, 0xc0, 0x4f, 0x8e, 0xdb, 0x8a,
];
const GUID_LIST: [u8; W64_GUID_BYTES] = [
    0x6c, 0x69, 0x73, 0x74, 0x2f, 0x91, 0xcf, 0x11, 0xa5, 0xd6, 0x28, 0xdb, 0x04, 0xc1, 0x00, 0x00,
];
const GUID_JUNK: [u8; W64_GUID_BYTES] = [
    0x6a, 0x75, 0x6e, 0x6b, 0xf3, 0xac, 0xd3, 0x11, 0x8c, 0xd1, 0x00, 0xc0, 0x4f, 0x8e, 0xdb, 0x8a,
];
const GUID_BEXT: [u8; W64_GUID_BYTES] = [
    0x62, 0x65, 0x78, 0x74, 0xf3, 0xac, 0xd3, 0x11, 0x8c, 0xd1, 0x00, 0xc0, 0x4f, 0x8e, 0xdb, 0x8a,
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum W64OffsetError {
    InvalidRootGuid {
        found: String,
    },
    InvalidFormGuid {
        found: String,
    },
    HeaderTruncated {
        expected: u64,
        available: u64,
    },
    ChunkSizeTooSmall {
        chunk_kind: String,
        size: u64,
    },
    RootSizeTooSmall {
        size: u64,
    },
    UnalignedOffset {
        offset: u64,
        alignment: u64,
    },
    OffsetOverflow {
        base: u64,
        delta: u64,
    },
    ChunkExceedsFileBoundary {
        chunk_kind: String,
        end_offset: u64,
        file_size: u64,
    },
    ChunkOverlap {
        previous_end: u64,
        next_start: u64,
    },
    RootSizeMismatch {
        declared_size: u64,
        actual_size: u64,
    },
    DuplicateSingletonChunk {
        chunk_kind: String,
    },
    MissingRequiredChunk {
        chunk_kind: String,
    },
    UnknownChunkDisallowed {
        guid: String,
    },
    NonZeroPadding {
        offset: u64,
        byte_value: u8,
    },
    InvalidFrameLayout {
        channels: u16,
        bits_per_sample: u16,
    },
    InvalidSeekTarget {
        target: u64,
        limit: u64,
    },
    InvalidAlignmentPower {
        alignment: u64,
    },
    ExceedsSignedSeekLimit {
        offset: u64,
        limit: u64,
    },
    ZeroBlockSize,
    InvalidGuidText {
        text: String,
    },
}

impl fmt::Display for W64OffsetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRootGuid { found } => {
                write!(f, "根块标识不是有效的 Wave64 RIFF GUID，实际值：{found}")
            }
            Self::InvalidFormGuid { found } => {
                write!(
                    f,
                    "容器类型标识不是有效的 Wave64 WAVE GUID，实际值：{found}"
                )
            }
            Self::HeaderTruncated {
                expected,
                available,
            } => {
                write!(
                    f,
                    "头部字节长度不足，期望至少 {expected} 字节，实际仅 {available} 字节"
                )
            }
            Self::ChunkSizeTooSmall { chunk_kind, size } => {
                write!(
                    f,
                    "块 {chunk_kind} 声明长度 {size} 字节小于最小头部长度 {W64_CHUNK_HEADER_BYTES} 字节"
                )
            }
            Self::RootSizeTooSmall { size } => {
                write!(
                    f,
                    "根容器声明长度 {size} 字节小于最小头部长度 {W64_RIFF_HEADER_BYTES} 字节"
                )
            }
            Self::UnalignedOffset { offset, alignment } => {
                write!(f, "流偏移 {offset} 未按 {alignment} 字节边界对齐")
            }
            Self::OffsetOverflow { base, delta } => {
                write!(f, "流偏移计算溢出，基准 {base} 加增量 {delta}")
            }
            Self::ChunkExceedsFileBoundary {
                chunk_kind,
                end_offset,
                file_size,
            } => {
                write!(
                    f,
                    "块 {chunk_kind} 结束偏移 {end_offset} 超出文件总长度 {file_size}"
                )
            }
            Self::ChunkOverlap {
                previous_end,
                next_start,
            } => {
                write!(
                    f,
                    "相邻块发生重叠，前一块结束偏移 {previous_end} 大于后一块起始偏移 {next_start}"
                )
            }
            Self::RootSizeMismatch {
                declared_size,
                actual_size,
            } => {
                write!(
                    f,
                    "根容器声明长度 {declared_size} 与实际文件总长度 {actual_size} 不一致"
                )
            }
            Self::DuplicateSingletonChunk { chunk_kind } => {
                write!(f, "检测到重复的唯一块：{chunk_kind}")
            }
            Self::MissingRequiredChunk { chunk_kind } => {
                write!(f, "缺少必需的 Wave64 块：{chunk_kind}")
            }
            Self::UnknownChunkDisallowed { guid } => {
                write!(f, "严格模式下禁止未知块 GUID：{guid}")
            }
            Self::NonZeroPadding { offset, byte_value } => {
                write!(
                    f,
                    "偏移 {offset} 处的对齐填充字节必须为零，实际值：0x{byte_value:02X}"
                )
            }
            Self::InvalidFrameLayout {
                channels,
                bits_per_sample,
            } => {
                write!(
                    f,
                    "无效的音频帧布局，声道数 {channels}，位深 {bits_per_sample}"
                )
            }
            Self::InvalidSeekTarget { target, limit } => {
                write!(f, "跳转目标偏移 {target} 超出允许范围上限 {limit}")
            }
            Self::InvalidAlignmentPower { alignment } => {
                write!(f, "对齐粒度 {alignment} 必须为非零的二次幂")
            }
            Self::ExceedsSignedSeekLimit { offset, limit } => {
                write!(f, "偏移 {offset} 超出有符号 64 位寻址安全上限 {limit}")
            }
            Self::ZeroBlockSize => write!(f, "流式读写块大小必须大于零"),
            Self::InvalidGuidText { text } => {
                write!(f, "无效的 128 位 GUID 文本格式：{text}")
            }
        }
    }
}

impl Error for W64OffsetError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct W64Guid {
    bytes: [u8; W64_GUID_BYTES],
}

impl W64Guid {
    pub fn from_bytes(bytes: [u8; W64_GUID_BYTES]) -> Self {
        Self { bytes }
    }

    pub fn from_slice(slice: &[u8]) -> Result<Self, W64OffsetError> {
        let len = slice.len();
        if len < W64_GUID_BYTES {
            return Err(W64OffsetError::HeaderTruncated {
                expected: W64_GUID_BYTES as u64,
                available: len as u64,
            });
        }
        let mut bytes = [0_u8; W64_GUID_BYTES];
        bytes.copy_from_slice(&slice[..W64_GUID_BYTES]);
        Ok(Self { bytes })
    }

    pub fn riff() -> Self {
        Self { bytes: GUID_RIFF }
    }

    pub fn wave() -> Self {
        Self { bytes: GUID_WAVE }
    }

    pub fn fmt_chunk() -> Self {
        Self { bytes: GUID_FMT }
    }

    pub fn fact_chunk() -> Self {
        Self { bytes: GUID_FACT }
    }

    pub fn data_chunk() -> Self {
        Self { bytes: GUID_DATA }
    }

    pub fn list_chunk() -> Self {
        Self { bytes: GUID_LIST }
    }

    pub fn junk_chunk() -> Self {
        Self { bytes: GUID_JUNK }
    }

    pub fn bext_chunk() -> Self {
        Self { bytes: GUID_BEXT }
    }

    pub fn as_bytes(&self) -> &[u8; W64_GUID_BYTES] {
        &self.bytes
    }

    pub fn classify(&self) -> W64ChunkKind {
        if self.bytes == GUID_RIFF {
            W64ChunkKind::Riff
        } else if self.bytes == GUID_WAVE {
            W64ChunkKind::Wave
        } else if self.bytes == GUID_FMT {
            W64ChunkKind::Fmt
        } else if self.bytes == GUID_FACT {
            W64ChunkKind::Fact
        } else if self.bytes == GUID_DATA {
            W64ChunkKind::Data
        } else if self.bytes == GUID_LIST {
            W64ChunkKind::List
        } else if self.bytes == GUID_JUNK {
            W64ChunkKind::Junk
        } else if self.bytes == GUID_BEXT {
            W64ChunkKind::Bext
        } else {
            W64ChunkKind::Unknown
        }
    }

    pub fn to_canonical_string(&self) -> String {
        let d1 = u32::from_le_bytes([self.bytes[0], self.bytes[1], self.bytes[2], self.bytes[3]]);
        let d2 = u16::from_le_bytes([self.bytes[4], self.bytes[5]]);
        let d3 = u16::from_le_bytes([self.bytes[6], self.bytes[7]]);
        format!(
            "{d1:08X}-{d2:04X}-{d3:04X}-{:02X}{:02X}-{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}",
            self.bytes[8],
            self.bytes[9],
            self.bytes[10],
            self.bytes[11],
            self.bytes[12],
            self.bytes[13],
            self.bytes[14],
            self.bytes[15]
        )
    }

    pub fn parse_canonical_string(text: &str) -> Result<Self, W64OffsetError> {
        let trimmed = text.trim();
        let inner = trimmed
            .strip_prefix('{')
            .and_then(|s| s.strip_suffix('}'))
            .unwrap_or(trimmed);
        let parts: Vec<&str> = inner.split('-').collect();
        if parts.len() != 5
            || parts[0].len() != 8
            || parts[1].len() != 4
            || parts[2].len() != 4
            || parts[3].len() != 4
            || parts[4].len() != 12
        {
            return Err(W64OffsetError::InvalidGuidText {
                text: text.to_string(),
            });
        }
        let d1 =
            u32::from_str_radix(parts[0], 16).map_err(|_| W64OffsetError::InvalidGuidText {
                text: text.to_string(),
            })?;
        let d2 =
            u16::from_str_radix(parts[1], 16).map_err(|_| W64OffsetError::InvalidGuidText {
                text: text.to_string(),
            })?;
        let d3 =
            u16::from_str_radix(parts[2], 16).map_err(|_| W64OffsetError::InvalidGuidText {
                text: text.to_string(),
            })?;
        let mut bytes = [0_u8; W64_GUID_BYTES];
        bytes[0..4].copy_from_slice(&d1.to_le_bytes());
        bytes[4..6].copy_from_slice(&d2.to_le_bytes());
        bytes[6..8].copy_from_slice(&d3.to_le_bytes());
        for idx in 0..2 {
            let start = idx * 2;
            let val = u8::from_str_radix(&parts[3][start..start + 2], 16).map_err(|_| {
                W64OffsetError::InvalidGuidText {
                    text: text.to_string(),
                }
            })?;
            bytes[8 + idx] = val;
        }
        for idx in 0..6 {
            let start = idx * 2;
            let val = u8::from_str_radix(&parts[4][start..start + 2], 16).map_err(|_| {
                W64OffsetError::InvalidGuidText {
                    text: text.to_string(),
                }
            })?;
            bytes[10 + idx] = val;
        }
        Ok(Self { bytes })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum W64ChunkKind {
    Riff,
    Wave,
    Fmt,
    Fact,
    Data,
    List,
    Junk,
    Bext,
    Unknown,
}

impl W64ChunkKind {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Riff => "RIFF根容器",
            Self::Wave => "WAVE类型标识",
            Self::Fmt => "fmt格式块",
            Self::Fact => "fact采样统计块",
            Self::Data => "data音频数据块",
            Self::List => "list列表块",
            Self::Junk => "junk对齐填充块",
            Self::Bext => "bext广播扩展块",
            Self::Unknown => "未知扩展块",
        }
    }

    pub fn is_singleton(&self) -> bool {
        matches!(self, Self::Riff | Self::Fmt | Self::Data | Self::Fact)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct W64ChunkHeader {
    pub guid: W64Guid,
    pub total_size: u64,
}

impl W64ChunkHeader {
    pub fn new(guid: W64Guid, payload_size: u64) -> Result<Self, W64OffsetError> {
        let total_size = W64_CHUNK_HEADER_BYTES.checked_add(payload_size).ok_or(
            W64OffsetError::OffsetOverflow {
                base: W64_CHUNK_HEADER_BYTES,
                delta: payload_size,
            },
        )?;
        Ok(Self { guid, total_size })
    }

    pub fn encode(&self) -> [u8; 24] {
        let mut buf = [0_u8; 24];
        buf[0..16].copy_from_slice(self.guid.as_bytes());
        buf[16..24].copy_from_slice(&self.total_size.to_le_bytes());
        buf
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, W64OffsetError> {
        let available = bytes.len() as u64;
        if available < W64_CHUNK_HEADER_BYTES {
            return Err(W64OffsetError::HeaderTruncated {
                expected: W64_CHUNK_HEADER_BYTES,
                available,
            });
        }
        let guid = W64Guid::from_slice(&bytes[0..16])?;
        let size_bytes: [u8; 8] = [
            bytes[16], bytes[17], bytes[18], bytes[19], bytes[20], bytes[21], bytes[22], bytes[23],
        ];
        let total_size = u64::from_le_bytes(size_bytes);
        if total_size < W64_CHUNK_HEADER_BYTES {
            return Err(W64OffsetError::ChunkSizeTooSmall {
                chunk_kind: guid.classify().label().to_string(),
                size: total_size,
            });
        }
        Ok(Self { guid, total_size })
    }

    pub fn payload_size(&self) -> Result<u64, W64OffsetError> {
        self.total_size.checked_sub(W64_CHUNK_HEADER_BYTES).ok_or(
            W64OffsetError::ChunkSizeTooSmall {
                chunk_kind: self.guid.classify().label().to_string(),
                size: self.total_size,
            },
        )
    }

    pub fn aligned_span(&self) -> Result<u64, W64OffsetError> {
        align_up(self.total_size, W64_ALIGNMENT_BYTES)
    }

    pub fn padding_bytes(&self) -> Result<u64, W64OffsetError> {
        padding_for(self.total_size, W64_ALIGNMENT_BYTES)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct W64RootHeader {
    pub riff_guid: W64Guid,
    pub total_file_size: u64,
    pub form_guid: W64Guid,
}

impl W64RootHeader {
    pub fn new(total_file_size: u64) -> Result<Self, W64OffsetError> {
        if total_file_size < W64_RIFF_HEADER_BYTES {
            return Err(W64OffsetError::RootSizeTooSmall {
                size: total_file_size,
            });
        }
        Ok(Self {
            riff_guid: W64Guid::riff(),
            total_file_size,
            form_guid: W64Guid::wave(),
        })
    }

    pub fn encode(&self) -> [u8; 40] {
        let mut buf = [0_u8; 40];
        buf[0..16].copy_from_slice(self.riff_guid.as_bytes());
        buf[16..24].copy_from_slice(&self.total_file_size.to_le_bytes());
        buf[24..40].copy_from_slice(self.form_guid.as_bytes());
        buf
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, W64OffsetError> {
        let available = bytes.len() as u64;
        if available < W64_RIFF_HEADER_BYTES {
            return Err(W64OffsetError::HeaderTruncated {
                expected: W64_RIFF_HEADER_BYTES,
                available,
            });
        }
        let riff_guid = W64Guid::from_slice(&bytes[0..16])?;
        if riff_guid != W64Guid::riff() {
            return Err(W64OffsetError::InvalidRootGuid {
                found: riff_guid.to_canonical_string(),
            });
        }
        let size_bytes: [u8; 8] = [
            bytes[16], bytes[17], bytes[18], bytes[19], bytes[20], bytes[21], bytes[22], bytes[23],
        ];
        let total_file_size = u64::from_le_bytes(size_bytes);
        if total_file_size < W64_RIFF_HEADER_BYTES {
            return Err(W64OffsetError::RootSizeTooSmall {
                size: total_file_size,
            });
        }
        let form_guid = W64Guid::from_slice(&bytes[24..40])?;
        if form_guid != W64Guid::wave() {
            return Err(W64OffsetError::InvalidFormGuid {
                found: form_guid.to_canonical_string(),
            });
        }
        Ok(Self {
            riff_guid,
            total_file_size,
            form_guid,
        })
    }

    pub fn requires_64bit_addressing(&self) -> bool {
        self.total_file_size >= W64_FOUR_GIB_BOUNDARY
    }
}

pub fn align_up(value: u64, alignment: u64) -> Result<u64, W64OffsetError> {
    if alignment == 0 || !alignment.is_power_of_two() {
        return Err(W64OffsetError::InvalidAlignmentPower { alignment });
    }
    let mask = alignment - 1;
    let bumped = value
        .checked_add(mask)
        .ok_or(W64OffsetError::OffsetOverflow {
            base: value,
            delta: mask,
        })?;
    Ok(bumped & !mask)
}

pub fn padding_for(value: u64, alignment: u64) -> Result<u64, W64OffsetError> {
    let aligned = align_up(value, alignment)?;
    Ok(aligned - value)
}

pub fn verify_zero_padding(bytes: &[u8], start_offset: u64) -> Result<(), W64OffsetError> {
    for (idx, byte) in bytes.iter().enumerate() {
        if *byte != 0 {
            let offset =
                start_offset
                    .checked_add(idx as u64)
                    .ok_or(W64OffsetError::OffsetOverflow {
                        base: start_offset,
                        delta: idx as u64,
                    })?;
            return Err(W64OffsetError::NonZeroPadding {
                offset,
                byte_value: *byte,
            });
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct W64AuditPolicy {
    pub allow_unknown_chunks: bool,
    pub require_root_size_match: bool,
    pub require_zero_padding: bool,
    pub enforce_signed_i64_limit: bool,
}

impl Default for W64AuditPolicy {
    fn default() -> Self {
        Self {
            allow_unknown_chunks: true,
            require_root_size_match: true,
            require_zero_padding: true,
            enforce_signed_i64_limit: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct W64ChunkSpan {
    pub sequence_index: usize,
    pub guid: W64Guid,
    pub kind: W64ChunkKind,
    pub header_offset: u64,
    pub payload_offset: u64,
    pub logical_size: u64,
    pub payload_size: u64,
    pub physical_span: u64,
    pub padding_bytes: u64,
    pub next_offset: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct W64OffsetAuditReport {
    pub total_file_size: u64,
    pub declared_root_size: u64,
    pub chunk_count: usize,
    pub total_padding_bytes: u64,
    pub is_large_file_64bit: bool,
    pub spans: Vec<W64ChunkSpan>,
    pub kind_offsets: BTreeMap<W64ChunkKind, Vec<u64>>,
    pub unknown_guids: BTreeSet<String>,
    pub fingerprint: u64,
}

impl W64OffsetAuditReport {
    pub fn first_span(&self, kind: W64ChunkKind) -> Option<&W64ChunkSpan> {
        self.spans.iter().find(|span| span.kind == kind)
    }

    pub fn data_payload_range(&self) -> Option<(u64, u64)> {
        self.first_span(W64ChunkKind::Data)
            .map(|span| (span.payload_offset, span.payload_size))
    }
}

pub fn audit_chunk_layout(
    declared_root_size: u64,
    actual_file_size: u64,
    descriptors: &[(u64, W64ChunkHeader)],
    policy: W64AuditPolicy,
) -> Result<W64OffsetAuditReport, W64OffsetError> {
    if declared_root_size < W64_RIFF_HEADER_BYTES {
        return Err(W64OffsetError::RootSizeTooSmall {
            size: declared_root_size,
        });
    }
    if policy.enforce_signed_i64_limit && actual_file_size > i64::MAX as u64 {
        return Err(W64OffsetError::ExceedsSignedSeekLimit {
            offset: actual_file_size,
            limit: i64::MAX as u64,
        });
    }
    if policy.require_root_size_match && declared_root_size != actual_file_size {
        return Err(W64OffsetError::RootSizeMismatch {
            declared_size: declared_root_size,
            actual_size: actual_file_size,
        });
    }

    let mut seen_singletons: BTreeSet<W64ChunkKind> = BTreeSet::new();
    let mut kind_offsets: BTreeMap<W64ChunkKind, Vec<u64>> = BTreeMap::new();
    let mut unknown_guids: BTreeSet<String> = BTreeSet::new();
    let mut spans: Vec<W64ChunkSpan> = Vec::with_capacity(descriptors.len());
    let mut total_padding_bytes = 0_u64;
    let mut cursor = W64_RIFF_HEADER_BYTES;

    for (sequence_index, (header_offset, header)) in descriptors.iter().enumerate() {
        if header_offset % W64_ALIGNMENT_BYTES != 0 {
            return Err(W64OffsetError::UnalignedOffset {
                offset: *header_offset,
                alignment: W64_ALIGNMENT_BYTES,
            });
        }
        if *header_offset < cursor {
            return Err(W64OffsetError::ChunkOverlap {
                previous_end: cursor,
                next_start: *header_offset,
            });
        }
        let kind = header.guid.classify();
        if kind == W64ChunkKind::Unknown {
            let guid_text = header.guid.to_canonical_string();
            if !policy.allow_unknown_chunks {
                return Err(W64OffsetError::UnknownChunkDisallowed { guid: guid_text });
            }
            unknown_guids.insert(guid_text);
        }
        if kind.is_singleton() && !seen_singletons.insert(kind) {
            return Err(W64OffsetError::DuplicateSingletonChunk {
                chunk_kind: kind.label().to_string(),
            });
        }
        let payload_size = header.payload_size()?;
        let physical_span = header.aligned_span()?;
        let padding_bytes = header.padding_bytes()?;
        let payload_offset = header_offset.checked_add(W64_CHUNK_HEADER_BYTES).ok_or(
            W64OffsetError::OffsetOverflow {
                base: *header_offset,
                delta: W64_CHUNK_HEADER_BYTES,
            },
        )?;
        let logical_end =
            header_offset
                .checked_add(header.total_size)
                .ok_or(W64OffsetError::OffsetOverflow {
                    base: *header_offset,
                    delta: header.total_size,
                })?;
        if logical_end > actual_file_size {
            return Err(W64OffsetError::ChunkExceedsFileBoundary {
                chunk_kind: kind.label().to_string(),
                end_offset: logical_end,
                file_size: actual_file_size,
            });
        }
        let next_offset =
            header_offset
                .checked_add(physical_span)
                .ok_or(W64OffsetError::OffsetOverflow {
                    base: *header_offset,
                    delta: physical_span,
                })?;
        if policy.enforce_signed_i64_limit && next_offset > i64::MAX as u64 {
            return Err(W64OffsetError::ExceedsSignedSeekLimit {
                offset: next_offset,
                limit: i64::MAX as u64,
            });
        }

        total_padding_bytes = total_padding_bytes.checked_add(padding_bytes).ok_or(
            W64OffsetError::OffsetOverflow {
                base: total_padding_bytes,
                delta: padding_bytes,
            },
        )?;
        kind_offsets.entry(kind).or_default().push(*header_offset);
        spans.push(W64ChunkSpan {
            sequence_index,
            guid: header.guid,
            kind,
            header_offset: *header_offset,
            payload_offset,
            logical_size: header.total_size,
            payload_size,
            physical_span,
            padding_bytes,
            next_offset,
        });
        cursor = next_offset;
    }

    if !seen_singletons.contains(&W64ChunkKind::Fmt) {
        return Err(W64OffsetError::MissingRequiredChunk {
            chunk_kind: W64ChunkKind::Fmt.label().to_string(),
        });
    }
    if !seen_singletons.contains(&W64ChunkKind::Data) {
        return Err(W64OffsetError::MissingRequiredChunk {
            chunk_kind: W64ChunkKind::Data.label().to_string(),
        });
    }

    let fingerprint = compute_layout_fingerprint(declared_root_size, actual_file_size, &spans);
    Ok(W64OffsetAuditReport {
        total_file_size: actual_file_size,
        declared_root_size,
        chunk_count: spans.len(),
        total_padding_bytes,
        is_large_file_64bit: actual_file_size >= W64_FOUR_GIB_BOUNDARY,
        spans,
        kind_offsets,
        unknown_guids,
        fingerprint,
    })
}

fn fnv1a_update_u64(hash: &mut u64, value: u64) {
    for byte in value.to_le_bytes() {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(FNV1A_PRIME);
    }
}

fn fnv1a_update_bytes(hash: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(FNV1A_PRIME);
    }
}

fn compute_layout_fingerprint(
    declared_root_size: u64,
    actual_file_size: u64,
    spans: &[W64ChunkSpan],
) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    fnv1a_update_u64(&mut hash, declared_root_size);
    fnv1a_update_u64(&mut hash, actual_file_size);
    fnv1a_update_u64(&mut hash, spans.len() as u64);
    for span in spans {
        fnv1a_update_bytes(&mut hash, span.guid.as_bytes());
        fnv1a_update_u64(&mut hash, span.header_offset);
        fnv1a_update_u64(&mut hash, span.logical_size);
        fnv1a_update_u64(&mut hash, span.physical_span);
    }
    hash
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct W64ReadWindow {
    pub stream_offset: u64,
    pub byte_length: u64,
    pub start_frame: u64,
    pub frame_count: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct W64StreamCursor {
    data_payload_offset: u64,
    data_payload_bytes: u64,
    bytes_per_frame: u64,
    total_frames: u64,
    current_frame: u64,
}

impl W64StreamCursor {
    pub fn new(
        data_payload_offset: u64,
        data_payload_bytes: u64,
        channels: u16,
        bits_per_sample: u16,
    ) -> Result<Self, W64OffsetError> {
        if channels == 0 || bits_per_sample == 0 || bits_per_sample % 8 != 0 {
            return Err(W64OffsetError::InvalidFrameLayout {
                channels,
                bits_per_sample,
            });
        }
        if data_payload_offset % W64_ALIGNMENT_BYTES != 0 {
            return Err(W64OffsetError::UnalignedOffset {
                offset: data_payload_offset,
                alignment: W64_ALIGNMENT_BYTES,
            });
        }
        let bytes_per_sample = u64::from(bits_per_sample / 8);
        let bytes_per_frame = u64::from(channels).checked_mul(bytes_per_sample).ok_or(
            W64OffsetError::OffsetOverflow {
                base: u64::from(channels),
                delta: bytes_per_sample,
            },
        )?;
        let data_end = data_payload_offset.checked_add(data_payload_bytes).ok_or(
            W64OffsetError::OffsetOverflow {
                base: data_payload_offset,
                delta: data_payload_bytes,
            },
        )?;
        if data_end > i64::MAX as u64 {
            return Err(W64OffsetError::ExceedsSignedSeekLimit {
                offset: data_end,
                limit: i64::MAX as u64,
            });
        }
        let total_frames = data_payload_bytes / bytes_per_frame;
        Ok(Self {
            data_payload_offset,
            data_payload_bytes,
            bytes_per_frame,
            total_frames,
            current_frame: 0,
        })
    }

    pub fn bytes_per_frame(&self) -> u64 {
        self.bytes_per_frame
    }

    pub fn total_frames(&self) -> u64 {
        self.total_frames
    }

    pub fn current_frame(&self) -> u64 {
        self.current_frame
    }

    pub fn remaining_frames(&self) -> u64 {
        self.total_frames.saturating_sub(self.current_frame)
    }

    pub fn frame_to_stream_offset(&self, frame_index: u64) -> Result<u64, W64OffsetError> {
        if frame_index > self.total_frames {
            return Err(W64OffsetError::InvalidSeekTarget {
                target: frame_index,
                limit: self.total_frames,
            });
        }
        let byte_delta = frame_index.checked_mul(self.bytes_per_frame).ok_or(
            W64OffsetError::OffsetOverflow {
                base: frame_index,
                delta: self.bytes_per_frame,
            },
        )?;
        self.data_payload_offset
            .checked_add(byte_delta)
            .ok_or(W64OffsetError::OffsetOverflow {
                base: self.data_payload_offset,
                delta: byte_delta,
            })
    }

    pub fn stream_offset_to_frame(&self, stream_offset: u64) -> Result<u64, W64OffsetError> {
        let data_end = self
            .data_payload_offset
            .checked_add(self.data_payload_bytes)
            .ok_or(W64OffsetError::OffsetOverflow {
                base: self.data_payload_offset,
                delta: self.data_payload_bytes,
            })?;
        if stream_offset < self.data_payload_offset || stream_offset > data_end {
            return Err(W64OffsetError::InvalidSeekTarget {
                target: stream_offset,
                limit: data_end,
            });
        }
        let relative = stream_offset - self.data_payload_offset;
        Ok(relative / self.bytes_per_frame)
    }

    pub fn seek_frame(&mut self, frame_index: u64) -> Result<u64, W64OffsetError> {
        let offset = self.frame_to_stream_offset(frame_index)?;
        self.current_frame = frame_index;
        Ok(offset)
    }

    pub fn plan_next_read(
        &mut self,
        max_frames: u64,
    ) -> Result<Option<W64ReadWindow>, W64OffsetError> {
        if max_frames == 0 {
            return Err(W64OffsetError::ZeroBlockSize);
        }
        let remaining = self.remaining_frames();
        if remaining == 0 {
            return Ok(None);
        }
        let take_frames = remaining.min(max_frames);
        let start_frame = self.current_frame;
        let stream_offset = self.frame_to_stream_offset(start_frame)?;
        let byte_length = take_frames.checked_mul(self.bytes_per_frame).ok_or(
            W64OffsetError::OffsetOverflow {
                base: take_frames,
                delta: self.bytes_per_frame,
            },
        )?;
        self.current_frame = start_frame + take_frames;
        Ok(Some(W64ReadWindow {
            stream_offset,
            byte_length,
            start_frame,
            frame_count: take_frames,
        }))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct W64PlannedChunk {
    pub guid: W64Guid,
    pub payload_size: u64,
    pub header_offset: u64,
    pub payload_offset: u64,
    pub logical_size: u64,
    pub physical_span: u64,
    pub padding_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct W64LayoutPlan {
    pub root_header: W64RootHeader,
    pub chunks: Vec<W64PlannedChunk>,
    pub total_padding_bytes: u64,
    pub fingerprint: u64,
}

#[derive(Debug, Default, Clone)]
pub struct W64LayoutPlanner {
    entries: Vec<(W64Guid, u64)>,
}

impl W64LayoutPlanner {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    pub fn push_chunk(&mut self, guid: W64Guid, payload_size: u64) -> &mut Self {
        self.entries.push((guid, payload_size));
        self
    }

    pub fn finalize(&self, policy: W64AuditPolicy) -> Result<W64LayoutPlan, W64OffsetError> {
        let mut cursor = W64_RIFF_HEADER_BYTES;
        let mut planned: Vec<W64PlannedChunk> = Vec::with_capacity(self.entries.len());
        let mut descriptors: Vec<(u64, W64ChunkHeader)> = Vec::with_capacity(self.entries.len());
        let mut total_padding_bytes = 0_u64;

        for (guid, payload_size) in &self.entries {
            let header = W64ChunkHeader::new(*guid, *payload_size)?;
            let physical_span = header.aligned_span()?;
            let padding_bytes = header.padding_bytes()?;
            let payload_offset = cursor.checked_add(W64_CHUNK_HEADER_BYTES).ok_or(
                W64OffsetError::OffsetOverflow {
                    base: cursor,
                    delta: W64_CHUNK_HEADER_BYTES,
                },
            )?;
            let next_cursor =
                cursor
                    .checked_add(physical_span)
                    .ok_or(W64OffsetError::OffsetOverflow {
                        base: cursor,
                        delta: physical_span,
                    })?;
            planned.push(W64PlannedChunk {
                guid: *guid,
                payload_size: *payload_size,
                header_offset: cursor,
                payload_offset,
                logical_size: header.total_size,
                physical_span,
                padding_bytes,
            });
            descriptors.push((cursor, header));
            total_padding_bytes = total_padding_bytes.checked_add(padding_bytes).ok_or(
                W64OffsetError::OffsetOverflow {
                    base: total_padding_bytes,
                    delta: padding_bytes,
                },
            )?;
            cursor = next_cursor;
        }

        let report = audit_chunk_layout(cursor, cursor, &descriptors, policy)?;
        let root_header = W64RootHeader::new(cursor)?;
        Ok(W64LayoutPlan {
            root_header,
            chunks: planned,
            total_padding_bytes,
            fingerprint: report.fingerprint,
        })
    }
}

#[cfg(test)]
mod tests;

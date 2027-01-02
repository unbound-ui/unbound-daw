use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

const W64_GUID_BYTES: usize = 16;
const W64_CHUNK_HEADER_BYTES: u64 = 24;
const W64_CONTAINER_HEADER_BYTES: u64 = 40;
const W64_ALIGNMENT_BYTES: u64 = 8;
const W64_FOUR_GIB_LIMIT: u64 = u32::MAX as u64;
const W64_MAX_STANDARD_SCAN_CHUNKS: usize = 65_536;

const GUID_RIFF_BYTES: [u8; 16] = [
    0x72, 0x69, 0x66, 0x66, 0x2E, 0x91, 0xCF, 0x11, 0xA5, 0xD6, 0x28, 0xDB, 0x04, 0xC1, 0x00, 0x00,
];
const GUID_WAVE_BYTES: [u8; 16] = [
    0x77, 0x61, 0x76, 0x65, 0xF3, 0xAC, 0xD3, 0x11, 0x8C, 0xD1, 0x00, 0xC0, 0x4F, 0x8E, 0xDB, 0x8A,
];
const GUID_FMT_BYTES: [u8; 16] = [
    0x66, 0x6D, 0x74, 0x20, 0xF3, 0xAC, 0xD3, 0x11, 0x8C, 0xD1, 0x00, 0xC0, 0x4F, 0x8E, 0xDB, 0x8A,
];
const GUID_DATA_BYTES: [u8; 16] = [
    0x64, 0x61, 0x74, 0x61, 0xF3, 0xAC, 0xD3, 0x11, 0x8C, 0xD1, 0x00, 0xC0, 0x4F, 0x8E, 0xDB, 0x8A,
];
const GUID_FACT_BYTES: [u8; 16] = [
    0x66, 0x61, 0x63, 0x74, 0xF3, 0xAC, 0xD3, 0x11, 0x8C, 0xD1, 0x00, 0xC0, 0x4F, 0x8E, 0xDB, 0x8A,
];
const GUID_LIST_BYTES: [u8; 16] = [
    0x6C, 0x69, 0x73, 0x74, 0x2F, 0x91, 0xCF, 0x11, 0xA5, 0xD6, 0x28, 0xDB, 0x04, 0xC1, 0x00, 0x00,
];
const GUID_JUNK_BYTES: [u8; 16] = [
    0x4A, 0x55, 0x4E, 0x4B, 0xF3, 0xAC, 0xD3, 0x11, 0x8C, 0xD1, 0x00, 0xC0, 0x4F, 0x8E, 0xDB, 0x8A,
];
const GUID_MARK_BYTES: [u8; 16] = [
    0x6D, 0x61, 0x72, 0x6B, 0xF3, 0xAC, 0xD3, 0x11, 0x8C, 0xD1, 0x00, 0xC0, 0x4F, 0x8E, 0xDB, 0x8A,
];
const GUID_SUMM_BYTES: [u8; 16] = [
    0x73, 0x75, 0x6D, 0x6D, 0xF3, 0xAC, 0xD3, 0x11, 0x8C, 0xD1, 0x00, 0xC0, 0x4F, 0x8E, 0xDB, 0x8A,
];
const GUID_BEXT_BYTES: [u8; 16] = [
    0x62, 0x65, 0x78, 0x74, 0xF3, 0xAC, 0xD3, 0x11, 0x8C, 0xD1, 0x00, 0xC0, 0x4F, 0x8E, 0xDB, 0x8A,
];

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Hash)]
pub struct W64Guid([u8; W64_GUID_BYTES]);

impl W64Guid {
    pub fn from_bytes(bytes: [u8; W64_GUID_BYTES]) -> Self {
        Self(bytes)
    }

    pub fn as_bytes(&self) -> &[u8; W64_GUID_BYTES] {
        &self.0
    }

    pub fn riff() -> Self {
        Self(GUID_RIFF_BYTES)
    }

    pub fn wave() -> Self {
        Self(GUID_WAVE_BYTES)
    }

    pub fn fmt_chunk() -> Self {
        Self(GUID_FMT_BYTES)
    }

    pub fn data_chunk() -> Self {
        Self(GUID_DATA_BYTES)
    }

    pub fn fact_chunk() -> Self {
        Self(GUID_FACT_BYTES)
    }

    pub fn list_chunk() -> Self {
        Self(GUID_LIST_BYTES)
    }

    pub fn junk_chunk() -> Self {
        Self(GUID_JUNK_BYTES)
    }

    pub fn mark_chunk() -> Self {
        Self(GUID_MARK_BYTES)
    }

    pub fn summ_chunk() -> Self {
        Self(GUID_SUMM_BYTES)
    }

    pub fn bext_chunk() -> Self {
        Self(GUID_BEXT_BYTES)
    }

    pub fn kind(&self) -> W64ChunkKind {
        match self.0 {
            GUID_RIFF_BYTES => W64ChunkKind::Riff,
            GUID_WAVE_BYTES => W64ChunkKind::Wave,
            GUID_FMT_BYTES => W64ChunkKind::Fmt,
            GUID_DATA_BYTES => W64ChunkKind::Data,
            GUID_FACT_BYTES => W64ChunkKind::Fact,
            GUID_LIST_BYTES => W64ChunkKind::List,
            GUID_JUNK_BYTES => W64ChunkKind::Junk,
            GUID_MARK_BYTES => W64ChunkKind::Mark,
            GUID_SUMM_BYTES => W64ChunkKind::Summ,
            GUID_BEXT_BYTES => W64ChunkKind::Bext,
            _ => W64ChunkKind::Unknown,
        }
    }

    pub fn to_canonical_string(&self) -> String {
        let d1 = u32::from_le_bytes([self.0[0], self.0[1], self.0[2], self.0[3]]);
        let d2 = u16::from_le_bytes([self.0[4], self.0[5]]);
        let d3 = u16::from_le_bytes([self.0[6], self.0[7]]);
        format!(
            "{:08X}-{:04X}-{:04X}-{:02X}{:02X}-{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}",
            d1,
            d2,
            d3,
            self.0[8],
            self.0[9],
            self.0[10],
            self.0[11],
            self.0[12],
            self.0[13],
            self.0[14],
            self.0[15]
        )
    }

    pub fn parse_canonical(input: &str) -> Result<Self, W64SpecError> {
        let trimmed = input
            .strip_prefix('{')
            .and_then(|s| s.strip_suffix('}'))
            .unwrap_or(input);
        let parts: Vec<&str> = trimmed.split('-').collect();
        if parts.len() != 5 {
            return Err(W64SpecError::InvalidGuidText {
                reason: "标准 GUID 文本必须包含 5 段连字符分隔字段".to_string(),
            });
        }
        if parts[0].len() != 8
            || parts[1].len() != 4
            || parts[2].len() != 4
            || parts[3].len() != 4
            || parts[4].len() != 12
        {
            return Err(W64SpecError::InvalidGuidText {
                reason: "标准 GUID 各段十六进制长度必须为 8-4-4-4-12".to_string(),
            });
        }
        let d1 = parse_hex_u32(parts[0])?;
        let d2 = parse_hex_u16(parts[1])?;
        let d3 = parse_hex_u16(parts[2])?;
        let d4_a = parse_hex_u8(&parts[3][0..2])?;
        let d4_b = parse_hex_u8(&parts[3][2..4])?;
        let mut out = [0u8; W64_GUID_BYTES];
        out[0..4].copy_from_slice(&d1.to_le_bytes());
        out[4..6].copy_from_slice(&d2.to_le_bytes());
        out[6..8].copy_from_slice(&d3.to_le_bytes());
        out[8] = d4_a;
        out[9] = d4_b;
        let mut idx = 0usize;
        while idx < 6 {
            let start = idx * 2;
            let end = start + 2;
            out[10 + idx] = parse_hex_u8(&parts[4][start..end])?;
            idx += 1;
        }
        Ok(Self(out))
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Hash)]
pub enum W64ChunkKind {
    Riff,
    Wave,
    Fmt,
    Data,
    Fact,
    List,
    Junk,
    Mark,
    Summ,
    Bext,
    Unknown,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct W64ContainerHeader {
    pub riff_guid: W64Guid,
    pub total_size: u64,
    pub wave_guid: W64Guid,
}

impl W64ContainerHeader {
    pub fn new(total_size: u64) -> Result<Self, W64SpecError> {
        if total_size < W64_CONTAINER_HEADER_BYTES {
            return Err(W64SpecError::InvalidContainerSize {
                declared: total_size,
                minimum: W64_CONTAINER_HEADER_BYTES,
            });
        }
        Ok(Self {
            riff_guid: W64Guid::riff(),
            total_size,
            wave_guid: W64Guid::wave(),
        })
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, W64SpecError> {
        if bytes.len() < W64_CONTAINER_HEADER_BYTES as usize {
            return Err(W64SpecError::BufferTooShort {
                context: "容器头",
                needed: W64_CONTAINER_HEADER_BYTES as usize,
                actual: bytes.len(),
            });
        }
        let riff_guid = copy_guid(&bytes[0..16])?;
        let total_size = copy_u64_le(&bytes[16..24])?;
        let wave_guid = copy_guid(&bytes[24..40])?;
        if riff_guid != W64Guid::riff() {
            return Err(W64SpecError::InvalidRiffGuid {
                actual: riff_guid.to_canonical_string(),
            });
        }
        if wave_guid != W64Guid::wave() {
            return Err(W64SpecError::InvalidWaveGuid {
                actual: wave_guid.to_canonical_string(),
            });
        }
        if total_size < W64_CONTAINER_HEADER_BYTES {
            return Err(W64SpecError::InvalidContainerSize {
                declared: total_size,
                minimum: W64_CONTAINER_HEADER_BYTES,
            });
        }
        Ok(Self {
            riff_guid,
            total_size,
            wave_guid,
        })
    }

    pub fn encode(&self) -> Result<[u8; W64_CONTAINER_HEADER_BYTES as usize], W64SpecError> {
        if self.riff_guid != W64Guid::riff() {
            return Err(W64SpecError::InvalidRiffGuid {
                actual: self.riff_guid.to_canonical_string(),
            });
        }
        if self.wave_guid != W64Guid::wave() {
            return Err(W64SpecError::InvalidWaveGuid {
                actual: self.wave_guid.to_canonical_string(),
            });
        }
        if self.total_size < W64_CONTAINER_HEADER_BYTES {
            return Err(W64SpecError::InvalidContainerSize {
                declared: self.total_size,
                minimum: W64_CONTAINER_HEADER_BYTES,
            });
        }
        let mut out = [0u8; W64_CONTAINER_HEADER_BYTES as usize];
        out[0..16].copy_from_slice(self.riff_guid.as_bytes());
        out[16..24].copy_from_slice(&self.total_size.to_le_bytes());
        out[24..40].copy_from_slice(self.wave_guid.as_bytes());
        Ok(out)
    }

    pub fn exceeds_4gb(&self) -> bool {
        self.total_size > W64_FOUR_GIB_LIMIT
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct W64ChunkHeader {
    pub guid: W64Guid,
    pub chunk_size: u64,
}

impl W64ChunkHeader {
    pub fn new(guid: W64Guid, payload_size: u64) -> Result<Self, W64SpecError> {
        let chunk_size = payload_size.checked_add(W64_CHUNK_HEADER_BYTES).ok_or(
            W64SpecError::ArithmeticOverflow {
                operation: "计算块总长度",
            },
        )?;
        Ok(Self { guid, chunk_size })
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, W64SpecError> {
        if bytes.len() < W64_CHUNK_HEADER_BYTES as usize {
            return Err(W64SpecError::BufferTooShort {
                context: "块头",
                needed: W64_CHUNK_HEADER_BYTES as usize,
                actual: bytes.len(),
            });
        }
        let guid = copy_guid(&bytes[0..16])?;
        let chunk_size = copy_u64_le(&bytes[16..24])?;
        if chunk_size < W64_CHUNK_HEADER_BYTES {
            return Err(W64SpecError::InvalidChunkSize {
                guid: guid.to_canonical_string(),
                declared: chunk_size,
                minimum: W64_CHUNK_HEADER_BYTES,
            });
        }
        Ok(Self { guid, chunk_size })
    }

    pub fn encode(&self) -> Result<[u8; W64_CHUNK_HEADER_BYTES as usize], W64SpecError> {
        if self.chunk_size < W64_CHUNK_HEADER_BYTES {
            return Err(W64SpecError::InvalidChunkSize {
                guid: self.guid.to_canonical_string(),
                declared: self.chunk_size,
                minimum: W64_CHUNK_HEADER_BYTES,
            });
        }
        let mut out = [0u8; W64_CHUNK_HEADER_BYTES as usize];
        out[0..16].copy_from_slice(self.guid.as_bytes());
        out[16..24].copy_from_slice(&self.chunk_size.to_le_bytes());
        Ok(out)
    }

    pub fn payload_size(&self) -> Result<u64, W64SpecError> {
        self.chunk_size
            .checked_sub(W64_CHUNK_HEADER_BYTES)
            .ok_or(W64SpecError::InvalidChunkSize {
                guid: self.guid.to_canonical_string(),
                declared: self.chunk_size,
                minimum: W64_CHUNK_HEADER_BYTES,
            })
    }

    pub fn padded_size(&self) -> Result<u64, W64SpecError> {
        align_up_8(self.chunk_size)
    }

    pub fn padding_bytes(&self) -> Result<u64, W64SpecError> {
        let padded = self.padded_size()?;
        padded
            .checked_sub(self.chunk_size)
            .ok_or(W64SpecError::ArithmeticOverflow {
                operation: "计算 8 字节填充长度",
            })
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct W64ChunkRecord {
    pub guid: W64Guid,
    pub kind: W64ChunkKind,
    pub offset: u64,
    pub chunk_size: u64,
    pub payload_size: u64,
    pub padded_size: u64,
    pub padding_bytes: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct W64DataBoundaryPolicy {
    pub block_align: u16,
    pub allow_over_4gb: bool,
    pub require_strict_file_size: bool,
    pub reject_duplicate_fmt: bool,
    pub reject_duplicate_data: bool,
    pub require_fmt_before_data: bool,
    pub max_chunks: usize,
}

impl W64DataBoundaryPolicy {
    pub fn strict_pcm(block_align: u16) -> Self {
        Self {
            block_align,
            allow_over_4gb: true,
            require_strict_file_size: true,
            reject_duplicate_fmt: true,
            reject_duplicate_data: true,
            require_fmt_before_data: true,
            max_chunks: W64_MAX_STANDARD_SCAN_CHUNKS,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct W64ValidationReport {
    pub total_size: u64,
    pub file_size: u64,
    pub is_over_4gb_container: bool,
    pub is_over_4gb_data: bool,
    pub data_payload_size: u64,
    pub data_frame_count: Option<u64>,
    pub chunk_count: usize,
    pub seen_kinds: BTreeSet<W64ChunkKind>,
    pub unknown_chunk_counts: BTreeMap<W64Guid, usize>,
    pub total_padding_bytes: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct W64ChunkDescriptor {
    pub guid: W64Guid,
    pub offset: u64,
    pub chunk_size: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum W64SpecError {
    BufferTooShort {
        context: &'static str,
        needed: usize,
        actual: usize,
    },
    InvalidGuidText {
        reason: String,
    },
    InvalidRiffGuid {
        actual: String,
    },
    InvalidWaveGuid {
        actual: String,
    },
    InvalidContainerSize {
        declared: u64,
        minimum: u64,
    },
    FileSizeMismatch {
        declared: u64,
        actual: u64,
    },
    InvalidChunkSize {
        guid: String,
        declared: u64,
        minimum: u64,
    },
    UnalignedChunkOffset {
        guid: String,
        offset: u64,
        expected_alignment: u64,
    },
    ChunkOffsetMismatch {
        guid: String,
        expected_offset: u64,
        actual_offset: u64,
    },
    ChunkExceedsContainer {
        guid: String,
        offset: u64,
        chunk_size: u64,
        container_size: u64,
    },
    ArithmeticOverflow {
        operation: &'static str,
    },
    TooManyChunks {
        max_chunks: usize,
    },
    DuplicateChunk {
        chunk_name: &'static str,
    },
    MissingRequiredChunk {
        chunk_name: &'static str,
    },
    DataBeforeFmt,
    Over4GbDisallowed {
        label: &'static str,
        size: u64,
        limit: u64,
    },
    InvalidBlockAlign,
    PartialAudioFrame {
        payload_size: u64,
        block_align: u16,
    },
    TrailingBytes {
        cursor: u64,
        declared_size: u64,
    },
}

impl fmt::Display for W64SpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BufferTooShort {
                context,
                needed,
                actual,
            } => write!(
                f,
                "缓冲区长度不足（{context}）：需要 {needed} 字节，实际仅 {actual} 字节"
            ),
            Self::InvalidGuidText { reason } => write!(f, "GUID 文本格式非法：{reason}"),
            Self::InvalidRiffGuid { actual } => {
                write!(f, "容器头 RIFF GUID 不匹配，实际为 {actual}")
            }
            Self::InvalidWaveGuid { actual } => {
                write!(f, "容器头 WAVE GUID 不匹配，实际为 {actual}")
            }
            Self::InvalidContainerSize { declared, minimum } => {
                write!(
                    f,
                    "容器声明长度非法：声明 {declared} 字节，小于最小头长度 {minimum} 字节"
                )
            }
            Self::FileSizeMismatch { declared, actual } => {
                write!(
                    f,
                    "文件长度与容器声明不一致：声明 {declared} 字节，实际 {actual} 字节"
                )
            }
            Self::InvalidChunkSize {
                guid,
                declared,
                minimum,
            } => write!(
                f,
                "块 {guid} 长度非法：声明 {declared} 字节，小于块头长度 {minimum} 字节"
            ),
            Self::UnalignedChunkOffset {
                guid,
                offset,
                expected_alignment,
            } => write!(
                f,
                "块 {guid} 起始偏移 {offset} 未按 {expected_alignment} 字节对齐"
            ),
            Self::ChunkOffsetMismatch {
                guid,
                expected_offset,
                actual_offset,
            } => write!(
                f,
                "块 {guid} 偏移不连续：期望 {expected_offset}，实际 {actual_offset}"
            ),
            Self::ChunkExceedsContainer {
                guid,
                offset,
                chunk_size,
                container_size,
            } => write!(
                f,
                "块 {guid} 越界：偏移 {offset} 加长度 {chunk_size} 超出容器长度 {container_size}"
            ),
            Self::ArithmeticOverflow { operation } => {
                write!(f, "执行“{operation}”时发生 64 位整数溢出")
            }
            Self::TooManyChunks { max_chunks } => {
                write!(f, "块数量超出上限：{max_chunks}")
            }
            Self::DuplicateChunk { chunk_name } => {
                write!(f, "检测到重复的 {chunk_name} 块")
            }
            Self::MissingRequiredChunk { chunk_name } => {
                write!(f, "缺少必需的 {chunk_name} 块")
            }
            Self::DataBeforeFmt => write!(f, "data 块出现在 fmt 块之前"),
            Self::Over4GbDisallowed { label, size, limit } => {
                write!(
                    f,
                    "{label} 长度 {size} 字节超过 4GB 上限 {limit} 字节，且当前策略不允许超 4GB"
                )
            }
            Self::InvalidBlockAlign => write!(f, "音频帧对齐字节数 block_align 不能为 0"),
            Self::PartialAudioFrame {
                payload_size,
                block_align,
            } => write!(
                f,
                "data 负载长度 {payload_size} 字节不能被 block_align ({block_align}) 整除"
            ),
            Self::TrailingBytes {
                cursor,
                declared_size,
            } => write!(
                f,
                "块遍历结束位置 {cursor} 与容器声明长度 {declared_size} 不一致"
            ),
        }
    }
}

impl Error for W64SpecError {}

pub fn align_up_8(size: u64) -> Result<u64, W64SpecError> {
    let rem = size % W64_ALIGNMENT_BYTES;
    if rem == 0 {
        return Ok(size);
    }
    let pad = W64_ALIGNMENT_BYTES - rem;
    size.checked_add(pad)
        .ok_or(W64SpecError::ArithmeticOverflow {
            operation: "按 8 字节向上对齐",
        })
}

pub fn padding_for_8(size: u64) -> u64 {
    let rem = size % W64_ALIGNMENT_BYTES;
    if rem == 0 {
        0
    } else {
        W64_ALIGNMENT_BYTES - rem
    }
}

pub fn is_aligned_8(offset: u64) -> bool {
    offset % W64_ALIGNMENT_BYTES == 0
}

pub fn validate_descriptors(
    header: &W64ContainerHeader,
    file_size: u64,
    descriptors: &[W64ChunkDescriptor],
    policy: &W64DataBoundaryPolicy,
) -> Result<W64ValidationReport, W64SpecError> {
    if header.riff_guid != W64Guid::riff() {
        return Err(W64SpecError::InvalidRiffGuid {
            actual: header.riff_guid.to_canonical_string(),
        });
    }
    if header.wave_guid != W64Guid::wave() {
        return Err(W64SpecError::InvalidWaveGuid {
            actual: header.wave_guid.to_canonical_string(),
        });
    }
    if header.total_size < W64_CONTAINER_HEADER_BYTES {
        return Err(W64SpecError::InvalidContainerSize {
            declared: header.total_size,
            minimum: W64_CONTAINER_HEADER_BYTES,
        });
    }
    if policy.require_strict_file_size && header.total_size != file_size {
        return Err(W64SpecError::FileSizeMismatch {
            declared: header.total_size,
            actual: file_size,
        });
    }
    if !policy.require_strict_file_size && file_size < header.total_size {
        return Err(W64SpecError::FileSizeMismatch {
            declared: header.total_size,
            actual: file_size,
        });
    }
    if !policy.allow_over_4gb && header.exceeds_4gb() {
        return Err(W64SpecError::Over4GbDisallowed {
            label: "容器",
            size: header.total_size,
            limit: W64_FOUR_GIB_LIMIT,
        });
    }
    if descriptors.len() > policy.max_chunks {
        return Err(W64SpecError::TooManyChunks {
            max_chunks: policy.max_chunks,
        });
    }

    let mut cursor = W64_CONTAINER_HEADER_BYTES;
    let mut seen_fmt = false;
    let mut seen_data = false;
    let mut data_payload_size = 0u64;
    let mut total_padding_bytes = 0u64;
    let mut seen_kinds = BTreeSet::new();
    let mut unknown_chunk_counts: BTreeMap<W64Guid, usize> = BTreeMap::new();

    for desc in descriptors {
        let guid_text = desc.guid.to_canonical_string();
        if !is_aligned_8(desc.offset) {
            return Err(W64SpecError::UnalignedChunkOffset {
                guid: guid_text,
                offset: desc.offset,
                expected_alignment: W64_ALIGNMENT_BYTES,
            });
        }
        if desc.offset != cursor {
            return Err(W64SpecError::ChunkOffsetMismatch {
                guid: guid_text,
                expected_offset: cursor,
                actual_offset: desc.offset,
            });
        }
        if desc.chunk_size < W64_CHUNK_HEADER_BYTES {
            return Err(W64SpecError::InvalidChunkSize {
                guid: guid_text,
                declared: desc.chunk_size,
                minimum: W64_CHUNK_HEADER_BYTES,
            });
        }
        let logical_end =
            desc.offset
                .checked_add(desc.chunk_size)
                .ok_or(W64SpecError::ArithmeticOverflow {
                    operation: "计算块逻辑结束偏移",
                })?;
        if logical_end > header.total_size {
            return Err(W64SpecError::ChunkExceedsContainer {
                guid: guid_text,
                offset: desc.offset,
                chunk_size: desc.chunk_size,
                container_size: header.total_size,
            });
        }
        let padded = align_up_8(desc.chunk_size)?;
        let padding =
            padded
                .checked_sub(desc.chunk_size)
                .ok_or(W64SpecError::ArithmeticOverflow {
                    operation: "计算块对齐填充字节",
                })?;
        let next_cursor =
            desc.offset
                .checked_add(padded)
                .ok_or(W64SpecError::ArithmeticOverflow {
                    operation: "计算下一块起始偏移",
                })?;
        let effective_end = if next_cursor > header.total_size && logical_end == header.total_size {
            logical_end
        } else if next_cursor > header.total_size {
            return Err(W64SpecError::ChunkExceedsContainer {
                guid: guid_text,
                offset: desc.offset,
                chunk_size: padded,
                container_size: header.total_size,
            });
        } else {
            next_cursor
        };

        let payload_size = desc.chunk_size - W64_CHUNK_HEADER_BYTES;
        let kind = desc.guid.kind();
        seen_kinds.insert(kind);
        match kind {
            W64ChunkKind::Fmt => {
                if seen_fmt && policy.reject_duplicate_fmt {
                    return Err(W64SpecError::DuplicateChunk { chunk_name: "fmt" });
                }
                seen_fmt = true;
            }
            W64ChunkKind::Data => {
                if seen_data && policy.reject_duplicate_data {
                    return Err(W64SpecError::DuplicateChunk { chunk_name: "data" });
                }
                if policy.require_fmt_before_data && !seen_fmt {
                    return Err(W64SpecError::DataBeforeFmt);
                }
                if !policy.allow_over_4gb && payload_size > W64_FOUR_GIB_LIMIT {
                    return Err(W64SpecError::Over4GbDisallowed {
                        label: "data 负载",
                        size: payload_size,
                        limit: W64_FOUR_GIB_LIMIT,
                    });
                }
                seen_data = true;
                data_payload_size = payload_size;
            }
            W64ChunkKind::Unknown => {
                let entry = unknown_chunk_counts.entry(desc.guid).or_insert(0);
                *entry = entry
                    .checked_add(1)
                    .ok_or(W64SpecError::ArithmeticOverflow {
                        operation: "统计未知块数量",
                    })?;
            }
            _ => {}
        }

        total_padding_bytes =
            total_padding_bytes
                .checked_add(padding)
                .ok_or(W64SpecError::ArithmeticOverflow {
                    operation: "累计对齐填充字节",
                })?;
        cursor = effective_end;
    }

    if cursor != header.total_size {
        return Err(W64SpecError::TrailingBytes {
            cursor,
            declared_size: header.total_size,
        });
    }
    if !seen_fmt {
        return Err(W64SpecError::MissingRequiredChunk { chunk_name: "fmt" });
    }
    if !seen_data {
        return Err(W64SpecError::MissingRequiredChunk { chunk_name: "data" });
    }

    let data_frame_count = if policy.block_align > 0 {
        let align_u64 = u64::from(policy.block_align);
        if data_payload_size % align_u64 != 0 {
            return Err(W64SpecError::PartialAudioFrame {
                payload_size: data_payload_size,
                block_align: policy.block_align,
            });
        }
        Some(data_payload_size / align_u64)
    } else {
        return Err(W64SpecError::InvalidBlockAlign);
    };

    Ok(W64ValidationReport {
        total_size: header.total_size,
        file_size,
        is_over_4gb_container: header.exceeds_4gb(),
        is_over_4gb_data: data_payload_size > W64_FOUR_GIB_LIMIT,
        data_payload_size,
        data_frame_count,
        chunk_count: descriptors.len(),
        seen_kinds,
        unknown_chunk_counts,
        total_padding_bytes,
    })
}

pub fn scan_chunks(
    bytes: &[u8],
    policy: &W64DataBoundaryPolicy,
) -> Result<(W64ContainerHeader, Vec<W64ChunkRecord>, W64ValidationReport), W64SpecError> {
    let header = W64ContainerHeader::decode(bytes)?;
    let file_size = bytes.len() as u64;
    if policy.require_strict_file_size && header.total_size != file_size {
        return Err(W64SpecError::FileSizeMismatch {
            declared: header.total_size,
            actual: file_size,
        });
    }
    if !policy.require_strict_file_size && file_size < header.total_size {
        return Err(W64SpecError::FileSizeMismatch {
            declared: header.total_size,
            actual: file_size,
        });
    }

    let mut records = Vec::new();
    let mut descriptors = Vec::new();
    let mut cursor = W64_CONTAINER_HEADER_BYTES;
    while cursor < header.total_size {
        if records.len() >= policy.max_chunks {
            return Err(W64SpecError::TooManyChunks {
                max_chunks: policy.max_chunks,
            });
        }
        let start = usize::try_from(cursor).map_err(|_| W64SpecError::ArithmeticOverflow {
            operation: "转换块起始偏移到 usize",
        })?;
        let chunk_header = W64ChunkHeader::decode(&bytes[start..])?;
        let payload_size = chunk_header.payload_size()?;
        let padded_size = chunk_header.padded_size()?;
        let padding_bytes = chunk_header.padding_bytes()?;
        let logical_end = cursor.checked_add(chunk_header.chunk_size).ok_or(
            W64SpecError::ArithmeticOverflow {
                operation: "计算扫描块结束偏移",
            },
        )?;
        if logical_end > header.total_size {
            return Err(W64SpecError::ChunkExceedsContainer {
                guid: chunk_header.guid.to_canonical_string(),
                offset: cursor,
                chunk_size: chunk_header.chunk_size,
                container_size: header.total_size,
            });
        }
        let next_cursor =
            cursor
                .checked_add(padded_size)
                .ok_or(W64SpecError::ArithmeticOverflow {
                    operation: "推进扫描偏移",
                })?;
        let advance_to = if next_cursor > header.total_size && logical_end == header.total_size {
            logical_end
        } else {
            next_cursor
        };

        descriptors.push(W64ChunkDescriptor {
            guid: chunk_header.guid,
            offset: cursor,
            chunk_size: chunk_header.chunk_size,
        });
        records.push(W64ChunkRecord {
            guid: chunk_header.guid,
            kind: chunk_header.guid.kind(),
            offset: cursor,
            chunk_size: chunk_header.chunk_size,
            payload_size,
            padded_size,
            padding_bytes,
        });
        cursor = advance_to;
    }

    let report = validate_descriptors(&header, file_size, &descriptors, policy)?;
    Ok((header, records, report))
}

fn copy_guid(slice: &[u8]) -> Result<W64Guid, W64SpecError> {
    if slice.len() != W64_GUID_BYTES {
        return Err(W64SpecError::BufferTooShort {
            context: "GUID",
            needed: W64_GUID_BYTES,
            actual: slice.len(),
        });
    }
    let mut raw = [0u8; W64_GUID_BYTES];
    raw.copy_from_slice(slice);
    Ok(W64Guid::from_bytes(raw))
}

fn copy_u64_le(slice: &[u8]) -> Result<u64, W64SpecError> {
    if slice.len() != 8 {
        return Err(W64SpecError::BufferTooShort {
            context: "64 位小端整数",
            needed: 8,
            actual: slice.len(),
        });
    }
    let mut raw = [0u8; 8];
    raw.copy_from_slice(slice);
    Ok(u64::from_le_bytes(raw))
}

fn parse_hex_u32(s: &str) -> Result<u32, W64SpecError> {
    u32::from_str_radix(s, 16).map_err(|_| W64SpecError::InvalidGuidText {
        reason: "包含非法十六进制字符".to_string(),
    })
}

fn parse_hex_u16(s: &str) -> Result<u16, W64SpecError> {
    u16::from_str_radix(s, 16).map_err(|_| W64SpecError::InvalidGuidText {
        reason: "包含非法十六进制字符".to_string(),
    })
}

fn parse_hex_u8(s: &str) -> Result<u8, W64SpecError> {
    u8::from_str_radix(s, 16).map_err(|_| W64SpecError::InvalidGuidText {
        reason: "包含非法十六进制字符".to_string(),
    })
}

#[cfg(test)]
mod tests;

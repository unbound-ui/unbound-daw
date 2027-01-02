use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const RIFF_ID: [u8; 4] = *b"RIFF";
const RF64_ID: [u8; 4] = *b"RF64";
const WAVE_ID: [u8; 4] = *b"WAVE";
const DS64_ID: [u8; 4] = *b"ds64";
const JUNK_ID: [u8; 4] = *b"JUNK";
const DATA_ID: [u8; 4] = *b"data";
const DS64_MIN_PAYLOAD_LEN: usize = 28;
const DS64_ENTRY_LEN: usize = 12;
const SENTINEL_U32: u32 = u32::MAX;
const SENTINEL_U64: u64 = u32::MAX as u64;
const CHUNK_HEADER_LEN: u64 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FourCc([u8; 4]);

impl FourCc {
    pub fn from_bytes(bytes: [u8; 4]) -> Self {
        Self(bytes)
    }

    pub fn as_bytes(&self) -> [u8; 4] {
        self.0
    }

    pub fn is_valid_ascii(&self) -> bool {
        self.0.iter().all(|b| *b >= 0x20 && *b <= 0x7E)
    }
}

impl fmt::Display for FourCc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for byte in self.0 {
            if byte >= 0x20 && byte <= 0x7E {
                write!(f, "{}", byte as char)?;
            } else {
                write!(f, "?")?;
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContainerKind {
    Riff,
    Rf64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChunkSizeSource {
    Header32(u32),
    Ds64(u64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlacementMode {
    DowngradeToRiffJunk,
    KeepRf64Ds64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ds64Chunk {
    pub riff_size: u64,
    pub data_size: u64,
    pub sample_count: u64,
    pub table: BTreeMap<[u8; 4], u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rf64HeaderSpec {
    pub container: ContainerKind,
    pub form_type: [u8; 4],
    pub header_riff_size: u32,
    pub header_data_size: u32,
    pub header_fact_samples: Option<u32>,
    pub first_chunk_id: [u8; 4],
    pub first_chunk_size: u64,
    pub ds64: Option<Ds64Chunk>,
    pub data_offset: u64,
    pub block_align: u16,
    pub required_data_alignment: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedRf64Layout {
    pub placement: PlacementMode,
    pub container: ContainerKind,
    pub effective_riff_size: u64,
    pub effective_data_size: u64,
    pub effective_sample_count: u64,
    pub riff_size_source: ChunkSizeSource,
    pub data_size_source: ChunkSizeSource,
    pub frame_count: u64,
    pub padded_data_size: u64,
    pub data_pad_byte_required: bool,
    pub data_end_offset: u64,
    pub extended_sizes: BTreeMap<[u8; 4], u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Rf64ValidationError {
    InvalidFormType([u8; 4]),
    Ds64PayloadTooShort {
        actual: usize,
        min: usize,
    },
    Ds64TableLengthMismatch {
        expected: usize,
        actual: usize,
    },
    Ds64TableCountOverflow(u32),
    Ds64Missing,
    Ds64UnexpectedFirstChunk([u8; 4]),
    Ds64DuplicateChunkId([u8; 4]),
    Ds64ReservedChunkId([u8; 4]),
    Ds64InvalidChunkId([u8; 4]),
    Ds64ChunkSizeMismatch {
        actual: u64,
        expected: u64,
    },
    Ds64SizeTooSmallForData {
        riff_size: u64,
        data_size: u64,
    },
    InvalidPlaceholderChunk([u8; 4]),
    PlaceholderTooSmall {
        actual: u64,
        min: u64,
    },
    PayloadLengthOverflow(usize),
    SentinelWithoutDs64 {
        field: &'static str,
    },
    InvalidBlockAlign(u16),
    DataSizeNotBlockAligned {
        data_size: u64,
        block_align: u16,
    },
    SampleCountMismatch {
        expected: u64,
        actual: u64,
    },
    InvalidRequiredAlignment(u64),
    DataOffsetNotAligned {
        offset: u64,
        alignment: u64,
    },
    OffsetOverflow {
        base: u64,
        delta: u64,
    },
    HeaderSizeMismatch {
        field: &'static str,
        header: u32,
        ds64: u64,
    },
    MissingExtendedChunkSize([u8; 4]),
    RiffRequiresNonSentinelSizes {
        field: &'static str,
    },
}

impl fmt::Display for Rf64ValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidFormType(id) => {
                write!(f, "不支持的容器表单类型：{}", FourCc::from_bytes(*id))
            }
            Self::Ds64PayloadTooShort { actual, min } => {
                write!(f, "长度表载荷过短：实际 {actual} 字节，最少需要 {min} 字节")
            }
            Self::Ds64TableLengthMismatch { expected, actual } => {
                write!(
                    f,
                    "长度表载荷尺寸不匹配：期望 {expected} 字节，实际 {actual} 字节"
                )
            }
            Self::Ds64TableCountOverflow(count) => {
                write!(f, "长度表扩展条目数量溢出：{count}")
            }
            Self::Ds64Missing => {
                write!(f, "缺少必需的扩展长度表块")
            }
            Self::Ds64UnexpectedFirstChunk(id) => {
                write!(
                    f,
                    "首个子块必须为扩展长度表，实际为：{}",
                    FourCc::from_bytes(*id)
                )
            }
            Self::Ds64DuplicateChunkId(id) => {
                write!(f, "扩展长度表中存在重复块标识：{}", FourCc::from_bytes(*id))
            }
            Self::Ds64ReservedChunkId(id) => {
                write!(
                    f,
                    "扩展长度表不允许包含保留块标识：{}",
                    FourCc::from_bytes(*id)
                )
            }
            Self::Ds64InvalidChunkId(id) => {
                write!(
                    f,
                    "扩展长度表包含非法非可见字符块标识：{}",
                    FourCc::from_bytes(*id)
                )
            }
            Self::Ds64ChunkSizeMismatch { actual, expected } => {
                write!(
                    f,
                    "扩展长度表块声明长度不匹配：实际 {actual}，期望 {expected}"
                )
            }
            Self::Ds64SizeTooSmallForData {
                riff_size,
                data_size,
            } => {
                write!(f, "容器总长度 {riff_size} 小于音频数据长度 {data_size}")
            }
            Self::InvalidPlaceholderChunk(id) => {
                write!(f, "降级占位块标识非法：{}", FourCc::from_bytes(*id))
            }
            Self::PlaceholderTooSmall { actual, min } => {
                write!(f, "占位块载荷过小：实际 {actual} 字节，最少需要 {min} 字节")
            }
            Self::PayloadLengthOverflow(len) => {
                write!(f, "载荷长度超出可编码上限：{len}")
            }
            Self::SentinelWithoutDs64 { field } => {
                write!(f, "字段 {field} 使用了 32 位哨兵值但缺少扩展长度表")
            }
            Self::InvalidBlockAlign(align) => {
                write!(f, "帧字节对齐值非法：{align}")
            }
            Self::DataSizeNotBlockAligned {
                data_size,
                block_align,
            } => {
                write!(
                    f,
                    "音频数据长度 {data_size} 不是帧字节对齐 {block_align} 的整数倍"
                )
            }
            Self::SampleCountMismatch { expected, actual } => {
                write!(
                    f,
                    "采样帧数量不一致：按数据长度计算为 {expected}，记录值为 {actual}"
                )
            }
            Self::InvalidRequiredAlignment(align) => {
                write!(f, "数据块对齐要求必须为 2 的幂：{align}")
            }
            Self::DataOffsetNotAligned { offset, alignment } => {
                write!(f, "音频数据起始偏移 {offset} 未按 {alignment} 字节对齐")
            }
            Self::OffsetOverflow { base, delta } => {
                write!(f, "偏移计算溢出：基址 {base}，增量 {delta}")
            }
            Self::HeaderSizeMismatch {
                field,
                header,
                ds64,
            } => {
                write!(
                    f,
                    "字段 {field} 头部长度 {header} 与扩展长度表 {ds64} 不一致"
                )
            }
            Self::MissingExtendedChunkSize(id) => {
                write!(f, "扩展长度表中缺少块标识：{}", FourCc::from_bytes(*id))
            }
            Self::RiffRequiresNonSentinelSizes { field } => {
                write!(f, "标准容器的字段 {field} 不允许使用 32 位哨兵值")
            }
        }
    }
}

impl std::error::Error for Rf64ValidationError {}

pub fn is_sentinel_u32(value: u32) -> bool {
    value == SENTINEL_U32
}

pub fn needs_rf64_for_size(value: u64) -> bool {
    value > SENTINEL_U64
}

pub fn compute_word_aligned_size(size: u64) -> Result<u64, Rf64ValidationError> {
    let pad = size & 1;
    size.checked_add(pad)
        .ok_or(Rf64ValidationError::OffsetOverflow {
            base: size,
            delta: pad,
        })
}

pub fn compute_ds64_payload_size(table_len: usize) -> Result<u64, Rf64ValidationError> {
    let table_bytes = (table_len as u64)
        .checked_mul(DS64_ENTRY_LEN as u64)
        .ok_or(Rf64ValidationError::PayloadLengthOverflow(table_len))?;
    (DS64_MIN_PAYLOAD_LEN as u64)
        .checked_add(table_bytes)
        .ok_or(Rf64ValidationError::PayloadLengthOverflow(table_len))
}

fn is_reserved_table_id(id: [u8; 4]) -> bool {
    id == RIFF_ID
        || id == RF64_ID
        || id == WAVE_ID
        || id == DS64_ID
        || id == DATA_ID
        || id == JUNK_ID
}

fn validate_table_id(id: [u8; 4]) -> Result<(), Rf64ValidationError> {
    if !FourCc::from_bytes(id).is_valid_ascii() {
        return Err(Rf64ValidationError::Ds64InvalidChunkId(id));
    }
    if is_reserved_table_id(id) {
        return Err(Rf64ValidationError::Ds64ReservedChunkId(id));
    }
    Ok(())
}

fn read_u32_le(bytes: &[u8], offset: usize) -> Result<u32, Rf64ValidationError> {
    let slice = bytes
        .get(offset..offset + 4)
        .ok_or(Rf64ValidationError::Ds64PayloadTooShort {
            actual: bytes.len(),
            min: offset + 4,
        })?;
    let mut arr = [0u8; 4];
    arr.copy_from_slice(slice);
    Ok(u32::from_le_bytes(arr))
}

fn read_u64_le(bytes: &[u8], offset: usize) -> Result<u64, Rf64ValidationError> {
    let slice = bytes
        .get(offset..offset + 8)
        .ok_or(Rf64ValidationError::Ds64PayloadTooShort {
            actual: bytes.len(),
            min: offset + 8,
        })?;
    let mut arr = [0u8; 8];
    arr.copy_from_slice(slice);
    Ok(u64::from_le_bytes(arr))
}

pub fn parse_ds64_payload(bytes: &[u8]) -> Result<Ds64Chunk, Rf64ValidationError> {
    if bytes.len() < DS64_MIN_PAYLOAD_LEN {
        return Err(Rf64ValidationError::Ds64PayloadTooShort {
            actual: bytes.len(),
            min: DS64_MIN_PAYLOAD_LEN,
        });
    }
    let riff_size = read_u64_le(bytes, 0)?;
    let data_size = read_u64_le(bytes, 8)?;
    let sample_count = read_u64_le(bytes, 16)?;
    let table_len = read_u32_le(bytes, 24)?;
    let table_count = usize::try_from(table_len)
        .map_err(|_| Rf64ValidationError::Ds64TableCountOverflow(table_len))?;
    let table_bytes = table_count
        .checked_mul(DS64_ENTRY_LEN)
        .ok_or(Rf64ValidationError::Ds64TableCountOverflow(table_len))?;
    let expected_len = DS64_MIN_PAYLOAD_LEN
        .checked_add(table_bytes)
        .ok_or(Rf64ValidationError::Ds64TableCountOverflow(table_len))?;
    if bytes.len() != expected_len {
        return Err(Rf64ValidationError::Ds64TableLengthMismatch {
            expected: expected_len,
            actual: bytes.len(),
        });
    }
    if riff_size < data_size {
        return Err(Rf64ValidationError::Ds64SizeTooSmallForData {
            riff_size,
            data_size,
        });
    }

    let mut table = BTreeMap::new();
    let mut seen = BTreeSet::new();
    for idx in 0..table_count {
        let base = DS64_MIN_PAYLOAD_LEN + idx * DS64_ENTRY_LEN;
        let id_slice =
            bytes
                .get(base..base + 4)
                .ok_or(Rf64ValidationError::Ds64TableLengthMismatch {
                    expected: expected_len,
                    actual: bytes.len(),
                })?;
        let mut id = [0u8; 4];
        id.copy_from_slice(id_slice);
        validate_table_id(id)?;
        if !seen.insert(id) {
            return Err(Rf64ValidationError::Ds64DuplicateChunkId(id));
        }
        let size = read_u64_le(bytes, base + 4)?;
        table.insert(id, size);
    }

    Ok(Ds64Chunk {
        riff_size,
        data_size,
        sample_count,
        table,
    })
}

pub fn encode_ds64_payload(ds64: &Ds64Chunk) -> Result<Vec<u8>, Rf64ValidationError> {
    if ds64.riff_size < ds64.data_size {
        return Err(Rf64ValidationError::Ds64SizeTooSmallForData {
            riff_size: ds64.riff_size,
            data_size: ds64.data_size,
        });
    }
    let table_len_u32 = u32::try_from(ds64.table.len())
        .map_err(|_| Rf64ValidationError::PayloadLengthOverflow(ds64.table.len()))?;
    for id in ds64.table.keys() {
        validate_table_id(*id)?;
    }
    let payload_bytes = ds64
        .table
        .len()
        .checked_mul(DS64_ENTRY_LEN)
        .and_then(|v| v.checked_add(DS64_MIN_PAYLOAD_LEN))
        .ok_or(Rf64ValidationError::PayloadLengthOverflow(ds64.table.len()))?;
    let mut out = Vec::with_capacity(payload_bytes);
    out.extend_from_slice(&ds64.riff_size.to_le_bytes());
    out.extend_from_slice(&ds64.data_size.to_le_bytes());
    out.extend_from_slice(&ds64.sample_count.to_le_bytes());
    out.extend_from_slice(&table_len_u32.to_le_bytes());
    for (id, size) in &ds64.table {
        out.extend_from_slice(id);
        out.extend_from_slice(&size.to_le_bytes());
    }
    Ok(out)
}

pub fn encode_junk_placeholder(payload_len: usize) -> Result<Vec<u8>, Rf64ValidationError> {
    if (payload_len as u64) < DS64_MIN_PAYLOAD_LEN as u64 {
        return Err(Rf64ValidationError::PlaceholderTooSmall {
            actual: payload_len as u64,
            min: DS64_MIN_PAYLOAD_LEN as u64,
        });
    }
    let size_u32 = u32::try_from(payload_len)
        .map_err(|_| Rf64ValidationError::PayloadLengthOverflow(payload_len))?;
    let total = payload_len
        .checked_add(CHUNK_HEADER_LEN as usize)
        .and_then(|v| v.checked_add(payload_len & 1))
        .ok_or(Rf64ValidationError::PayloadLengthOverflow(payload_len))?;
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(&JUNK_ID);
    out.extend_from_slice(&size_u32.to_le_bytes());
    out.resize(total, 0u8);
    Ok(out)
}

pub fn validate_placeholder_chunk(
    chunk_id: [u8; 4],
    payload_len: u64,
    min_ds64_payload: u64,
) -> Result<(), Rf64ValidationError> {
    if chunk_id != JUNK_ID {
        return Err(Rf64ValidationError::InvalidPlaceholderChunk(chunk_id));
    }
    if payload_len < min_ds64_payload {
        return Err(Rf64ValidationError::PlaceholderTooSmall {
            actual: payload_len,
            min: min_ds64_payload,
        });
    }
    Ok(())
}

pub fn downgrade_ds64_to_junk_size(ds64: &Ds64Chunk) -> Result<u64, Rf64ValidationError> {
    let payload = compute_ds64_payload_size(ds64.table.len())?;
    let aligned = compute_word_aligned_size(payload)?;
    CHUNK_HEADER_LEN
        .checked_add(aligned)
        .ok_or(Rf64ValidationError::OffsetOverflow {
            base: CHUNK_HEADER_LEN,
            delta: aligned,
        })
}

pub fn decide_placement(
    riff_size: u64,
    data_size: u64,
    sample_count: u64,
    extended_count: usize,
) -> PlacementMode {
    if needs_rf64_for_size(riff_size)
        || needs_rf64_for_size(data_size)
        || needs_rf64_for_size(sample_count)
        || extended_count > 0
    {
        PlacementMode::KeepRf64Ds64
    } else {
        PlacementMode::DowngradeToRiffJunk
    }
}

pub fn resolve_chunk_size_from_table(
    ds64: &Ds64Chunk,
    chunk_id: [u8; 4],
    header_size: u32,
) -> Result<ChunkSizeSource, Rf64ValidationError> {
    if is_sentinel_u32(header_size) {
        let size = ds64
            .table
            .get(&chunk_id)
            .copied()
            .ok_or(Rf64ValidationError::MissingExtendedChunkSize(chunk_id))?;
        Ok(ChunkSizeSource::Ds64(size))
    } else {
        Ok(ChunkSizeSource::Header32(header_size))
    }
}

pub fn validate_data_alignment(
    data_offset: u64,
    data_size: u64,
    sample_count: u64,
    block_align: u16,
    required_alignment: u64,
    verify_sample_count: bool,
) -> Result<(u64, u64, bool, u64), Rf64ValidationError> {
    if block_align == 0 {
        return Err(Rf64ValidationError::InvalidBlockAlign(block_align));
    }
    let align_u64 = block_align as u64;
    if data_size % align_u64 != 0 {
        return Err(Rf64ValidationError::DataSizeNotBlockAligned {
            data_size,
            block_align,
        });
    }
    let frame_count = data_size / align_u64;
    if verify_sample_count && frame_count != sample_count {
        return Err(Rf64ValidationError::SampleCountMismatch {
            expected: frame_count,
            actual: sample_count,
        });
    }
    if required_alignment == 0 || !required_alignment.is_power_of_two() {
        return Err(Rf64ValidationError::InvalidRequiredAlignment(
            required_alignment,
        ));
    }
    if data_offset % required_alignment != 0 {
        return Err(Rf64ValidationError::DataOffsetNotAligned {
            offset: data_offset,
            alignment: required_alignment,
        });
    }
    let padded_data_size = compute_word_aligned_size(data_size)?;
    let pad_required = (data_size & 1) == 1;
    let data_end_offset =
        data_offset
            .checked_add(padded_data_size)
            .ok_or(Rf64ValidationError::OffsetOverflow {
                base: data_offset,
                delta: padded_data_size,
            })?;
    Ok((frame_count, padded_data_size, pad_required, data_end_offset))
}

pub fn resolve_rf64_layout(
    spec: &Rf64HeaderSpec,
    verify_sample_count: bool,
) -> Result<ResolvedRf64Layout, Rf64ValidationError> {
    if spec.form_type != WAVE_ID {
        return Err(Rf64ValidationError::InvalidFormType(spec.form_type));
    }

    match spec.container {
        ContainerKind::Riff => {
            if is_sentinel_u32(spec.header_riff_size) {
                return Err(Rf64ValidationError::RiffRequiresNonSentinelSizes {
                    field: "riff_size",
                });
            }
            if is_sentinel_u32(spec.header_data_size) {
                return Err(Rf64ValidationError::RiffRequiresNonSentinelSizes {
                    field: "data_size",
                });
            }
            if let Some(ds64) = &spec.ds64 {
                let expected = compute_ds64_payload_size(ds64.table.len())?;
                if spec.first_chunk_id == JUNK_ID {
                    validate_placeholder_chunk(
                        spec.first_chunk_id,
                        spec.first_chunk_size,
                        expected,
                    )?;
                }
            }
            let effective_riff_size = spec.header_riff_size as u64;
            let effective_data_size = spec.header_data_size as u64;
            if effective_riff_size < effective_data_size {
                return Err(Rf64ValidationError::Ds64SizeTooSmallForData {
                    riff_size: effective_riff_size,
                    data_size: effective_data_size,
                });
            }
            let block_align_u64 = if spec.block_align == 0 {
                return Err(Rf64ValidationError::InvalidBlockAlign(spec.block_align));
            } else {
                spec.block_align as u64
            };
            let inferred_samples = spec
                .header_fact_samples
                .map(|v| v as u64)
                .unwrap_or(effective_data_size / block_align_u64);
            let (frame_count, padded_data_size, data_pad_byte_required, data_end_offset) =
                validate_data_alignment(
                    spec.data_offset,
                    effective_data_size,
                    inferred_samples,
                    spec.block_align,
                    spec.required_data_alignment,
                    verify_sample_count,
                )?;
            Ok(ResolvedRf64Layout {
                placement: PlacementMode::DowngradeToRiffJunk,
                container: ContainerKind::Riff,
                effective_riff_size,
                effective_data_size,
                effective_sample_count: inferred_samples,
                riff_size_source: ChunkSizeSource::Header32(spec.header_riff_size),
                data_size_source: ChunkSizeSource::Header32(spec.header_data_size),
                frame_count,
                padded_data_size,
                data_pad_byte_required,
                data_end_offset,
                extended_sizes: BTreeMap::new(),
            })
        }
        ContainerKind::Rf64 => {
            if spec.first_chunk_id != DS64_ID {
                return Err(Rf64ValidationError::Ds64UnexpectedFirstChunk(
                    spec.first_chunk_id,
                ));
            }
            let ds64 = spec.ds64.as_ref().ok_or(Rf64ValidationError::Ds64Missing)?;
            let expected_ds64_size = compute_ds64_payload_size(ds64.table.len())?;
            if spec.first_chunk_size != expected_ds64_size {
                return Err(Rf64ValidationError::Ds64ChunkSizeMismatch {
                    actual: spec.first_chunk_size,
                    expected: expected_ds64_size,
                });
            }
            if ds64.riff_size < ds64.data_size {
                return Err(Rf64ValidationError::Ds64SizeTooSmallForData {
                    riff_size: ds64.riff_size,
                    data_size: ds64.data_size,
                });
            }
            for id in ds64.table.keys() {
                validate_table_id(*id)?;
            }

            let riff_size_source = if is_sentinel_u32(spec.header_riff_size) {
                ChunkSizeSource::Ds64(ds64.riff_size)
            } else {
                if spec.header_riff_size as u64 != ds64.riff_size {
                    return Err(Rf64ValidationError::HeaderSizeMismatch {
                        field: "riff_size",
                        header: spec.header_riff_size,
                        ds64: ds64.riff_size,
                    });
                }
                ChunkSizeSource::Header32(spec.header_riff_size)
            };

            let data_size_source = if is_sentinel_u32(spec.header_data_size) {
                ChunkSizeSource::Ds64(ds64.data_size)
            } else {
                if spec.header_data_size as u64 != ds64.data_size {
                    return Err(Rf64ValidationError::HeaderSizeMismatch {
                        field: "data_size",
                        header: spec.header_data_size,
                        ds64: ds64.data_size,
                    });
                }
                ChunkSizeSource::Header32(spec.header_data_size)
            };

            let (frame_count, padded_data_size, data_pad_byte_required, data_end_offset) =
                validate_data_alignment(
                    spec.data_offset,
                    ds64.data_size,
                    ds64.sample_count,
                    spec.block_align,
                    spec.required_data_alignment,
                    verify_sample_count,
                )?;

            let placement = decide_placement(
                ds64.riff_size,
                ds64.data_size,
                ds64.sample_count,
                ds64.table.len(),
            );

            Ok(ResolvedRf64Layout {
                placement,
                container: ContainerKind::Rf64,
                effective_riff_size: ds64.riff_size,
                effective_data_size: ds64.data_size,
                effective_sample_count: ds64.sample_count,
                riff_size_source,
                data_size_source,
                frame_count,
                padded_data_size,
                data_pad_byte_required,
                data_end_offset,
                extended_sizes: ds64.table.clone(),
            })
        }
    }
}

#[cfg(test)]
mod tests;

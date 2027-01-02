use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const RIFF_ID: [u8; 4] = *b"RIFF";
const RF64_ID: [u8; 4] = *b"RF64";
const WAVE_ID: [u8; 4] = *b"WAVE";
const DS64_ID: [u8; 4] = *b"ds64";
const DATA_ID: [u8; 4] = *b"data";
const JUNK_ID: [u8; 4] = *b"JUNK";
const FMT_ID: [u8; 4] = *b"fmt ";
const SIZE_SENTINEL_U32: u32 = u32::MAX;
const DS64_FIXED_BODY_LEN: u64 = 28;
const DS64_TABLE_ENTRY_LEN: u64 = 12;
const CONTAINER_HEADER_LEN: u64 = 12;
const CHUNK_HEADER_LEN: u64 = 8;
const WAVE_FORM_ID_LEN: u64 = 4;

pub fn rf64_sentinel_u32() -> u32 {
    SIZE_SENTINEL_U32
}

pub fn ds64_min_payload_bytes() -> u64 {
    DS64_FIXED_BODY_LEN
}

pub fn ds64_table_entry_bytes() -> u64 {
    DS64_TABLE_ENTRY_LEN
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ChunkId(pub [u8; 4]);

impl ChunkId {
    pub fn from_bytes(bytes: [u8; 4]) -> Self {
        Self(bytes)
    }

    pub fn as_bytes(self) -> [u8; 4] {
        self.0
    }

    pub fn is_valid_fourcc(self) -> bool {
        let has_non_space = self.0.iter().any(|&b| b != b' ');
        has_non_space && self.0.iter().all(|&b| (0x20..=0x7E).contains(&b))
    }

    pub fn display_ascii(self) -> String {
        let mut out = String::with_capacity(4);
        for b in self.0 {
            if (0x20..=0x7E).contains(&b) {
                out.push(b as char);
            } else {
                out.push('?');
            }
        }
        out
    }

    pub fn is_reserved_table_id(self) -> bool {
        self.0 == RIFF_ID
            || self.0 == RF64_ID
            || self.0 == WAVE_ID
            || self.0 == DS64_ID
            || self.0 == DATA_ID
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContainerForm {
    RiffWave,
    Rf64Wave,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContainerHeader {
    pub form: ContainerForm,
    pub declared_size_u32: u32,
    pub wave_id: ChunkId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChunkSize64Entry {
    pub chunk_id: ChunkId,
    pub chunk_size: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ds64Chunk {
    pub declared_ck_size_u32: u32,
    pub riff_size: u64,
    pub data_size: u64,
    pub sample_count: u64,
    pub table_length: u32,
    pub table: Vec<ChunkSize64Entry>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioFormatSpec {
    pub channels: u16,
    pub sample_rate: u32,
    pub bits_per_sample: u16,
    pub block_align: u16,
    pub byte_rate: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScannedChunkHeader {
    pub chunk_id: ChunkId,
    pub header_size_u32: u32,
    pub offset: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rf64ValidationConfig {
    pub max_table_entries: u32,
    pub max_riff_size_bytes: u64,
    pub max_chunk_size_bytes: u64,
    pub require_sentinel_for_large_rf64: bool,
    pub require_ds64_first: bool,
    pub reject_non_ascii_fourcc: bool,
    pub allow_unlisted_padding_bytes: u64,
}

impl Default for Rf64ValidationConfig {
    fn default() -> Self {
        Self {
            max_table_entries: 4096,
            max_riff_size_bytes: 1_u64 << 50,
            max_chunk_size_bytes: 1_u64 << 50,
            require_sentinel_for_large_rf64: true,
            require_ds64_first: true,
            reject_non_ascii_fourcc: true,
            allow_unlisted_padding_bytes: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rf64ValidationReport {
    pub form: ContainerForm,
    pub requires_rf64: bool,
    pub can_downgrade_to_riff: bool,
    pub riff_size: u64,
    pub data_size: u64,
    pub sample_count: u64,
    pub ds64_payload_bytes: u64,
    pub minimum_riff_bytes: u64,
    pub effective_chunk_sizes: BTreeMap<[u8; 4], u64>,
    pub sentinel_chunks: BTreeSet<[u8; 4]>,
    pub duration_millis: Option<u64>,
    pub table_entry_count: usize,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Rf64SpecError {
    HeaderTooShort {
        expected: usize,
        actual: usize,
    },
    UnsupportedContainerId {
        found: String,
    },
    InvalidWaveFormId {
        found: String,
    },
    Ds64ChunkTooShort {
        expected: usize,
        actual: usize,
    },
    InvalidDs64ChunkId {
        found: String,
    },
    Ds64SizeBelowMinimum {
        declared: u32,
        minimum: u64,
    },
    Ds64TableLengthOverflow {
        table_length: u32,
    },
    Ds64TableTooLarge {
        table_length: u32,
        limit: u32,
    },
    Ds64DeclaredSizeMismatch {
        declared: u32,
        expected: u64,
    },
    Ds64BufferLengthMismatch {
        expected: u64,
        actual: usize,
    },
    Ds64NotFirstChunk {
        first_chunk_id: String,
    },
    MissingSentinelOnLargeRiff {
        declared_u32: u32,
        riff_size: u64,
    },
    MissingSentinelOnLargeChunk {
        chunk_id: String,
        declared_u32: u32,
        effective_size: u64,
    },
    MissingDs64TableEntry {
        chunk_id: String,
    },
    DuplicateDs64TableEntry {
        chunk_id: String,
    },
    ReservedChunkIdInTable {
        chunk_id: String,
    },
    InvalidFourCc {
        chunk_id: String,
    },
    RiffSizeOverflow,
    RiffSizeLimitExceeded {
        riff_size: u64,
        limit: u64,
    },
    ChunkSizeLimitExceeded {
        chunk_id: String,
        chunk_size: u64,
        limit: u64,
    },
    RiffSizeBelowMinimum {
        riff_size: u64,
        minimum: u64,
    },
    InvalidAudioFormat {
        reason: String,
    },
    SampleTableOverflow {
        sample_count: u64,
        block_align: u16,
    },
    SampleCountDataSizeMismatch {
        sample_count: u64,
        block_align: u16,
        expected_data_bytes: u64,
        actual_data_bytes: u64,
    },
    DataSizeNotFrameAligned {
        data_size: u64,
        block_align: u16,
        remainder: u64,
    },
    ChunkRangeOverflow {
        chunk_id: String,
        offset: u64,
        size: u64,
    },
    ChunkExceedsRiffBounds {
        chunk_id: String,
        end_offset: u64,
        riff_end_offset: u64,
    },
    InvalidConfig {
        reason: String,
    },
}

impl Rf64SpecError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::HeaderTooShort { expected, actual } => {
                format!("容器头长度不足：至少需要 {expected} 字节，实际 {actual} 字节")
            }
            Self::UnsupportedContainerId { found } => {
                format!("不支持的容器标识：{found}，仅允许 RIFF 或 RF64")
            }
            Self::InvalidWaveFormId { found } => {
                format!("无效的容器表单标识：{found}，预期为 WAVE")
            }
            Self::Ds64ChunkTooShort { expected, actual } => {
                format!("ds64 块字节数不足：至少需要 {expected} 字节，实际 {actual} 字节")
            }
            Self::InvalidDs64ChunkId { found } => {
                format!("ds64 块标识错误：预期为 ds64，实际为 {found}")
            }
            Self::Ds64SizeBelowMinimum { declared, minimum } => {
                format!("ds64 声明长度 {declared} 小于最小定长负载 {minimum} 字节")
            }
            Self::Ds64TableLengthOverflow { table_length } => {
                format!("ds64 扩展块表项数 {table_length} 计算长度时发生整数溢出")
            }
            Self::Ds64TableTooLarge {
                table_length,
                limit,
            } => {
                format!("ds64 扩展块表项数 {table_length} 超过安全上限 {limit}")
            }
            Self::Ds64DeclaredSizeMismatch { declared, expected } => {
                format!("ds64 块头声明长度 {declared} 与表结构计算长度 {expected} 不一致")
            }
            Self::Ds64BufferLengthMismatch { expected, actual } => {
                format!("ds64 缓冲区长度 {actual} 与完整块预期长度 {expected} 不一致")
            }
            Self::Ds64NotFirstChunk { first_chunk_id } => {
                format!("RF64 规范要求 ds64 为首个子块，但实际首块为 {first_chunk_id}")
            }
            Self::MissingSentinelOnLargeRiff {
                declared_u32,
                riff_size,
            } => {
                format!(
                    "RF64 总长度 {riff_size} 超过 32 位上限，但容器头未填入占位值 0xFFFFFFFF（实际 {declared_u32:#010X}）"
                )
            }
            Self::MissingSentinelOnLargeChunk {
                chunk_id,
                declared_u32,
                effective_size,
            } => {
                format!(
                    "子块 {chunk_id} 的 64 位长度 {effective_size} 超过 32 位上限，但块头未填入占位值 0xFFFFFFFF（实际 {declared_u32:#010X}）"
                )
            }
            Self::MissingDs64TableEntry { chunk_id } => {
                format!("子块 {chunk_id} 使用了 32 位溢出占位值，但 ds64 扩展表中缺少对应记录")
            }
            Self::DuplicateDs64TableEntry { chunk_id } => {
                format!("ds64 扩展表中存在重复的子块标识：{chunk_id}")
            }
            Self::ReservedChunkIdInTable { chunk_id } => {
                format!("ds64 扩展表禁止收录保留标识：{chunk_id}")
            }
            Self::InvalidFourCc { chunk_id } => {
                format!("发现非法 FourCC 子块标识：{chunk_id}")
            }
            Self::RiffSizeOverflow => "RF64 总长度或子块累计长度计算时发生整数溢出".to_string(),
            Self::RiffSizeLimitExceeded { riff_size, limit } => {
                format!("RF64 容器总长度 {riff_size} 超过配置上限 {limit} 字节")
            }
            Self::ChunkSizeLimitExceeded {
                chunk_id,
                chunk_size,
                limit,
            } => {
                format!("子块 {chunk_id} 长度 {chunk_size} 超过配置上限 {limit} 字节")
            }
            Self::RiffSizeBelowMinimum { riff_size, minimum } => {
                format!("RF64 容器声明总长度 {riff_size} 小于最小必需字节数 {minimum}")
            }
            Self::InvalidAudioFormat { reason } => {
                format!("音频格式参数无效：{reason}")
            }
            Self::SampleTableOverflow {
                sample_count,
                block_align,
            } => {
                format!(
                    "采样帧数 {sample_count} 与块对齐 {block_align} 字节相乘时发生 64 位整数溢出"
                )
            }
            Self::SampleCountDataSizeMismatch {
                sample_count,
                block_align,
                expected_data_bytes,
                actual_data_bytes,
            } => {
                format!(
                    "ds64 采样帧数 {sample_count}（块对齐 {block_align}）对应 {expected_data_bytes} 字节，与 data_size {actual_data_bytes} 不一致"
                )
            }
            Self::DataSizeNotFrameAligned {
                data_size,
                block_align,
                remainder,
            } => {
                format!(
                    "data_size {data_size} 未按块对齐 {block_align} 字节整除，余 {remainder} 字节"
                )
            }
            Self::ChunkRangeOverflow {
                chunk_id,
                offset,
                size,
            } => {
                format!("子块 {chunk_id} 偏移 {offset} 与长度 {size} 计算区间时发生溢出")
            }
            Self::ChunkExceedsRiffBounds {
                chunk_id,
                end_offset,
                riff_end_offset,
            } => {
                format!("子块 {chunk_id} 结束偏移 {end_offset} 超出容器边界 {riff_end_offset}")
            }
            Self::InvalidConfig { reason } => {
                format!("校验配置无效：{reason}")
            }
        }
    }
}

impl fmt::Display for Rf64SpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for Rf64SpecError {}

pub fn validate_config(config: &Rf64ValidationConfig) -> Result<(), Rf64SpecError> {
    if config.max_table_entries == 0 {
        return Err(Rf64SpecError::InvalidConfig {
            reason: "扩展表最大项数必须大于 0".to_string(),
        });
    }
    if config.max_riff_size_bytes < WAVE_FORM_ID_LEN + CHUNK_HEADER_LEN + DS64_FIXED_BODY_LEN {
        return Err(Rf64SpecError::InvalidConfig {
            reason: "容器总长度上限小于最小 RF64 头与 ds64 块长度".to_string(),
        });
    }
    if config.max_chunk_size_bytes < DS64_FIXED_BODY_LEN {
        return Err(Rf64SpecError::InvalidConfig {
            reason: "单块最大长度上限小于 ds64 最小定长负载".to_string(),
        });
    }
    Ok(())
}

pub fn padded_chunk_size_u64(size: u64) -> Result<u64, Rf64SpecError> {
    let pad = size & 1;
    size.checked_add(pad).ok_or(Rf64SpecError::RiffSizeOverflow)
}

pub fn expected_ds64_body_len(table_length: u32) -> Result<u64, Rf64SpecError> {
    let table_bytes = u64::from(table_length)
        .checked_mul(DS64_TABLE_ENTRY_LEN)
        .ok_or(Rf64SpecError::Ds64TableLengthOverflow { table_length })?;
    DS64_FIXED_BODY_LEN
        .checked_add(table_bytes)
        .ok_or(Rf64SpecError::Ds64TableLengthOverflow { table_length })
}

pub fn parse_container_header(bytes: &[u8]) -> Result<ContainerHeader, Rf64SpecError> {
    if bytes.len() < CONTAINER_HEADER_LEN as usize {
        return Err(Rf64SpecError::HeaderTooShort {
            expected: CONTAINER_HEADER_LEN as usize,
            actual: bytes.len(),
        });
    }
    let container_id = [bytes[0], bytes[1], bytes[2], bytes[3]];
    let form = if container_id == RIFF_ID {
        ContainerForm::RiffWave
    } else if container_id == RF64_ID {
        ContainerForm::Rf64Wave
    } else {
        return Err(Rf64SpecError::UnsupportedContainerId {
            found: ChunkId(container_id).display_ascii(),
        });
    };
    let declared_size_u32 = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
    let wave_id = ChunkId([bytes[8], bytes[9], bytes[10], bytes[11]]);
    if wave_id.0 != WAVE_ID {
        return Err(Rf64SpecError::InvalidWaveFormId {
            found: wave_id.display_ascii(),
        });
    }
    Ok(ContainerHeader {
        form,
        declared_size_u32,
        wave_id,
    })
}

pub fn parse_ds64_chunk(
    bytes: &[u8],
    config: &Rf64ValidationConfig,
) -> Result<Ds64Chunk, Rf64SpecError> {
    validate_config(config)?;
    let min_total = (CHUNK_HEADER_LEN + DS64_FIXED_BODY_LEN) as usize;
    if bytes.len() < min_total {
        return Err(Rf64SpecError::Ds64ChunkTooShort {
            expected: min_total,
            actual: bytes.len(),
        });
    }
    let chunk_id = ChunkId([bytes[0], bytes[1], bytes[2], bytes[3]]);
    if chunk_id.0 != DS64_ID {
        return Err(Rf64SpecError::InvalidDs64ChunkId {
            found: chunk_id.display_ascii(),
        });
    }
    let declared_ck_size_u32 = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
    if u64::from(declared_ck_size_u32) < DS64_FIXED_BODY_LEN {
        return Err(Rf64SpecError::Ds64SizeBelowMinimum {
            declared: declared_ck_size_u32,
            minimum: DS64_FIXED_BODY_LEN,
        });
    }
    let riff_size = read_u64_le(bytes, 8)?;
    let data_size = read_u64_le(bytes, 16)?;
    let sample_count = read_u64_le(bytes, 24)?;
    let table_length = u32::from_le_bytes([bytes[32], bytes[33], bytes[34], bytes[35]]);
    if table_length > config.max_table_entries {
        return Err(Rf64SpecError::Ds64TableTooLarge {
            table_length,
            limit: config.max_table_entries,
        });
    }
    let expected_body = expected_ds64_body_len(table_length)?;
    if u64::from(declared_ck_size_u32) != expected_body {
        return Err(Rf64SpecError::Ds64DeclaredSizeMismatch {
            declared: declared_ck_size_u32,
            expected: expected_body,
        });
    }
    let expected_total = CHUNK_HEADER_LEN
        .checked_add(expected_body)
        .ok_or(Rf64SpecError::Ds64TableLengthOverflow { table_length })?;
    if bytes.len() as u64 != expected_total {
        return Err(Rf64SpecError::Ds64BufferLengthMismatch {
            expected: expected_total,
            actual: bytes.len(),
        });
    }
    let mut table = Vec::with_capacity(table_length as usize);
    let mut cursor = 36_usize;
    for _ in 0..table_length {
        let entry_id = ChunkId([
            bytes[cursor],
            bytes[cursor + 1],
            bytes[cursor + 2],
            bytes[cursor + 3],
        ]);
        let entry_size = read_u64_le(bytes, cursor + 4)?;
        table.push(ChunkSize64Entry {
            chunk_id: entry_id,
            chunk_size: entry_size,
        });
        cursor += DS64_TABLE_ENTRY_LEN as usize;
    }
    let chunk = Ds64Chunk {
        declared_ck_size_u32,
        riff_size,
        data_size,
        sample_count,
        table_length,
        table,
    };
    validate_ds64_table(&chunk, config)?;
    Ok(chunk)
}

pub fn encode_ds64_chunk(
    chunk: &Ds64Chunk,
    config: &Rf64ValidationConfig,
) -> Result<Vec<u8>, Rf64SpecError> {
    validate_config(config)?;
    let actual_len =
        u32::try_from(chunk.table.len()).map_err(|_| Rf64SpecError::Ds64TableLengthOverflow {
            table_length: u32::MAX,
        })?;
    if actual_len != chunk.table_length {
        return Err(Rf64SpecError::Ds64DeclaredSizeMismatch {
            declared: chunk.table_length,
            expected: chunk.table.len() as u64,
        });
    }
    if chunk.table_length > config.max_table_entries {
        return Err(Rf64SpecError::Ds64TableTooLarge {
            table_length: chunk.table_length,
            limit: config.max_table_entries,
        });
    }
    let expected_body = expected_ds64_body_len(chunk.table_length)?;
    let expected_body_u32 =
        u32::try_from(expected_body).map_err(|_| Rf64SpecError::Ds64TableLengthOverflow {
            table_length: chunk.table_length,
        })?;
    if chunk.declared_ck_size_u32 != expected_body_u32 {
        return Err(Rf64SpecError::Ds64DeclaredSizeMismatch {
            declared: chunk.declared_ck_size_u32,
            expected: expected_body,
        });
    }
    validate_ds64_table(chunk, config)?;
    let total_len = usize::try_from(CHUNK_HEADER_LEN.checked_add(expected_body).ok_or(
        Rf64SpecError::Ds64TableLengthOverflow {
            table_length: chunk.table_length,
        },
    )?)
    .map_err(|_| Rf64SpecError::Ds64TableLengthOverflow {
        table_length: chunk.table_length,
    })?;
    let mut out = Vec::with_capacity(total_len);
    out.extend_from_slice(&DS64_ID);
    out.extend_from_slice(&expected_body_u32.to_le_bytes());
    out.extend_from_slice(&chunk.riff_size.to_le_bytes());
    out.extend_from_slice(&chunk.data_size.to_le_bytes());
    out.extend_from_slice(&chunk.sample_count.to_le_bytes());
    out.extend_from_slice(&chunk.table_length.to_le_bytes());
    for entry in &chunk.table {
        out.extend_from_slice(&entry.chunk_id.0);
        out.extend_from_slice(&entry.chunk_size.to_le_bytes());
    }
    Ok(out)
}

pub fn validate_audio_format(fmt_spec: &AudioFormatSpec) -> Result<(), Rf64SpecError> {
    if fmt_spec.channels == 0 {
        return Err(Rf64SpecError::InvalidAudioFormat {
            reason: "声道数必须大于 0".to_string(),
        });
    }
    if fmt_spec.sample_rate == 0 {
        return Err(Rf64SpecError::InvalidAudioFormat {
            reason: "采样率必须大于 0".to_string(),
        });
    }
    if fmt_spec.bits_per_sample == 0 || fmt_spec.bits_per_sample % 8 != 0 {
        return Err(Rf64SpecError::InvalidAudioFormat {
            reason: format!(
                "位深 {} 必须为大于 0 的 8 位整数倍",
                fmt_spec.bits_per_sample
            ),
        });
    }
    let bytes_per_sample = fmt_spec.bits_per_sample / 8;
    let expected_block_align =
        fmt_spec
            .channels
            .checked_mul(bytes_per_sample)
            .ok_or_else(|| Rf64SpecError::InvalidAudioFormat {
                reason: "块对齐字节数计算溢出".to_string(),
            })?;
    if fmt_spec.block_align != expected_block_align {
        return Err(Rf64SpecError::InvalidAudioFormat {
            reason: format!(
                "块对齐 {} 与声道数*字节深度计算值 {} 不一致",
                fmt_spec.block_align, expected_block_align
            ),
        });
    }
    let expected_byte_rate = fmt_spec
        .sample_rate
        .checked_mul(u32::from(fmt_spec.block_align))
        .ok_or_else(|| Rf64SpecError::InvalidAudioFormat {
            reason: "字节率计算溢出".to_string(),
        })?;
    if fmt_spec.byte_rate != expected_byte_rate {
        return Err(Rf64SpecError::InvalidAudioFormat {
            reason: format!(
                "字节率 {} 与采样率*块对齐计算值 {} 不一致",
                fmt_spec.byte_rate, expected_byte_rate
            ),
        });
    }
    Ok(())
}

pub fn validate_rf64_spec(
    header: &ContainerHeader,
    ds64: &Ds64Chunk,
    scanned_chunks: &[ScannedChunkHeader],
    audio_format: Option<&AudioFormatSpec>,
    config: &Rf64ValidationConfig,
) -> Result<Rf64ValidationReport, Rf64SpecError> {
    validate_config(config)?;
    if header.wave_id.0 != WAVE_ID {
        return Err(Rf64SpecError::InvalidWaveFormId {
            found: header.wave_id.display_ascii(),
        });
    }
    let expected_body = expected_ds64_body_len(ds64.table_length)?;
    if u64::from(ds64.declared_ck_size_u32) != expected_body {
        return Err(Rf64SpecError::Ds64DeclaredSizeMismatch {
            declared: ds64.declared_ck_size_u32,
            expected: expected_body,
        });
    }
    if ds64.table.len() as u64 != u64::from(ds64.table_length) {
        return Err(Rf64SpecError::Ds64DeclaredSizeMismatch {
            declared: ds64.table_length,
            expected: ds64.table.len() as u64,
        });
    }
    let table_map = validate_ds64_table(ds64, config)?;

    if ds64.riff_size > config.max_riff_size_bytes {
        return Err(Rf64SpecError::RiffSizeLimitExceeded {
            riff_size: ds64.riff_size,
            limit: config.max_riff_size_bytes,
        });
    }
    if ds64.data_size > config.max_chunk_size_bytes {
        return Err(Rf64SpecError::ChunkSizeLimitExceeded {
            chunk_id: ChunkId(DATA_ID).display_ascii(),
            chunk_size: ds64.data_size,
            limit: config.max_chunk_size_bytes,
        });
    }
    if config.require_sentinel_for_large_rf64
        && ds64.riff_size > u64::from(SIZE_SENTINEL_U32)
        && header.declared_size_u32 != SIZE_SENTINEL_U32
    {
        return Err(Rf64SpecError::MissingSentinelOnLargeRiff {
            declared_u32: header.declared_size_u32,
            riff_size: ds64.riff_size,
        });
    }

    let ds64_padded = padded_chunk_size_u64(expected_body)?;
    let data_padded = padded_chunk_size_u64(ds64.data_size)?;
    let mut min_riff_bytes = WAVE_FORM_ID_LEN
        .checked_add(CHUNK_HEADER_LEN)
        .and_then(|v| v.checked_add(ds64_padded))
        .and_then(|v| v.checked_add(CHUNK_HEADER_LEN))
        .and_then(|v| v.checked_add(data_padded))
        .ok_or(Rf64SpecError::RiffSizeOverflow)?;

    let mut table_exceeds_u32 = false;
    for (&id_bytes, &entry_size) in &table_map {
        if entry_size > config.max_chunk_size_bytes {
            return Err(Rf64SpecError::ChunkSizeLimitExceeded {
                chunk_id: ChunkId(id_bytes).display_ascii(),
                chunk_size: entry_size,
                limit: config.max_chunk_size_bytes,
            });
        }
        if entry_size > u64::from(SIZE_SENTINEL_U32) {
            table_exceeds_u32 = true;
        }
        let padded = padded_chunk_size_u64(entry_size)?;
        min_riff_bytes = min_riff_bytes
            .checked_add(CHUNK_HEADER_LEN)
            .and_then(|v| v.checked_add(padded))
            .ok_or(Rf64SpecError::RiffSizeOverflow)?;
    }

    if ds64.riff_size < min_riff_bytes {
        return Err(Rf64SpecError::RiffSizeBelowMinimum {
            riff_size: ds64.riff_size,
            minimum: min_riff_bytes,
        });
    }

    let mut duration_millis = None;
    if let Some(fmt_spec) = audio_format {
        validate_audio_format(fmt_spec)?;
        let block_align_u64 = u64::from(fmt_spec.block_align);
        let remainder = ds64.data_size % block_align_u64;
        if remainder != 0 {
            return Err(Rf64SpecError::DataSizeNotFrameAligned {
                data_size: ds64.data_size,
                block_align: fmt_spec.block_align,
                remainder,
            });
        }
        let expected_data_bytes = ds64.sample_count.checked_mul(block_align_u64).ok_or(
            Rf64SpecError::SampleTableOverflow {
                sample_count: ds64.sample_count,
                block_align: fmt_spec.block_align,
            },
        )?;
        if expected_data_bytes != ds64.data_size {
            return Err(Rf64SpecError::SampleCountDataSizeMismatch {
                sample_count: ds64.sample_count,
                block_align: fmt_spec.block_align,
                expected_data_bytes,
                actual_data_bytes: ds64.data_size,
            });
        }
        let scaled = u128::from(ds64.sample_count).checked_mul(1000_u128);
        if let Some(num) = scaled {
            let ms = num / u128::from(fmt_spec.sample_rate);
            duration_millis = u64::try_from(ms).ok();
        }
    }

    let riff_end_offset = 8_u64
        .checked_add(ds64.riff_size)
        .and_then(|v| v.checked_add(config.allow_unlisted_padding_bytes))
        .ok_or(Rf64SpecError::RiffSizeOverflow)?;

    let mut effective_chunk_sizes = BTreeMap::new();
    let mut sentinel_chunks = BTreeSet::new();
    effective_chunk_sizes.insert(DS64_ID, expected_body);
    effective_chunk_sizes.insert(DATA_ID, ds64.data_size);
    for (&id_bytes, &size) in &table_map {
        effective_chunk_sizes.insert(id_bytes, size);
    }

    if config.require_ds64_first
        && header.form == ContainerForm::Rf64Wave
        && let Some(first) = scanned_chunks.first()
        && first.chunk_id.0 != DS64_ID
    {
        return Err(Rf64SpecError::Ds64NotFirstChunk {
            first_chunk_id: first.chunk_id.display_ascii(),
        });
    }

    for sc in scanned_chunks {
        if config.reject_non_ascii_fourcc && !sc.chunk_id.is_valid_fourcc() {
            return Err(Rf64SpecError::InvalidFourCc {
                chunk_id: sc.chunk_id.display_ascii(),
            });
        }
        if sc.header_size_u32 == SIZE_SENTINEL_U32 {
            sentinel_chunks.insert(sc.chunk_id.0);
        }
        let effective = if sc.chunk_id.0 == DATA_ID {
            if ds64.data_size > u64::from(SIZE_SENTINEL_U32)
                && sc.header_size_u32 != SIZE_SENTINEL_U32
            {
                return Err(Rf64SpecError::MissingSentinelOnLargeChunk {
                    chunk_id: sc.chunk_id.display_ascii(),
                    declared_u32: sc.header_size_u32,
                    effective_size: ds64.data_size,
                });
            }
            ds64.data_size
        } else if sc.chunk_id.0 == DS64_ID {
            expected_body
        } else if let Some(&entry_size) = table_map.get(&sc.chunk_id.0) {
            if entry_size > u64::from(SIZE_SENTINEL_U32) && sc.header_size_u32 != SIZE_SENTINEL_U32
            {
                return Err(Rf64SpecError::MissingSentinelOnLargeChunk {
                    chunk_id: sc.chunk_id.display_ascii(),
                    declared_u32: sc.header_size_u32,
                    effective_size: entry_size,
                });
            }
            entry_size
        } else if sc.header_size_u32 == SIZE_SENTINEL_U32 {
            return Err(Rf64SpecError::MissingDs64TableEntry {
                chunk_id: sc.chunk_id.display_ascii(),
            });
        } else {
            u64::from(sc.header_size_u32)
        };

        let padded = padded_chunk_size_u64(effective)?;
        let end_offset = sc
            .offset
            .checked_add(CHUNK_HEADER_LEN)
            .and_then(|v| v.checked_add(padded))
            .ok_or_else(|| Rf64SpecError::ChunkRangeOverflow {
                chunk_id: sc.chunk_id.display_ascii(),
                offset: sc.offset,
                size: effective,
            })?;
        if end_offset > riff_end_offset {
            return Err(Rf64SpecError::ChunkExceedsRiffBounds {
                chunk_id: sc.chunk_id.display_ascii(),
                end_offset,
                riff_end_offset,
            });
        }
        effective_chunk_sizes.insert(sc.chunk_id.0, effective);
    }

    let requires_rf64 = ds64.riff_size > u64::from(SIZE_SENTINEL_U32)
        || ds64.data_size > u64::from(SIZE_SENTINEL_U32)
        || table_exceeds_u32;
    let can_downgrade_to_riff = !requires_rf64;

    let summary_zh = if requires_rf64 {
        format!(
            "RF64 校验通过：需保留 64 位扩展格式（riff_size={}，data_size={}，采样帧数={}，扩展表项数={}）",
            ds64.riff_size,
            ds64.data_size,
            ds64.sample_count,
            ds64.table.len()
        )
    } else {
        format!(
            "RF64 校验通过：未超出 32 位边界，可安全回退为标准 RIFF/WAVE（data_size={}，采样帧数={}，扩展表项数={}）",
            ds64.data_size,
            ds64.sample_count,
            ds64.table.len()
        )
    };

    Ok(Rf64ValidationReport {
        form: header.form,
        requires_rf64,
        can_downgrade_to_riff,
        riff_size: ds64.riff_size,
        data_size: ds64.data_size,
        sample_count: ds64.sample_count,
        ds64_payload_bytes: expected_body,
        minimum_riff_bytes: min_riff_bytes,
        effective_chunk_sizes,
        sentinel_chunks,
        duration_millis,
        table_entry_count: ds64.table.len(),
        summary_zh,
    })
}

pub fn build_junk_placeholder_header() -> ScannedChunkHeader {
    ScannedChunkHeader {
        chunk_id: ChunkId(JUNK_ID),
        header_size_u32: DS64_FIXED_BODY_LEN as u32,
        offset: CONTAINER_HEADER_LEN,
    }
}

pub fn fmt_chunk_id() -> ChunkId {
    ChunkId(FMT_ID)
}

fn validate_ds64_table(
    ds64: &Ds64Chunk,
    config: &Rf64ValidationConfig,
) -> Result<BTreeMap<[u8; 4], u64>, Rf64SpecError> {
    let mut seen = BTreeSet::new();
    let mut map = BTreeMap::new();
    for entry in &ds64.table {
        if config.reject_non_ascii_fourcc && !entry.chunk_id.is_valid_fourcc() {
            return Err(Rf64SpecError::InvalidFourCc {
                chunk_id: entry.chunk_id.display_ascii(),
            });
        }
        if entry.chunk_id.is_reserved_table_id() {
            return Err(Rf64SpecError::ReservedChunkIdInTable {
                chunk_id: entry.chunk_id.display_ascii(),
            });
        }
        if !seen.insert(entry.chunk_id.0) {
            return Err(Rf64SpecError::DuplicateDs64TableEntry {
                chunk_id: entry.chunk_id.display_ascii(),
            });
        }
        if entry.chunk_size > config.max_chunk_size_bytes {
            return Err(Rf64SpecError::ChunkSizeLimitExceeded {
                chunk_id: entry.chunk_id.display_ascii(),
                chunk_size: entry.chunk_size,
                limit: config.max_chunk_size_bytes,
            });
        }
        map.insert(entry.chunk_id.0, entry.chunk_size);
    }
    Ok(map)
}

fn read_u64_le(bytes: &[u8], start: usize) -> Result<u64, Rf64SpecError> {
    let end = start
        .checked_add(8)
        .ok_or(Rf64SpecError::RiffSizeOverflow)?;
    let slice = bytes
        .get(start..end)
        .ok_or(Rf64SpecError::Ds64ChunkTooShort {
            expected: end,
            actual: bytes.len(),
        })?;
    Ok(u64::from_le_bytes([
        slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
    ]))
}

#[cfg(test)]
mod tests;

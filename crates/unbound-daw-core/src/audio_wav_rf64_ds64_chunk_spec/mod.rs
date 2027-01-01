use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

const RIFF_ID: [u8; 4] = *b"RIFF";
const RF64_ID: [u8; 4] = *b"RF64";
const WAVE_ID: [u8; 4] = *b"WAVE";
const DS64_ID: [u8; 4] = *b"ds64";
const JUNK_ID: [u8; 4] = *b"JUNK";
const DATA_ID: [u8; 4] = *b"data";
const FMT_ID: [u8; 4] = *b"fmt ";
const SIZE_SENTINEL_U32: u32 = u32::MAX;
const CONTAINER_HEADER_BYTES: usize = 12;
const CHUNK_HEADER_BYTES: usize = 8;
const DS64_FIXED_PAYLOAD_BYTES: usize = 28;
const DS64_TABLE_ENTRY_BYTES: usize = 12;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x00000100000001b3;

pub fn riff_id() -> [u8; 4] {
    RIFF_ID
}

pub fn rf64_id() -> [u8; 4] {
    RF64_ID
}

pub fn wave_id() -> [u8; 4] {
    WAVE_ID
}

pub fn ds64_id() -> [u8; 4] {
    DS64_ID
}

pub fn junk_id() -> [u8; 4] {
    JUNK_ID
}

pub fn data_id() -> [u8; 4] {
    DATA_ID
}

pub fn fmt_id() -> [u8; 4] {
    FMT_ID
}

pub fn size_sentinel_u32() -> u32 {
    SIZE_SENTINEL_U32
}

pub fn ds64_fixed_payload_bytes() -> usize {
    DS64_FIXED_PAYLOAD_BYTES
}

pub fn ds64_table_entry_bytes() -> usize {
    DS64_TABLE_ENTRY_BYTES
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ContainerFormat {
    Riff,
    Rf64,
}

impl ContainerFormat {
    pub fn fourcc(self) -> [u8; 4] {
        match self {
            Self::Riff => RIFF_ID,
            Self::Rf64 => RF64_ID,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Riff => "标准 RIFF 32 位容器",
            Self::Rf64 => "RF64 64 位扩展容器",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwitchReason {
    WithinRiffLimit,
    RiffSizeOverflow,
    DataSizeOverflow,
    TableChunkOverflow,
    MarginThresholdReached,
    ForcedRf64,
}

impl SwitchReason {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::WithinRiffLimit => "未超过 32 位上限，保持 RIFF",
            Self::RiffSizeOverflow => "容器总长度超过 32 位上限，切换 RF64",
            Self::DataSizeOverflow => "音频数据块超过 32 位上限，切换 RF64",
            Self::TableChunkOverflow => "扩展块超过 32 位上限，切换 RF64",
            Self::MarginThresholdReached => "接近预设安全余量阈值，提前切换 RF64",
            Self::ForcedRf64 => "调用方显式要求使用 RF64",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SwitchDecision {
    pub format: ContainerFormat,
    pub reason: SwitchReason,
    pub header_riff_size_field: u32,
    pub header_data_size_field: u32,
    pub requires_ds64: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SwitchPolicy {
    pub safety_margin_bytes: u64,
    pub force_rf64: bool,
}

impl Default for SwitchPolicy {
    fn default() -> Self {
        Self {
            safety_margin_bytes: 0,
            force_rf64: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChunkSizeEntry {
    pub chunk_id: [u8; 4],
    pub chunk_size: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ds64Payload {
    pub riff_size: u64,
    pub data_size: u64,
    pub sample_count: u64,
    pub table: Vec<ChunkSizeEntry>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContainerHeader {
    pub format: ContainerFormat,
    pub size_field: u32,
    pub form_type: [u8; 4],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChunkAlignment {
    pub payload_size: u64,
    pub padding_bytes: u8,
    pub aligned_payload_size: u64,
    pub total_chunk_bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JunkUpgradeReport {
    pub original_payload_bytes: usize,
    pub target_payload_bytes: usize,
    pub leftover_junk_bytes: usize,
    pub replaced_in_place: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChunkDiagnostic {
    pub offset: u64,
    pub chunk_id: [u8; 4],
    pub severity: DiagnosticSeverity,
    pub message: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Error,
}

impl DiagnosticSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Info => "提示",
            Self::Warning => "警告",
            Self::Error => "错误",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Rf64Error {
    BufferTooShort {
        context: &'static str,
        required: usize,
        actual: usize,
    },
    InvalidContainerTag {
        found: [u8; 4],
    },
    InvalidFormType {
        found: [u8; 4],
    },
    InvalidChunkTag {
        expected: [u8; 4],
        found: [u8; 4],
    },
    UnexpectedSentinelInRiff {
        field: &'static str,
    },
    MissingSentinelInRf64 {
        field: &'static str,
        found: u32,
    },
    InvalidDs64PayloadLength {
        actual: usize,
    },
    Ds64TableLengthMismatch {
        declared_entries: u32,
        actual_payload_bytes: usize,
    },
    DuplicateTableChunkId {
        chunk_id: [u8; 4],
    },
    ReservedTableChunkId {
        chunk_id: [u8; 4],
    },
    TableEntryCountOverflow {
        count: usize,
    },
    ArithmeticOverflow {
        context: &'static str,
    },
    InvalidJunkSize {
        available_bytes: usize,
        required_bytes: usize,
    },
    SampleCountMismatch {
        sample_count: u64,
        block_align: u16,
        data_size: u64,
    },
    InvalidBlockAlign,
    MissingPaddingByte {
        offset: u64,
    },
    NonZeroPaddingByte {
        offset: u64,
        value: u8,
    },
    ChunkSizeExceedsBuffer {
        chunk_id: [u8; 4],
        offset: u64,
        chunk_size: u64,
        remaining: usize,
    },
    InvalidChunkIdByte {
        chunk_id: [u8; 4],
    },
    Ds64NotFirstChunk {
        offset: u64,
    },
    Ds64ForbiddenInRiff {
        offset: u64,
    },
}

impl Rf64Error {
    pub fn message_zh(&self) -> String {
        match self {
            Self::BufferTooShort {
                context,
                required,
                actual,
            } => format!("{context}缓冲区长度不足：至少需要 {required} 字节，实际仅 {actual} 字节"),
            Self::InvalidContainerTag { found } => {
                format!("无法识别的容器标识：{}", format_fourcc(*found))
            }
            Self::InvalidFormType { found } => {
                format!("不支持的容器子类型：{}，仅允许 WAVE", format_fourcc(*found))
            }
            Self::InvalidChunkTag { expected, found } => format!(
                "块标识不匹配：应为 {}，实际为 {}",
                format_fourcc(*expected),
                format_fourcc(*found)
            ),
            Self::UnexpectedSentinelInRiff { field } => {
                format!("标准 RIFF 的 {field} 字段禁止写入 0xFFFFFFFF 哨兵值")
            }
            Self::MissingSentinelInRf64 { field, found } => {
                format!("RF64 的 {field} 字段必须为 0xFFFFFFFF，实际为 0x{found:08X}")
            }
            Self::InvalidDs64PayloadLength { actual } => {
                format!("ds64 块负载长度无效：{actual} 字节，至少需要 28 字节")
            }
            Self::Ds64TableLengthMismatch {
                declared_entries,
                actual_payload_bytes,
            } => format!(
                "ds64 扩展表项数 {declared_entries} 与实际负载长度 {actual_payload_bytes} 字节不一致"
            ),
            Self::DuplicateTableChunkId { chunk_id } => {
                format!("ds64 扩展表存在重复块标识：{}", format_fourcc(*chunk_id))
            }
            Self::ReservedTableChunkId { chunk_id } => {
                format!(
                    "ds64 扩展表不允许包含保留块标识：{}",
                    format_fourcc(*chunk_id)
                )
            }
            Self::TableEntryCountOverflow { count } => {
                format!("ds64 扩展表项数超出 u32 上限：{count}")
            }
            Self::ArithmeticOverflow { context } => {
                format!("{context}发生 64 位整数溢出")
            }
            Self::InvalidJunkSize {
                available_bytes,
                required_bytes,
            } => format!(
                "JUNK 占位块负载长度不足：可用 {available_bytes} 字节，至少需要 {required_bytes} 字节"
            ),
            Self::SampleCountMismatch {
                sample_count,
                block_align,
                data_size,
            } => format!(
                "采样帧数校验失败：{sample_count} × {block_align} 与数据块长度 {data_size} 字节不一致"
            ),
            Self::InvalidBlockAlign => "声道块对齐字节数必须大于 0".to_string(),
            Self::MissingPaddingByte { offset } => {
                format!("偏移 {offset} 处缺少偶数字节对齐填充")
            }
            Self::NonZeroPaddingByte { offset, value } => {
                format!("偏移 {offset} 处对齐填充字节非零：0x{value:02X}")
            }
            Self::ChunkSizeExceedsBuffer {
                chunk_id,
                offset,
                chunk_size,
                remaining,
            } => format!(
                "偏移 {offset} 处块 {} 声明长度 {chunk_size} 字节超出剩余可读空间 {remaining} 字节",
                format_fourcc(*chunk_id)
            ),
            Self::InvalidChunkIdByte { chunk_id } => {
                format!(
                    "块标识包含非法非可打印 ASCII 字节：{}",
                    format_fourcc(*chunk_id)
                )
            }
            Self::Ds64NotFirstChunk { offset } => {
                format!("ds64 块必须紧跟容器头位于首个块位置，实际偏移为 {offset}")
            }
            Self::Ds64ForbiddenInRiff { offset } => {
                format!("标准 RIFF 容器在偏移 {offset} 处不应出现 ds64 扩展块")
            }
        }
    }
}

impl fmt::Display for Rf64Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for Rf64Error {}

pub fn format_fourcc(id: [u8; 4]) -> String {
    let mut out = String::with_capacity(4);
    for byte in id {
        if byte.is_ascii_graphic() || byte == b' ' {
            out.push(char::from(byte));
        } else {
            out.push('.');
        }
    }
    out
}

pub fn validate_fourcc_printable(id: [u8; 4]) -> Result<(), Rf64Error> {
    if id.iter().all(|b| b.is_ascii_graphic() || *b == b' ') {
        Ok(())
    } else {
        Err(Rf64Error::InvalidChunkIdByte { chunk_id: id })
    }
}

pub fn is_reserved_table_chunk(id: [u8; 4]) -> bool {
    id == RIFF_ID || id == RF64_ID || id == WAVE_ID || id == DS64_ID || id == DATA_ID
}

pub fn compute_chunk_alignment(payload_size: u64) -> Result<ChunkAlignment, Rf64Error> {
    let padding_bytes = u8::from(payload_size % 2 == 1);
    let aligned_payload_size = payload_size.checked_add(u64::from(padding_bytes)).ok_or(
        Rf64Error::ArithmeticOverflow {
            context: "偶数字节对齐负载长度计算",
        },
    )?;
    let total_chunk_bytes = aligned_payload_size
        .checked_add(CHUNK_HEADER_BYTES as u64)
        .ok_or(Rf64Error::ArithmeticOverflow {
            context: "块总字节长度计算",
        })?;
    Ok(ChunkAlignment {
        payload_size,
        padding_bytes,
        aligned_payload_size,
        total_chunk_bytes,
    })
}

pub fn validate_padding_byte(
    payload_size: u64,
    padding: Option<u8>,
    offset: u64,
) -> Result<(), Rf64Error> {
    if payload_size % 2 == 0 {
        return Ok(());
    }
    match padding {
        None => Err(Rf64Error::MissingPaddingByte { offset }),
        Some(0) => Ok(()),
        Some(value) => Err(Rf64Error::NonZeroPaddingByte { offset, value }),
    }
}

pub fn decide_container_format(
    riff_size: u64,
    data_size: u64,
    extra_chunk_sizes: &[u64],
    policy: SwitchPolicy,
) -> SwitchDecision {
    let limit = u64::from(SIZE_SENTINEL_U32);
    let threshold = limit.saturating_sub(policy.safety_margin_bytes);
    let table_overflow = extra_chunk_sizes.iter().any(|size| *size > limit);
    let table_margin = extra_chunk_sizes.iter().any(|size| *size >= threshold);

    let reason = if policy.force_rf64 {
        SwitchReason::ForcedRf64
    } else if riff_size > limit {
        SwitchReason::RiffSizeOverflow
    } else if data_size > limit {
        SwitchReason::DataSizeOverflow
    } else if table_overflow {
        SwitchReason::TableChunkOverflow
    } else if policy.safety_margin_bytes > 0
        && (riff_size >= threshold || data_size >= threshold || table_margin)
    {
        SwitchReason::MarginThresholdReached
    } else {
        SwitchReason::WithinRiffLimit
    };

    if reason == SwitchReason::WithinRiffLimit {
        SwitchDecision {
            format: ContainerFormat::Riff,
            reason,
            header_riff_size_field: riff_size as u32,
            header_data_size_field: data_size as u32,
            requires_ds64: false,
        }
    } else {
        SwitchDecision {
            format: ContainerFormat::Rf64,
            reason,
            header_riff_size_field: SIZE_SENTINEL_U32,
            header_data_size_field: SIZE_SENTINEL_U32,
            requires_ds64: true,
        }
    }
}

pub fn can_downgrade_to_riff(payload: &Ds64Payload) -> bool {
    let limit = u64::from(SIZE_SENTINEL_U32);
    payload.riff_size < limit
        && payload.data_size < limit
        && payload.table.iter().all(|entry| entry.chunk_size < limit)
}

pub fn encode_container_header(header: ContainerHeader) -> Result<[u8; 12], Rf64Error> {
    if header.form_type != WAVE_ID {
        return Err(Rf64Error::InvalidFormType {
            found: header.form_type,
        });
    }
    match header.format {
        ContainerFormat::Riff => {
            if header.size_field == SIZE_SENTINEL_U32 {
                return Err(Rf64Error::UnexpectedSentinelInRiff {
                    field: "容器长度"
                });
            }
        }
        ContainerFormat::Rf64 => {
            if header.size_field != SIZE_SENTINEL_U32 {
                return Err(Rf64Error::MissingSentinelInRf64 {
                    field: "容器长度",
                    found: header.size_field,
                });
            }
        }
    }
    let mut bytes = [0u8; CONTAINER_HEADER_BYTES];
    bytes[0..4].copy_from_slice(&header.format.fourcc());
    bytes[4..8].copy_from_slice(&header.size_field.to_le_bytes());
    bytes[8..12].copy_from_slice(&header.form_type);
    Ok(bytes)
}

pub fn decode_container_header(input: &[u8]) -> Result<ContainerHeader, Rf64Error> {
    if input.len() < CONTAINER_HEADER_BYTES {
        return Err(Rf64Error::BufferTooShort {
            context: "容器头",
            required: CONTAINER_HEADER_BYTES,
            actual: input.len(),
        });
    }
    let tag: [u8; 4] = [input[0], input[1], input[2], input[3]];
    let size_field = u32::from_le_bytes([input[4], input[5], input[6], input[7]]);
    let form_type: [u8; 4] = [input[8], input[9], input[10], input[11]];

    let format = if tag == RIFF_ID {
        ContainerFormat::Riff
    } else if tag == RF64_ID {
        ContainerFormat::Rf64
    } else {
        return Err(Rf64Error::InvalidContainerTag { found: tag });
    };

    if form_type != WAVE_ID {
        return Err(Rf64Error::InvalidFormType { found: form_type });
    }

    match format {
        ContainerFormat::Riff => {
            if size_field == SIZE_SENTINEL_U32 {
                return Err(Rf64Error::UnexpectedSentinelInRiff {
                    field: "容器长度"
                });
            }
        }
        ContainerFormat::Rf64 => {
            if size_field != SIZE_SENTINEL_U32 {
                return Err(Rf64Error::MissingSentinelInRf64 {
                    field: "容器长度",
                    found: size_field,
                });
            }
        }
    }

    Ok(ContainerHeader {
        format,
        size_field,
        form_type,
    })
}

pub fn validate_ds64_payload(payload: &Ds64Payload) -> Result<(), Rf64Error> {
    if payload.table.len() > u32::MAX as usize {
        return Err(Rf64Error::TableEntryCountOverflow {
            count: payload.table.len(),
        });
    }
    let mut seen = BTreeMap::new();
    for entry in &payload.table {
        validate_fourcc_printable(entry.chunk_id)?;
        if is_reserved_table_chunk(entry.chunk_id) {
            return Err(Rf64Error::ReservedTableChunkId {
                chunk_id: entry.chunk_id,
            });
        }
        if seen.insert(entry.chunk_id, entry.chunk_size).is_some() {
            return Err(Rf64Error::DuplicateTableChunkId {
                chunk_id: entry.chunk_id,
            });
        }
    }
    Ok(())
}

pub fn validate_sample_count(
    sample_count: u64,
    block_align: u16,
    data_size: u64,
) -> Result<(), Rf64Error> {
    if block_align == 0 {
        return Err(Rf64Error::InvalidBlockAlign);
    }
    let expected =
        sample_count
            .checked_mul(u64::from(block_align))
            .ok_or(Rf64Error::ArithmeticOverflow {
                context: "采样帧数与块对齐乘积计算",
            })?;
    if expected != data_size {
        return Err(Rf64Error::SampleCountMismatch {
            sample_count,
            block_align,
            data_size,
        });
    }
    Ok(())
}

pub fn canonicalize_table(entries: &[ChunkSizeEntry]) -> Result<Vec<ChunkSizeEntry>, Rf64Error> {
    let mut sorted = BTreeMap::new();
    for entry in entries {
        validate_fourcc_printable(entry.chunk_id)?;
        if is_reserved_table_chunk(entry.chunk_id) {
            return Err(Rf64Error::ReservedTableChunkId {
                chunk_id: entry.chunk_id,
            });
        }
        if sorted.insert(entry.chunk_id, entry.chunk_size).is_some() {
            return Err(Rf64Error::DuplicateTableChunkId {
                chunk_id: entry.chunk_id,
            });
        }
    }
    Ok(sorted
        .into_iter()
        .map(|(chunk_id, chunk_size)| ChunkSizeEntry {
            chunk_id,
            chunk_size,
        })
        .collect())
}

pub fn encode_ds64_payload(payload: &Ds64Payload) -> Result<Vec<u8>, Rf64Error> {
    validate_ds64_payload(payload)?;
    let table_len =
        u32::try_from(payload.table.len()).map_err(|_| Rf64Error::TableEntryCountOverflow {
            count: payload.table.len(),
        })?;
    let total_len = DS64_FIXED_PAYLOAD_BYTES
        .checked_add(
            payload
                .table
                .len()
                .checked_mul(DS64_TABLE_ENTRY_BYTES)
                .ok_or(Rf64Error::ArithmeticOverflow {
                    context: "ds64 扩展表字节长度计算",
                })?,
        )
        .ok_or(Rf64Error::ArithmeticOverflow {
            context: "ds64 块负载总长度计算",
        })?;
    let mut buf = Vec::with_capacity(total_len);
    buf.extend_from_slice(&payload.riff_size.to_le_bytes());
    buf.extend_from_slice(&payload.data_size.to_le_bytes());
    buf.extend_from_slice(&payload.sample_count.to_le_bytes());
    buf.extend_from_slice(&table_len.to_le_bytes());
    for entry in &payload.table {
        buf.extend_from_slice(&entry.chunk_id);
        buf.extend_from_slice(&entry.chunk_size.to_le_bytes());
    }
    Ok(buf)
}

pub fn decode_ds64_payload(input: &[u8]) -> Result<Ds64Payload, Rf64Error> {
    if input.len() < DS64_FIXED_PAYLOAD_BYTES {
        return Err(Rf64Error::InvalidDs64PayloadLength {
            actual: input.len(),
        });
    }
    let riff_size = read_u64_le(input, 0)?;
    let data_size = read_u64_le(input, 8)?;
    let sample_count = read_u64_le(input, 16)?;
    let declared_entries = read_u32_le(input, 24)?;
    let entries_usize =
        usize::try_from(declared_entries).map_err(|_| Rf64Error::TableEntryCountOverflow {
            count: declared_entries as usize,
        })?;
    let expected_len = DS64_FIXED_PAYLOAD_BYTES
        .checked_add(entries_usize.checked_mul(DS64_TABLE_ENTRY_BYTES).ok_or(
            Rf64Error::ArithmeticOverflow {
                context: "ds64 扩展表字节长度计算",
            },
        )?)
        .ok_or(Rf64Error::ArithmeticOverflow {
            context: "ds64 块负载总长度计算",
        })?;
    if input.len() != expected_len {
        return Err(Rf64Error::Ds64TableLengthMismatch {
            declared_entries,
            actual_payload_bytes: input.len(),
        });
    }
    let mut table = Vec::with_capacity(entries_usize);
    let mut cursor = DS64_FIXED_PAYLOAD_BYTES;
    for _ in 0..entries_usize {
        let chunk_id = [
            input[cursor],
            input[cursor + 1],
            input[cursor + 2],
            input[cursor + 3],
        ];
        let chunk_size = read_u64_le(input, cursor + 4)?;
        table.push(ChunkSizeEntry {
            chunk_id,
            chunk_size,
        });
        cursor += DS64_TABLE_ENTRY_BYTES;
    }
    let payload = Ds64Payload {
        riff_size,
        data_size,
        sample_count,
        table,
    };
    validate_ds64_payload(&payload)?;
    Ok(payload)
}

pub fn encode_ds64_chunk(payload: &Ds64Payload) -> Result<Vec<u8>, Rf64Error> {
    let body = encode_ds64_payload(payload)?;
    let body_len = u32::try_from(body.len()).map_err(|_| Rf64Error::ArithmeticOverflow {
        context: "ds64 块头长度字段转换",
    })?;
    let mut out = Vec::with_capacity(CHUNK_HEADER_BYTES + body.len());
    out.extend_from_slice(&DS64_ID);
    out.extend_from_slice(&body_len.to_le_bytes());
    out.extend_from_slice(&body);
    Ok(out)
}

pub fn decode_ds64_chunk(input: &[u8]) -> Result<Ds64Payload, Rf64Error> {
    if input.len() < CHUNK_HEADER_BYTES {
        return Err(Rf64Error::BufferTooShort {
            context: "ds64 块头",
            required: CHUNK_HEADER_BYTES,
            actual: input.len(),
        });
    }
    let tag = [input[0], input[1], input[2], input[3]];
    if tag != DS64_ID {
        return Err(Rf64Error::InvalidChunkTag {
            expected: DS64_ID,
            found: tag,
        });
    }
    let declared_len = read_u32_le(input, 4)? as usize;
    let total_needed =
        CHUNK_HEADER_BYTES
            .checked_add(declared_len)
            .ok_or(Rf64Error::ArithmeticOverflow {
                context: "ds64 块总长度计算",
            })?;
    if input.len() < total_needed {
        return Err(Rf64Error::BufferTooShort {
            context: "ds64 块内容",
            required: total_needed,
            actual: input.len(),
        });
    }
    decode_ds64_payload(&input[CHUNK_HEADER_BYTES..total_needed])
}

pub fn encode_junk_placeholder_chunk(payload_bytes: usize) -> Result<Vec<u8>, Rf64Error> {
    if payload_bytes < DS64_FIXED_PAYLOAD_BYTES {
        return Err(Rf64Error::InvalidJunkSize {
            available_bytes: payload_bytes,
            required_bytes: DS64_FIXED_PAYLOAD_BYTES,
        });
    }
    let align = compute_chunk_alignment(payload_bytes as u64)?;
    let declared = u32::try_from(payload_bytes).map_err(|_| Rf64Error::ArithmeticOverflow {
        context: "JUNK 占位块长度字段转换",
    })?;
    let total =
        usize::try_from(align.total_chunk_bytes).map_err(|_| Rf64Error::ArithmeticOverflow {
            context: "JUNK 占位块总长度转换",
        })?;
    let mut out = vec![0u8; total];
    out[0..4].copy_from_slice(&JUNK_ID);
    out[4..8].copy_from_slice(&declared.to_le_bytes());
    Ok(out)
}

pub fn upgrade_junk_chunk_to_ds64(
    chunk_bytes: &mut [u8],
    payload: &Ds64Payload,
) -> Result<JunkUpgradeReport, Rf64Error> {
    if chunk_bytes.len() < CHUNK_HEADER_BYTES {
        return Err(Rf64Error::BufferTooShort {
            context: "JUNK 占位块头",
            required: CHUNK_HEADER_BYTES,
            actual: chunk_bytes.len(),
        });
    }
    let tag = [
        chunk_bytes[0],
        chunk_bytes[1],
        chunk_bytes[2],
        chunk_bytes[3],
    ];
    if tag != JUNK_ID {
        return Err(Rf64Error::InvalidChunkTag {
            expected: JUNK_ID,
            found: tag,
        });
    }
    let original_payload_bytes = read_u32_le(chunk_bytes, 4)? as usize;
    let body = encode_ds64_payload(payload)?;
    let target_payload_bytes = body.len();
    if original_payload_bytes < target_payload_bytes {
        return Err(Rf64Error::InvalidJunkSize {
            available_bytes: original_payload_bytes,
            required_bytes: target_payload_bytes,
        });
    }
    let required_buf = CHUNK_HEADER_BYTES
        .checked_add(original_payload_bytes)
        .ok_or(Rf64Error::ArithmeticOverflow {
            context: "JUNK 块升级缓冲区长度计算",
        })?;
    if chunk_bytes.len() < required_buf {
        return Err(Rf64Error::BufferTooShort {
            context: "JUNK 占位块升级",
            required: required_buf,
            actual: chunk_bytes.len(),
        });
    }
    let ds64_len =
        u32::try_from(target_payload_bytes).map_err(|_| Rf64Error::ArithmeticOverflow {
            context: "ds64 块长度字段转换",
        })?;
    chunk_bytes[0..4].copy_from_slice(&DS64_ID);
    chunk_bytes[4..8].copy_from_slice(&ds64_len.to_le_bytes());
    chunk_bytes[CHUNK_HEADER_BYTES..CHUNK_HEADER_BYTES + target_payload_bytes]
        .copy_from_slice(&body);
    let leftover_junk_bytes = original_payload_bytes - target_payload_bytes;
    if leftover_junk_bytes >= CHUNK_HEADER_BYTES {
        let rest_start = CHUNK_HEADER_BYTES + target_payload_bytes;
        let junk_payload = leftover_junk_bytes - CHUNK_HEADER_BYTES;
        let junk_len = u32::try_from(junk_payload).map_err(|_| Rf64Error::ArithmeticOverflow {
            context: "剩余 JUNK 块长度转换",
        })?;
        chunk_bytes[rest_start..rest_start + 4].copy_from_slice(&JUNK_ID);
        chunk_bytes[rest_start + 4..rest_start + 8].copy_from_slice(&junk_len.to_le_bytes());
        chunk_bytes[rest_start + CHUNK_HEADER_BYTES..required_buf].fill(0);
    } else if leftover_junk_bytes > 0 {
        let rest_start = CHUNK_HEADER_BYTES + target_payload_bytes;
        chunk_bytes[rest_start..required_buf].fill(0);
    }
    Ok(JunkUpgradeReport {
        original_payload_bytes,
        target_payload_bytes,
        leftover_junk_bytes,
        replaced_in_place: true,
    })
}

pub fn diagnose_container_chunks(bytes: &[u8]) -> Result<Vec<ChunkDiagnostic>, Rf64Error> {
    let header = decode_container_header(bytes)?;
    let mut diagnostics = Vec::new();
    let mut offset = CONTAINER_HEADER_BYTES;
    let mut chunk_index: usize = 0;

    let ds64_data_size = if header.format == ContainerFormat::Rf64 {
        if bytes.len() >= CONTAINER_HEADER_BYTES + CHUNK_HEADER_BYTES {
            let first_tag = [
                bytes[offset],
                bytes[offset + 1],
                bytes[offset + 2],
                bytes[offset + 3],
            ];
            if first_tag != DS64_ID {
                diagnostics.push(ChunkDiagnostic {
                    offset: offset as u64,
                    chunk_id: first_tag,
                    severity: DiagnosticSeverity::Error,
                    message: "RF64 容器首个子块必须是 ds64".to_string(),
                });
                None
            } else {
                match decode_ds64_chunk(&bytes[offset..]) {
                    Ok(ds64) => Some(ds64),
                    Err(err) => {
                        diagnostics.push(ChunkDiagnostic {
                            offset: offset as u64,
                            chunk_id: DS64_ID,
                            severity: DiagnosticSeverity::Error,
                            message: err.message_zh(),
                        });
                        None
                    }
                }
            }
        } else {
            diagnostics.push(ChunkDiagnostic {
                offset: offset as u64,
                chunk_id: DS64_ID,
                severity: DiagnosticSeverity::Error,
                message: "RF64 容器头后缺少 ds64 子块".to_string(),
            });
            None
        }
    } else {
        None
    };

    while offset < bytes.len() {
        let remaining = bytes.len() - offset;
        if remaining < CHUNK_HEADER_BYTES {
            diagnostics.push(ChunkDiagnostic {
                offset: offset as u64,
                chunk_id: *b"????",
                severity: DiagnosticSeverity::Error,
                message: format!("末尾存在截断块头：仅剩 {remaining} 字节"),
            });
            break;
        }
        let chunk_id = [
            bytes[offset],
            bytes[offset + 1],
            bytes[offset + 2],
            bytes[offset + 3],
        ];
        let raw_size = read_u32_le(bytes, offset + 4)?;
        if let Err(err) = validate_fourcc_printable(chunk_id) {
            diagnostics.push(ChunkDiagnostic {
                offset: offset as u64,
                chunk_id,
                severity: DiagnosticSeverity::Warning,
                message: err.message_zh(),
            });
        }
        if chunk_id == DS64_ID {
            if header.format == ContainerFormat::Riff {
                diagnostics.push(ChunkDiagnostic {
                    offset: offset as u64,
                    chunk_id,
                    severity: DiagnosticSeverity::Error,
                    message: Rf64Error::Ds64ForbiddenInRiff {
                        offset: offset as u64,
                    }
                    .message_zh(),
                });
            } else if chunk_index > 0 {
                diagnostics.push(ChunkDiagnostic {
                    offset: offset as u64,
                    chunk_id,
                    severity: DiagnosticSeverity::Error,
                    message: Rf64Error::Ds64NotFirstChunk {
                        offset: offset as u64,
                    }
                    .message_zh(),
                });
            }
        }
        let effective_size = if header.format == ContainerFormat::Rf64
            && chunk_id == DATA_ID
            && raw_size == SIZE_SENTINEL_U32
        {
            match &ds64_data_size {
                Some(ds64) => ds64.data_size,
                None => {
                    diagnostics.push(ChunkDiagnostic {
                        offset: offset as u64,
                        chunk_id,
                        severity: DiagnosticSeverity::Error,
                        message: "data 块使用哨兵值但无法获取有效的 ds64 dataSize".to_string(),
                    });
                    break;
                }
            }
        } else {
            u64::from(raw_size)
        };
        let payload_start = offset + CHUNK_HEADER_BYTES;
        let remaining_payload = bytes.len() - payload_start;
        if effective_size > remaining_payload as u64 {
            diagnostics.push(ChunkDiagnostic {
                offset: offset as u64,
                chunk_id,
                severity: DiagnosticSeverity::Error,
                message: Rf64Error::ChunkSizeExceedsBuffer {
                    chunk_id,
                    offset: offset as u64,
                    chunk_size: effective_size,
                    remaining: remaining_payload,
                }
                .message_zh(),
            });
            break;
        }
        let payload_end = payload_start + effective_size as usize;
        if effective_size % 2 == 1 {
            let pad = bytes.get(payload_end).copied();
            if let Err(err) = validate_padding_byte(effective_size, pad, payload_end as u64) {
                diagnostics.push(ChunkDiagnostic {
                    offset: payload_end as u64,
                    chunk_id,
                    severity: DiagnosticSeverity::Warning,
                    message: err.message_zh(),
                });
            }
            offset = payload_end.saturating_add(usize::from(pad.is_some()));
        } else {
            offset = payload_end;
        }
        chunk_index += 1;
    }

    Ok(diagnostics)
}

pub fn ds64_fingerprint_fnv1a64(payload: &Ds64Payload) -> Result<u64, Rf64Error> {
    let encoded = encode_ds64_payload(payload)?;
    let mut hash = FNV1A_OFFSET_BASIS;
    for byte in encoded {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    Ok(hash)
}

fn read_u32_le(input: &[u8], offset: usize) -> Result<u32, Rf64Error> {
    let end = offset.checked_add(4).ok_or(Rf64Error::ArithmeticOverflow {
        context: "读取 32 位字段偏移计算",
    })?;
    if input.len() < end {
        return Err(Rf64Error::BufferTooShort {
            context: "读取 32 位整数字段",
            required: end,
            actual: input.len(),
        });
    }
    Ok(u32::from_le_bytes([
        input[offset],
        input[offset + 1],
        input[offset + 2],
        input[offset + 3],
    ]))
}

fn read_u64_le(input: &[u8], offset: usize) -> Result<u64, Rf64Error> {
    let end = offset.checked_add(8).ok_or(Rf64Error::ArithmeticOverflow {
        context: "读取 64 位字段偏移计算",
    })?;
    if input.len() < end {
        return Err(Rf64Error::BufferTooShort {
            context: "读取 64 位整数字段",
            required: end,
            actual: input.len(),
        });
    }
    Ok(u64::from_le_bytes([
        input[offset],
        input[offset + 1],
        input[offset + 2],
        input[offset + 3],
        input[offset + 4],
        input[offset + 5],
        input[offset + 6],
        input[offset + 7],
    ]))
}

#[cfg(test)]
mod tests;

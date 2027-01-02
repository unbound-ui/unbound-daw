use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const PLACEHOLDER_U32: u32 = u32::MAX;
const RIFF_ID: [u8; 4] = *b"RIFF";
const RF64_ID: [u8; 4] = *b"RF64";
const BW64_ID: [u8; 4] = *b"BW64";
const WAVE_FORM: [u8; 4] = *b"WAVE";
const DS64_ID: [u8; 4] = *b"ds64";
const DATA_ID: [u8; 4] = *b"data";
const JUNK_ID: [u8; 4] = *b"JUNK";
const CHUNK_HEADER_BYTES: u64 = 8;
const RIFF_FORM_TYPE_BYTES: u64 = 4;
const CONTAINER_HEADER_BYTES: u64 = 12;
const DS64_MIN_PAYLOAD_BYTES: u64 = 28;
const DS64_ENTRY_BYTES: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FourCc(pub [u8; 4]);

impl FourCc {
    pub fn new(bytes: [u8; 4]) -> Self {
        Self(bytes)
    }

    pub fn bytes(self) -> [u8; 4] {
        self.0
    }

    pub fn is_valid_ascii(self) -> bool {
        self.0.iter().all(|b| (0x20..=0x7E).contains(b))
    }

    pub fn as_ascii_label(self) -> String {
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
        matches!(
            self.0,
            RIFF_ID | RF64_ID | BW64_ID | DS64_ID | DATA_ID | JUNK_ID
        )
    }
}

impl fmt::Display for FourCc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.as_ascii_label())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ContainerKind {
    Riff,
    Rf64,
    Bw64,
}

impl ContainerKind {
    pub fn fourcc(self) -> FourCc {
        match self {
            Self::Riff => FourCc(RIFF_ID),
            Self::Rf64 => FourCc(RF64_ID),
            Self::Bw64 => FourCc(BW64_ID),
        }
    }

    pub fn requires_ds64(self) -> bool {
        matches!(self, Self::Rf64 | Self::Bw64)
    }

    pub fn from_fourcc(id: FourCc) -> Result<Self, Rf64SpecError> {
        match id.0 {
            RIFF_ID => Ok(Self::Riff),
            RF64_ID => Ok(Self::Rf64),
            BW64_ID => Ok(Self::Bw64),
            _ => Err(Rf64SpecError::InvalidContainerId { found: id }),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChunkSizeEntry {
    pub chunk_id: FourCc,
    pub chunk_size: u64,
}

impl ChunkSizeEntry {
    pub fn new(chunk_id: FourCc, chunk_size: u64) -> Self {
        Self {
            chunk_id,
            chunk_size,
        }
    }

    pub fn encode_le(&self) -> [u8; 12] {
        let mut out = [0u8; DS64_ENTRY_BYTES];
        out[0..4].copy_from_slice(&self.chunk_id.0);
        out[4..12].copy_from_slice(&self.chunk_size.to_le_bytes());
        out
    }

    pub fn decode_le(bytes: &[u8]) -> Result<Self, Rf64SpecError> {
        if bytes.len() < DS64_ENTRY_BYTES {
            return Err(Rf64SpecError::Ds64ChunkTruncated {
                expected: DS64_ENTRY_BYTES as u64,
                actual: bytes.len() as u64,
            });
        }
        let id = FourCc([bytes[0], bytes[1], bytes[2], bytes[3]]);
        if !id.is_valid_ascii() {
            return Err(Rf64SpecError::Ds64InvalidChunkId { found: id });
        }
        let size = u64::from_le_bytes([
            bytes[4], bytes[5], bytes[6], bytes[7], bytes[8], bytes[9], bytes[10], bytes[11],
        ]);
        Ok(Self {
            chunk_id: id,
            chunk_size: size,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ds64Chunk {
    pub riff_size: u64,
    pub data_size: u64,
    pub sample_count: u64,
    pub table: Vec<ChunkSizeEntry>,
}

impl Ds64Chunk {
    pub fn payload_len(&self) -> Result<u64, Rf64SpecError> {
        let entry_bytes = (self.table.len() as u64)
            .checked_mul(DS64_ENTRY_BYTES as u64)
            .ok_or(Rf64SpecError::SizeArithmeticOverflow {
                context: "ds64 块长度表字节数溢出",
            })?;
        DS64_MIN_PAYLOAD_BYTES.checked_add(entry_bytes).ok_or(
            Rf64SpecError::SizeArithmeticOverflow {
                context: "ds64 载荷总长度溢出",
            },
        )
    }

    pub fn total_chunk_bytes(&self) -> Result<u64, Rf64SpecError> {
        let payload = self.payload_len()?;
        CHUNK_HEADER_BYTES
            .checked_add(payload)
            .ok_or(Rf64SpecError::SizeArithmeticOverflow {
                context: "ds64 块总字节数溢出",
            })
    }

    pub fn lookup_table_map(&self) -> Result<BTreeMap<FourCc, u64>, Rf64SpecError> {
        let mut map = BTreeMap::new();
        for entry in &self.table {
            if !entry.chunk_id.is_valid_ascii() {
                return Err(Rf64SpecError::Ds64InvalidChunkId {
                    found: entry.chunk_id,
                });
            }
            if entry.chunk_id.is_reserved_table_id() {
                return Err(Rf64SpecError::Ds64ReservedTableEntry {
                    chunk_id: entry.chunk_id,
                });
            }
            if map.insert(entry.chunk_id, entry.chunk_size).is_some() {
                return Err(Rf64SpecError::Ds64DuplicateTableEntry {
                    chunk_id: entry.chunk_id,
                });
            }
        }
        Ok(map)
    }

    pub fn encode_payload_le(&self) -> Result<Vec<u8>, Rf64SpecError> {
        let _ = self.lookup_table_map()?;
        let table_len =
            u32::try_from(self.table.len()).map_err(|_| Rf64SpecError::SizeArithmeticOverflow {
                context: "ds64 块长度表条目数超过 u32 上限",
            })?;
        let payload_len = usize::try_from(self.payload_len()?).map_err(|_| {
            Rf64SpecError::SizeArithmeticOverflow {
                context: "ds64 载荷长度超出内存地址空间",
            }
        })?;
        let mut buf = Vec::with_capacity(payload_len);
        buf.extend_from_slice(&self.riff_size.to_le_bytes());
        buf.extend_from_slice(&self.data_size.to_le_bytes());
        buf.extend_from_slice(&self.sample_count.to_le_bytes());
        buf.extend_from_slice(&table_len.to_le_bytes());
        for entry in &self.table {
            buf.extend_from_slice(&entry.encode_le());
        }
        Ok(buf)
    }

    pub fn encode_chunk_le(&self) -> Result<Vec<u8>, Rf64SpecError> {
        let payload = self.encode_payload_le()?;
        let size_u32 =
            u32::try_from(payload.len()).map_err(|_| Rf64SpecError::SizeArithmeticOverflow {
                context: "ds64 块头部长度字段超过 u32 上限",
            })?;
        let mut buf = Vec::with_capacity(8 + payload.len());
        buf.extend_from_slice(&DS64_ID);
        buf.extend_from_slice(&size_u32.to_le_bytes());
        buf.extend_from_slice(&payload);
        Ok(buf)
    }

    pub fn decode_payload_le(payload: &[u8]) -> Result<Self, Rf64SpecError> {
        let actual = payload.len() as u64;
        if actual < DS64_MIN_PAYLOAD_BYTES {
            return Err(Rf64SpecError::Ds64ChunkTruncated {
                expected: DS64_MIN_PAYLOAD_BYTES,
                actual,
            });
        }
        let riff_size = u64::from_le_bytes([
            payload[0], payload[1], payload[2], payload[3], payload[4], payload[5], payload[6],
            payload[7],
        ]);
        let data_size = u64::from_le_bytes([
            payload[8],
            payload[9],
            payload[10],
            payload[11],
            payload[12],
            payload[13],
            payload[14],
            payload[15],
        ]);
        let sample_count = u64::from_le_bytes([
            payload[16],
            payload[17],
            payload[18],
            payload[19],
            payload[20],
            payload[21],
            payload[22],
            payload[23],
        ]);
        let table_len = u32::from_le_bytes([payload[24], payload[25], payload[26], payload[27]]);
        let available = actual - DS64_MIN_PAYLOAD_BYTES;
        let expected_table_bytes = u64::from(table_len)
            .checked_mul(DS64_ENTRY_BYTES as u64)
            .ok_or(Rf64SpecError::SizeArithmeticOverflow {
                context: "ds64 声明的长度表字节数溢出",
            })?;
        if available != expected_table_bytes {
            return Err(Rf64SpecError::Ds64TableLengthMismatch {
                declared: table_len,
                available,
            });
        }
        let mut table = Vec::with_capacity(table_len as usize);
        let mut cursor = DS64_MIN_PAYLOAD_BYTES as usize;
        for _ in 0..table_len {
            let entry = ChunkSizeEntry::decode_le(&payload[cursor..cursor + DS64_ENTRY_BYTES])?;
            table.push(entry);
            cursor += DS64_ENTRY_BYTES;
        }
        let chunk = Self {
            riff_size,
            data_size,
            sample_count,
            table,
        };
        let _ = chunk.lookup_table_map()?;
        Ok(chunk)
    }

    pub fn decode_chunk_le(bytes: &[u8]) -> Result<Self, Rf64SpecError> {
        if bytes.len() < CHUNK_HEADER_BYTES as usize {
            return Err(Rf64SpecError::Ds64ChunkTruncated {
                expected: CHUNK_HEADER_BYTES,
                actual: bytes.len() as u64,
            });
        }
        let id = FourCc([bytes[0], bytes[1], bytes[2], bytes[3]]);
        if id.0 != DS64_ID {
            return Err(Rf64SpecError::Ds64InvalidChunkId { found: id });
        }
        let declared_size = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
        if declared_size == PLACEHOLDER_U32 {
            return Err(Rf64SpecError::UnexpectedDataPlaceholder {
                kind: ContainerKind::Rf64,
            });
        }
        let end = (CHUNK_HEADER_BYTES as usize)
            .checked_add(declared_size as usize)
            .ok_or(Rf64SpecError::SizeArithmeticOverflow {
                context: "ds64 块结束偏移量溢出",
            })?;
        if bytes.len() < end {
            return Err(Rf64SpecError::Ds64ChunkTruncated {
                expected: end as u64,
                actual: bytes.len() as u64,
            });
        }
        Self::decode_payload_le(&bytes[CHUNK_HEADER_BYTES as usize..end])
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RawChunkHeader {
    pub id: FourCc,
    pub declared_size_u32: u32,
    pub offset: u64,
}

impl RawChunkHeader {
    pub fn new(id: FourCc, declared_size_u32: u32, offset: u64) -> Self {
        Self {
            id,
            declared_size_u32,
            offset,
        }
    }

    pub fn is_placeholder(&self) -> bool {
        self.declared_size_u32 == PLACEHOLDER_U32
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedChunk {
    pub id: FourCc,
    pub offset: u64,
    pub effective_size: u64,
    pub used_ds64_override: bool,
    pub padded_total_bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContainerHeaderView {
    pub container_id: FourCc,
    pub declared_container_size_u32: u32,
    pub form_type: FourCc,
    pub ds64: Option<Ds64Chunk>,
    pub chunks: Vec<RawChunkHeader>,
    pub actual_file_bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValidationReport {
    pub container_kind: ContainerKind,
    pub effective_container_size: u64,
    pub effective_data_size: u64,
    pub sample_count: u64,
    pub resolved_chunks: Vec<ResolvedChunk>,
    pub replaced_placeholders: BTreeSet<FourCc>,
    pub requires_64bit_container: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContainerPlan {
    pub target_kind: ContainerKind,
    pub container_size_field: u32,
    pub data_size_field: u32,
    pub emit_ds64: bool,
    pub emit_junk_placeholder: bool,
    pub ds64: Option<Ds64Chunk>,
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Rf64SpecError {
    InvalidContainerId {
        found: FourCc,
    },
    InvalidFormType {
        found: FourCc,
    },
    FileTooSmall {
        minimum: u64,
        actual: u64,
    },
    MissingDs64Chunk {
        kind: ContainerKind,
    },
    Ds64NotFirstChunk {
        found: FourCc,
        offset: u64,
    },
    DuplicateDs64Chunk {
        offset: u64,
    },
    Ds64ChunkTruncated {
        expected: u64,
        actual: u64,
    },
    Ds64InvalidChunkId {
        found: FourCc,
    },
    Ds64TableLengthMismatch {
        declared: u32,
        available: u64,
    },
    Ds64DuplicateTableEntry {
        chunk_id: FourCc,
    },
    Ds64ReservedTableEntry {
        chunk_id: FourCc,
    },
    PlaceholderWithoutDs64 {
        chunk_id: FourCc,
    },
    PlaceholderMissingTableEntry {
        chunk_id: FourCc,
    },
    PlaceholderRequiredForLargeSize {
        chunk_id: FourCc,
        actual_size: u64,
    },
    UnexpectedContainerPlaceholder {
        kind: ContainerKind,
    },
    UnexpectedDataPlaceholder {
        kind: ContainerKind,
    },
    ContainerSizeMismatch {
        declared: u64,
        actual_payload: u64,
    },
    DataSizeMismatch {
        ds64_size: u64,
        header_size: u32,
    },
    TableEntrySizeMismatch {
        chunk_id: FourCc,
        ds64_size: u64,
        header_size: u32,
    },
    ChunkOutOfBounds {
        chunk_id: FourCc,
        end: u64,
        file_bytes: u64,
    },
    InvalidChunkId {
        found: FourCc,
    },
    SizeArithmeticOverflow {
        context: &'static str,
    },
    MissingDataChunk,
    InvalidSampleCount {
        detail: &'static str,
    },
}

impl fmt::Display for Rf64SpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidContainerId { found } => {
                write!(f, "不支持的容器标识：{}，仅允许 RIFF、RF64 或 BW64", found)
            }
            Self::InvalidFormType { found } => {
                write!(f, "不支持的表单类型：{}，仅允许 WAVE", found)
            }
            Self::FileTooSmall { minimum, actual } => {
                write!(
                    f,
                    "文件长度不足：至少需要 {} 字节，实际为 {} 字节",
                    minimum, actual
                )
            }
            Self::MissingDs64Chunk { kind } => {
                write!(f, "{} 容器缺少必需的 ds64 块", kind.fourcc())
            }
            Self::Ds64NotFirstChunk { found, offset } => {
                write!(
                    f,
                    "ds64 必须作为偏移 12 处的首个子块出现，实际在偏移 {} 发现 {}",
                    offset, found
                )
            }
            Self::DuplicateDs64Chunk { offset } => {
                write!(f, "在偏移 {} 发现重复的 ds64 块", offset)
            }
            Self::Ds64ChunkTruncated { expected, actual } => {
                write!(
                    f,
                    "ds64 块数据被截断：至少需要 {} 字节，实际为 {} 字节",
                    expected, actual
                )
            }
            Self::Ds64InvalidChunkId { found } => {
                write!(f, "ds64 中包含非法块标识：{}", found)
            }
            Self::Ds64TableLengthMismatch {
                declared,
                available,
            } => {
                write!(
                    f,
                    "ds64 块长度表声明 {} 项，但剩余载荷字节数为 {} 不匹配",
                    declared, available
                )
            }
            Self::Ds64DuplicateTableEntry { chunk_id } => {
                write!(f, "ds64 块长度表存在重复条目：{}", chunk_id)
            }
            Self::Ds64ReservedTableEntry { chunk_id } => {
                write!(f, "ds64 块长度表禁止包含保留块标识：{}", chunk_id)
            }
            Self::PlaceholderWithoutDs64 { chunk_id } => {
                write!(
                    f,
                    "块 {} 使用了 0xFFFFFFFF 占位符，但当前容器缺少 ds64 替换表",
                    chunk_id
                )
            }
            Self::PlaceholderMissingTableEntry { chunk_id } => {
                write!(
                    f,
                    "块 {} 使用了 0xFFFFFFFF 占位符，但 ds64 长度表中未找到对应条目",
                    chunk_id
                )
            }
            Self::PlaceholderRequiredForLargeSize {
                chunk_id,
                actual_size,
            } => {
                write!(
                    f,
                    "块 {} 实际长度 {} 超过 32 位上限，头部必须写入 0xFFFFFFFF 占位符",
                    chunk_id, actual_size
                )
            }
            Self::UnexpectedContainerPlaceholder { kind } => {
                write!(f, "{} 容器头部不允许使用 0xFFFFFFFF 占位符", kind.fourcc())
            }
            Self::UnexpectedDataPlaceholder { kind } => {
                write!(
                    f,
                    "{} 容器中的子块不允许使用 0xFFFFFFFF 占位符",
                    kind.fourcc()
                )
            }
            Self::ContainerSizeMismatch {
                declared,
                actual_payload,
            } => {
                write!(
                    f,
                    "容器有效载荷长度不一致：声明 {} 字节，实际文件可用载荷 {} 字节",
                    declared, actual_payload
                )
            }
            Self::DataSizeMismatch {
                ds64_size,
                header_size,
            } => {
                write!(
                    f,
                    "data 块长度不一致：ds64 记录 {} 字节，块头记录 {} 字节",
                    ds64_size, header_size
                )
            }
            Self::TableEntrySizeMismatch {
                chunk_id,
                ds64_size,
                header_size,
            } => {
                write!(
                    f,
                    "块 {} 长度不一致：ds64 表记录 {} 字节，块头记录 {} 字节",
                    chunk_id, ds64_size, header_size
                )
            }
            Self::ChunkOutOfBounds {
                chunk_id,
                end,
                file_bytes,
            } => {
                write!(
                    f,
                    "块 {} 越界：结束偏移 {} 超过文件总长度 {}",
                    chunk_id, end, file_bytes
                )
            }
            Self::InvalidChunkId { found } => {
                write!(f, "发现非法子块标识：{}", found)
            }
            Self::SizeArithmeticOverflow { context } => {
                write!(f, "长度计算发生溢出：{}", context)
            }
            Self::MissingDataChunk => write!(f, "音频容器缺少必需的 data 块"),
            Self::InvalidSampleCount { detail } => {
                write!(f, "采样帧计数校验失败：{}", detail)
            }
        }
    }
}

impl Error for Rf64SpecError {}

pub fn placeholder_u32() -> u32 {
    PLACEHOLDER_U32
}

pub fn ds64_min_payload_bytes() -> u64 {
    DS64_MIN_PAYLOAD_BYTES
}

pub fn padded_chunk_total_bytes(payload_size: u64) -> Result<u64, Rf64SpecError> {
    let pad = payload_size & 1;
    let padded_payload =
        payload_size
            .checked_add(pad)
            .ok_or(Rf64SpecError::SizeArithmeticOverflow {
                context: "块偶字节对齐填充溢出",
            })?;
    CHUNK_HEADER_BYTES
        .checked_add(padded_payload)
        .ok_or(Rf64SpecError::SizeArithmeticOverflow {
            context: "块对齐后总字节数溢出",
        })
}

pub fn encode_size_or_placeholder(size: u64) -> u32 {
    if size >= u64::from(PLACEHOLDER_U32) {
        PLACEHOLDER_U32
    } else {
        size as u32
    }
}

pub fn needs_64bit_container(
    container_payload_size: u64,
    data_size: u64,
    extra_chunk_sizes: &BTreeMap<FourCc, u64>,
) -> bool {
    let limit = u64::from(PLACEHOLDER_U32);
    if container_payload_size >= limit || data_size >= limit {
        return true;
    }
    extra_chunk_sizes.values().any(|size| *size >= limit)
}

pub fn build_ds64_for_chunks(
    container_payload_size: u64,
    data_size: u64,
    sample_count: u64,
    extra_chunk_sizes: &BTreeMap<FourCc, u64>,
) -> Result<Ds64Chunk, Rf64SpecError> {
    let limit = u64::from(PLACEHOLDER_U32);
    let mut table = Vec::new();
    for (chunk_id, chunk_size) in extra_chunk_sizes {
        if !chunk_id.is_valid_ascii() {
            return Err(Rf64SpecError::Ds64InvalidChunkId { found: *chunk_id });
        }
        if chunk_id.is_reserved_table_id() {
            return Err(Rf64SpecError::Ds64ReservedTableEntry {
                chunk_id: *chunk_id,
            });
        }
        if *chunk_size >= limit {
            table.push(ChunkSizeEntry::new(*chunk_id, *chunk_size));
        }
    }
    Ok(Ds64Chunk {
        riff_size: container_payload_size,
        data_size,
        sample_count,
        table,
    })
}

pub fn validate_frame_sample_count(
    data_size: u64,
    block_align: u64,
    sample_count: u64,
) -> Result<(), Rf64SpecError> {
    if block_align == 0 {
        return Err(Rf64SpecError::InvalidSampleCount {
            detail: "block_align 不能为零",
        });
    }
    if data_size % block_align != 0 {
        return Err(Rf64SpecError::InvalidSampleCount {
            detail: "data 字节长度不能被 block_align 整除",
        });
    }
    if data_size / block_align != sample_count {
        return Err(Rf64SpecError::InvalidSampleCount {
            detail: "sample_count 与 data_size 除以 block_align 的结果不一致",
        });
    }
    Ok(())
}

pub fn plan_container_header(
    preferred_kind: ContainerKind,
    container_payload_size: u64,
    data_size: u64,
    sample_count: u64,
    extra_chunk_sizes: &BTreeMap<FourCc, u64>,
) -> Result<ContainerPlan, Rf64SpecError> {
    let require_64 = needs_64bit_container(container_payload_size, data_size, extra_chunk_sizes);
    if require_64 {
        let target_kind = match preferred_kind {
            ContainerKind::Bw64 => ContainerKind::Bw64,
            ContainerKind::Riff | ContainerKind::Rf64 => ContainerKind::Rf64,
        };
        let ds64 = build_ds64_for_chunks(
            container_payload_size,
            data_size,
            sample_count,
            extra_chunk_sizes,
        )?;
        Ok(ContainerPlan {
            target_kind,
            container_size_field: encode_size_or_placeholder(container_payload_size),
            data_size_field: encode_size_or_placeholder(data_size),
            emit_ds64: true,
            emit_junk_placeholder: false,
            ds64: Some(ds64),
            reason: String::from("文件或子块长度达到 32 位上限，启用 64 位容器与 ds64 替换表"),
        })
    } else if preferred_kind.requires_ds64() {
        Ok(ContainerPlan {
            target_kind: ContainerKind::Riff,
            container_size_field: container_payload_size as u32,
            data_size_field: data_size as u32,
            emit_ds64: false,
            emit_junk_placeholder: true,
            ds64: None,
            reason: String::from("文件未超过 4GB 上限，可降级为 RIFF 并保留 JUNK 占位以便原地升级"),
        })
    } else {
        Ok(ContainerPlan {
            target_kind: ContainerKind::Riff,
            container_size_field: container_payload_size as u32,
            data_size_field: data_size as u32,
            emit_ds64: false,
            emit_junk_placeholder: false,
            ds64: None,
            reason: String::from("文件未超过 4GB 上限，直接使用标准 RIFF 容器"),
        })
    }
}

pub fn validate_and_resolve(view: &ContainerHeaderView) -> Result<ValidationReport, Rf64SpecError> {
    let kind = ContainerKind::from_fourcc(view.container_id)?;
    if view.form_type.0 != WAVE_FORM {
        return Err(Rf64SpecError::InvalidFormType {
            found: view.form_type,
        });
    }
    if view.actual_file_bytes < CONTAINER_HEADER_BYTES {
        return Err(Rf64SpecError::FileTooSmall {
            minimum: CONTAINER_HEADER_BYTES,
            actual: view.actual_file_bytes,
        });
    }
    let actual_payload = view.actual_file_bytes - CHUNK_HEADER_BYTES;
    if kind.requires_ds64() {
        validate_extended_container(kind, view, actual_payload)
    } else {
        validate_riff_container(view, actual_payload)
    }
}

fn validate_riff_container(
    view: &ContainerHeaderView,
    actual_payload: u64,
) -> Result<ValidationReport, Rf64SpecError> {
    if view.declared_container_size_u32 == PLACEHOLDER_U32 {
        return Err(Rf64SpecError::UnexpectedContainerPlaceholder {
            kind: ContainerKind::Riff,
        });
    }
    let effective_container_size = u64::from(view.declared_container_size_u32);
    if effective_container_size != actual_payload {
        return Err(Rf64SpecError::ContainerSizeMismatch {
            declared: effective_container_size,
            actual_payload,
        });
    }
    let mut resolved_chunks = Vec::with_capacity(view.chunks.len());
    let mut data_size = None;
    for chunk in &view.chunks {
        if !chunk.id.is_valid_ascii() {
            return Err(Rf64SpecError::InvalidChunkId { found: chunk.id });
        }
        if chunk.is_placeholder() {
            return Err(Rf64SpecError::PlaceholderWithoutDs64 { chunk_id: chunk.id });
        }
        let effective_size = u64::from(chunk.declared_size_u32);
        let padded_total = padded_chunk_total_bytes(effective_size)?;
        let raw_end = chunk
            .offset
            .checked_add(CHUNK_HEADER_BYTES)
            .and_then(|v| v.checked_add(effective_size))
            .ok_or(Rf64SpecError::SizeArithmeticOverflow {
                context: "子块结束偏移量溢出",
            })?;
        if raw_end > view.actual_file_bytes {
            return Err(Rf64SpecError::ChunkOutOfBounds {
                chunk_id: chunk.id,
                end: raw_end,
                file_bytes: view.actual_file_bytes,
            });
        }
        if chunk.id.0 == DATA_ID {
            data_size = Some(effective_size);
        }
        resolved_chunks.push(ResolvedChunk {
            id: chunk.id,
            offset: chunk.offset,
            effective_size,
            used_ds64_override: false,
            padded_total_bytes: padded_total,
        });
    }
    let effective_data_size = data_size.ok_or(Rf64SpecError::MissingDataChunk)?;
    Ok(ValidationReport {
        container_kind: ContainerKind::Riff,
        effective_container_size,
        effective_data_size,
        sample_count: 0,
        resolved_chunks,
        replaced_placeholders: BTreeSet::new(),
        requires_64bit_container: false,
    })
}

fn validate_extended_container(
    kind: ContainerKind,
    view: &ContainerHeaderView,
    actual_payload: u64,
) -> Result<ValidationReport, Rf64SpecError> {
    let ds64 = view
        .ds64
        .as_ref()
        .ok_or(Rf64SpecError::MissingDs64Chunk { kind })?;
    let table_map = ds64.lookup_table_map()?;
    let first = view
        .chunks
        .first()
        .ok_or(Rf64SpecError::MissingDs64Chunk { kind })?;
    if first.id.0 != DS64_ID || first.offset != CONTAINER_HEADER_BYTES {
        return Err(Rf64SpecError::Ds64NotFirstChunk {
            found: first.id,
            offset: first.offset,
        });
    }
    let limit = u64::from(PLACEHOLDER_U32);
    let mut replaced_placeholders = BTreeSet::new();
    let effective_container_size = if view.declared_container_size_u32 == PLACEHOLDER_U32 {
        replaced_placeholders.insert(kind.fourcc());
        ds64.riff_size
    } else if ds64.riff_size >= limit {
        return Err(Rf64SpecError::PlaceholderRequiredForLargeSize {
            chunk_id: kind.fourcc(),
            actual_size: ds64.riff_size,
        });
    } else {
        let declared = u64::from(view.declared_container_size_u32);
        if declared != ds64.riff_size {
            return Err(Rf64SpecError::ContainerSizeMismatch {
                declared,
                actual_payload: ds64.riff_size,
            });
        }
        declared
    };
    if effective_container_size != actual_payload {
        return Err(Rf64SpecError::ContainerSizeMismatch {
            declared: effective_container_size,
            actual_payload,
        });
    }

    let mut resolved_chunks = Vec::with_capacity(view.chunks.len());
    let mut seen_ds64 = false;
    let mut data_size = None;
    let mut requires_64bit = effective_container_size >= limit || ds64.data_size >= limit;

    for chunk in &view.chunks {
        if !chunk.id.is_valid_ascii() {
            return Err(Rf64SpecError::InvalidChunkId { found: chunk.id });
        }
        let (effective_size, used_override) = if chunk.id.0 == DS64_ID {
            if seen_ds64 {
                return Err(Rf64SpecError::DuplicateDs64Chunk {
                    offset: chunk.offset,
                });
            }
            seen_ds64 = true;
            if chunk.is_placeholder() {
                return Err(Rf64SpecError::UnexpectedDataPlaceholder { kind });
            }
            let expected_payload = ds64.payload_len()?;
            let declared = u64::from(chunk.declared_size_u32);
            if declared != expected_payload {
                return Err(Rf64SpecError::Ds64ChunkTruncated {
                    expected: expected_payload,
                    actual: declared,
                });
            }
            (declared, false)
        } else if chunk.id.0 == DATA_ID {
            if chunk.is_placeholder() {
                replaced_placeholders.insert(chunk.id);
                data_size = Some(ds64.data_size);
                (ds64.data_size, true)
            } else if ds64.data_size >= limit {
                return Err(Rf64SpecError::PlaceholderRequiredForLargeSize {
                    chunk_id: chunk.id,
                    actual_size: ds64.data_size,
                });
            } else if u64::from(chunk.declared_size_u32) != ds64.data_size {
                return Err(Rf64SpecError::DataSizeMismatch {
                    ds64_size: ds64.data_size,
                    header_size: chunk.declared_size_u32,
                });
            } else {
                data_size = Some(ds64.data_size);
                (ds64.data_size, false)
            }
        } else if chunk.is_placeholder() {
            let table_size = table_map
                .get(&chunk.id)
                .copied()
                .ok_or(Rf64SpecError::PlaceholderMissingTableEntry { chunk_id: chunk.id })?;
            replaced_placeholders.insert(chunk.id);
            if table_size >= limit {
                requires_64bit = true;
            }
            (table_size, true)
        } else if let Some(table_size) = table_map.get(&chunk.id).copied() {
            if table_size >= limit {
                return Err(Rf64SpecError::PlaceholderRequiredForLargeSize {
                    chunk_id: chunk.id,
                    actual_size: table_size,
                });
            }
            if table_size != u64::from(chunk.declared_size_u32) {
                return Err(Rf64SpecError::TableEntrySizeMismatch {
                    chunk_id: chunk.id,
                    ds64_size: table_size,
                    header_size: chunk.declared_size_u32,
                });
            }
            (table_size, false)
        } else {
            (u64::from(chunk.declared_size_u32), false)
        };

        let padded_total = padded_chunk_total_bytes(effective_size)?;
        let raw_end = chunk
            .offset
            .checked_add(CHUNK_HEADER_BYTES)
            .and_then(|v| v.checked_add(effective_size))
            .ok_or(Rf64SpecError::SizeArithmeticOverflow {
                context: "子块结束偏移量溢出",
            })?;
        if raw_end > view.actual_file_bytes {
            return Err(Rf64SpecError::ChunkOutOfBounds {
                chunk_id: chunk.id,
                end: raw_end,
                file_bytes: view.actual_file_bytes,
            });
        }
        resolved_chunks.push(ResolvedChunk {
            id: chunk.id,
            offset: chunk.offset,
            effective_size,
            used_ds64_override: used_override,
            padded_total_bytes: padded_total,
        });
    }

    let effective_data_size = data_size.ok_or(Rf64SpecError::MissingDataChunk)?;
    let requires_64bit_container = requires_64bit || !replaced_placeholders.is_empty();
    Ok(ValidationReport {
        container_kind: kind,
        effective_container_size,
        effective_data_size,
        sample_count: ds64.sample_count,
        resolved_chunks,
        replaced_placeholders,
        requires_64bit_container,
    })
}

pub fn expected_min_container_payload(
    ds64_chunk_bytes: u64,
    data_chunk_bytes: u64,
    extra_chunk_bytes: u64,
) -> Result<u64, Rf64SpecError> {
    RIFF_FORM_TYPE_BYTES
        .checked_add(ds64_chunk_bytes)
        .and_then(|v| v.checked_add(data_chunk_bytes))
        .and_then(|v| v.checked_add(extra_chunk_bytes))
        .ok_or(Rf64SpecError::SizeArithmeticOverflow {
            context: "最小容器载荷估算溢出",
        })
}

#[cfg(test)]
mod tests;

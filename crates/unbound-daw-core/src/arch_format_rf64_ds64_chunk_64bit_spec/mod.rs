use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const RIFF_ID: [u8; 4] = *b"RIFF";
const RF64_ID: [u8; 4] = *b"RF64";
const WAVE_ID: [u8; 4] = *b"WAVE";
const DS64_ID: [u8; 4] = *b"ds64";
const JUNK_ID: [u8; 4] = *b"JUNK";
const DATA_ID: [u8; 4] = *b"data";
const CHUNK_HEADER_LEN: u64 = 8;
const DS64_FIXED_LEN: u64 = 28;
const DS64_TABLE_ENTRY_LEN: u64 = 12;
const RIFF_SIZE_SENTINEL: u32 = u32::MAX;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FourCc(pub [u8; 4]);

impl FourCc {
    pub fn as_bytes(&self) -> [u8; 4] {
        self.0
    }

    pub fn is_valid_ascii(&self) -> bool {
        self.0.iter().all(|byte| (0x20..=0x7E).contains(byte))
    }

    pub fn is_reserved_for_table(&self) -> bool {
        self.0 == RIFF_ID
            || self.0 == RF64_ID
            || self.0 == WAVE_ID
            || self.0 == DS64_ID
            || self.0 == JUNK_ID
            || self.0 == DATA_ID
    }
}

impl fmt::Display for FourCc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for byte in self.0 {
            if (0x20..=0x7E).contains(&byte) {
                write!(f, "{}", byte as char)?;
            } else {
                write!(f, "\\x{byte:02X}")?;
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChunkSizeEntry {
    pub chunk_id: FourCc,
    pub chunk_size: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ds64Chunk {
    pub riff_size: u64,
    pub data_size: u64,
    pub sample_count: u64,
    pub table: Vec<ChunkSizeEntry>,
}

impl Ds64Chunk {
    pub fn payload_len(&self) -> Result<u64, Rf64SpecError> {
        let entry_count = self.table.len() as u64;
        let table_bytes = entry_count.checked_mul(DS64_TABLE_ENTRY_LEN).ok_or(
            Rf64SpecError::ArithmeticOverflow {
                field: "ds64 扩展表字节长度",
            },
        )?;
        DS64_FIXED_LEN
            .checked_add(table_bytes)
            .ok_or(Rf64SpecError::ArithmeticOverflow {
                field: "ds64 载荷总字节长度",
            })
    }

    pub fn total_chunk_len(&self) -> Result<u64, Rf64SpecError> {
        let payload = self.payload_len()?;
        payload
            .checked_add(CHUNK_HEADER_LEN)
            .ok_or(Rf64SpecError::ArithmeticOverflow {
                field: "ds64 块总字节长度",
            })
    }

    pub fn lookup_override(&self, chunk_id: FourCc) -> Option<u64> {
        if chunk_id.0 == DATA_ID {
            return Some(self.data_size);
        }
        self.table
            .iter()
            .find(|entry| entry.chunk_id == chunk_id)
            .map(|entry| entry.chunk_size)
    }

    pub fn to_table_map(&self) -> Result<BTreeMap<FourCc, u64>, Rf64SpecError> {
        let mut map = BTreeMap::new();
        for entry in &self.table {
            if !entry.chunk_id.is_valid_ascii() {
                return Err(Rf64SpecError::InvalidFourCc {
                    chunk_id: entry.chunk_id,
                });
            }
            if entry.chunk_id.is_reserved_for_table() {
                return Err(Rf64SpecError::ReservedTableChunkId {
                    chunk_id: entry.chunk_id,
                });
            }
            if map.insert(entry.chunk_id, entry.chunk_size).is_some() {
                return Err(Rf64SpecError::DuplicateTableEntry {
                    chunk_id: entry.chunk_id,
                });
            }
        }
        Ok(map)
    }

    pub fn encode_payload(&self) -> Result<Vec<u8>, Rf64SpecError> {
        let _ = self.to_table_map()?;
        let table_len =
            u32::try_from(self.table.len()).map_err(|_| Rf64SpecError::TableLengthOverflow {
                count: self.table.len(),
            })?;
        let payload_len = self.payload_len()?;
        let capacity =
            usize::try_from(payload_len).map_err(|_| Rf64SpecError::ArithmeticOverflow {
                field: "ds64 编码缓冲区容量",
            })?;
        let mut out = Vec::with_capacity(capacity);
        out.extend_from_slice(&self.riff_size.to_le_bytes());
        out.extend_from_slice(&self.data_size.to_le_bytes());
        out.extend_from_slice(&self.sample_count.to_le_bytes());
        out.extend_from_slice(&table_len.to_le_bytes());
        for entry in &self.table {
            out.extend_from_slice(&entry.chunk_id.as_bytes());
            out.extend_from_slice(&entry.chunk_size.to_le_bytes());
        }
        Ok(out)
    }

    pub fn decode_payload(bytes: &[u8]) -> Result<Self, Rf64SpecError> {
        let actual_len = bytes.len() as u64;
        if actual_len < DS64_FIXED_LEN {
            return Err(Rf64SpecError::Ds64PayloadTooShort {
                actual: actual_len,
                minimum: DS64_FIXED_LEN,
            });
        }
        let riff_size = read_u64_le(bytes, 0)?;
        let data_size = read_u64_le(bytes, 8)?;
        let sample_count = read_u64_le(bytes, 16)?;
        let table_length = read_u32_le(bytes, 24)?;
        let expected_table_bytes = (table_length as u64)
            .checked_mul(DS64_TABLE_ENTRY_LEN)
            .ok_or(Rf64SpecError::ArithmeticOverflow {
                field: "ds64 解码扩展表长度",
            })?;
        let expected_len = DS64_FIXED_LEN.checked_add(expected_table_bytes).ok_or(
            Rf64SpecError::ArithmeticOverflow {
                field: "ds64 解码载荷长度",
            },
        )?;
        if actual_len != expected_len {
            return Err(Rf64SpecError::Ds64PayloadLengthMismatch {
                declared_entries: table_length,
                expected: expected_len,
                actual: actual_len,
            });
        }
        let mut seen = BTreeSet::new();
        let mut table = Vec::with_capacity(table_length as usize);
        let mut offset = DS64_FIXED_LEN as usize;
        for _ in 0..table_length {
            let chunk_id = read_fourcc(bytes, offset)?;
            let chunk_size = read_u64_le(bytes, offset + 4)?;
            offset += DS64_TABLE_ENTRY_LEN as usize;
            if !chunk_id.is_valid_ascii() {
                return Err(Rf64SpecError::InvalidFourCc { chunk_id });
            }
            if chunk_id.is_reserved_for_table() {
                return Err(Rf64SpecError::ReservedTableChunkId { chunk_id });
            }
            if !seen.insert(chunk_id) {
                return Err(Rf64SpecError::DuplicateTableEntry { chunk_id });
            }
            table.push(ChunkSizeEntry {
                chunk_id,
                chunk_size,
            });
        }
        Ok(Self {
            riff_size,
            data_size,
            sample_count,
            table,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContainerHeader {
    pub container_id: FourCc,
    pub size_32: u32,
    pub form_type: FourCc,
}

impl ContainerHeader {
    pub fn is_rf64(&self) -> bool {
        self.container_id.0 == RF64_ID
    }

    pub fn is_riff(&self) -> bool {
        self.container_id.0 == RIFF_ID
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JunkPlaceholderSpec {
    pub chunk_offset: u64,
    pub payload_size: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpgradeStrategy {
    KeepRiff,
    InPlaceExact,
    InPlaceWithTrailingJunk { trailing_payload_size: u64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JunkUpgradePlan {
    pub target_container: FourCc,
    pub target_header_size_32: u32,
    pub ds64_payload_size: u64,
    pub strategy: UpgradeStrategy,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChunkDescriptor {
    pub chunk_id: FourCc,
    pub offset: u64,
    pub size_32: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedChunkSize {
    pub chunk_id: FourCc,
    pub effective_size: u64,
    pub overridden_by_ds64: bool,
    pub pad_byte_required: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationPolicy {
    pub require_sample_count_match: bool,
    pub allow_trailing_junk_on_upgrade: bool,
    pub require_rf64_sentinel: bool,
}

impl Default for ValidationPolicy {
    fn default() -> Self {
        Self {
            require_sample_count_match: true,
            allow_trailing_junk_on_upgrade: true,
            require_rf64_sentinel: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationReport {
    pub file_size: u64,
    pub resolved_chunks: Vec<ResolvedChunkSize>,
    pub total_frames: Option<u64>,
    pub upgrade_needed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Rf64SpecError {
    ArithmeticOverflow {
        field: &'static str,
    },
    InvalidFourCc {
        chunk_id: FourCc,
    },
    ReservedTableChunkId {
        chunk_id: FourCc,
    },
    DuplicateTableEntry {
        chunk_id: FourCc,
    },
    TableLengthOverflow {
        count: usize,
    },
    Ds64PayloadTooShort {
        actual: u64,
        minimum: u64,
    },
    Ds64PayloadLengthMismatch {
        declared_entries: u32,
        expected: u64,
        actual: u64,
    },
    UnsupportedContainerId {
        container_id: FourCc,
    },
    UnsupportedFormType {
        form_type: FourCc,
    },
    InvalidHeaderSentinel {
        actual_size_32: u32,
    },
    UnexpectedFirstChunk {
        chunk_id: FourCc,
    },
    MisplacedJunkPlaceholder {
        offset: u64,
        expected: u64,
    },
    JunkPlaceholderTooSmall {
        available: u64,
        required: u64,
    },
    UnalignedJunkRemainder {
        remainder: u64,
    },
    TrailingJunkNotAllowed {
        trailing_payload_size: u64,
    },
    MissingDs64Override {
        chunk_id: FourCc,
    },
    InconsistentDataSizeOverride {
        header_size_32: u32,
        ds64_size: u64,
    },
    InconsistentChunkSizeOverride {
        chunk_id: FourCc,
        header_size_32: u32,
        ds64_size: u64,
    },
    RiffSizeSmallerThanData {
        riff_size: u64,
        data_size: u64,
    },
    ZeroBlockAlign,
    UnalignedDataSize {
        data_size: u64,
        block_align: u32,
    },
    SampleCountMismatch {
        declared: u64,
        expected: u64,
    },
    BufferOutOfBounds {
        offset: usize,
        len: usize,
        total: usize,
    },
}

impl fmt::Display for Rf64SpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ArithmeticOverflow { field } => {
                write!(f, "{field} 计算发生整数溢出")
            }
            Self::InvalidFourCc { chunk_id } => {
                write!(f, "非法块标识 FourCC：{chunk_id}")
            }
            Self::ReservedTableChunkId { chunk_id } => {
                write!(f, "ds64 扩展表禁止包含保留块标识：{chunk_id}")
            }
            Self::DuplicateTableEntry { chunk_id } => {
                write!(f, "ds64 扩展表存在重复块标识：{chunk_id}")
            }
            Self::TableLengthOverflow { count } => {
                write!(f, "ds64 扩展表条目数量超出 u32 上限：{count}")
            }
            Self::Ds64PayloadTooShort { actual, minimum } => {
                write!(
                    f,
                    "ds64 载荷过短：实际 {actual} 字节，最小要求 {minimum} 字节"
                )
            }
            Self::Ds64PayloadLengthMismatch {
                declared_entries,
                expected,
                actual,
            } => {
                write!(
                    f,
                    "ds64 载荷长度与表项数量不匹配：声明 {declared_entries} 项，预期 {expected} 字节，实际 {actual} 字节"
                )
            }
            Self::UnsupportedContainerId { container_id } => {
                write!(f, "不支持的容器标识：{container_id}，仅允许 RIFF 或 RF64")
            }
            Self::UnsupportedFormType { form_type } => {
                write!(f, "不支持的表单类型：{form_type}，仅允许 WAVE")
            }
            Self::InvalidHeaderSentinel { actual_size_32 } => {
                write!(
                    f,
                    "RF64 容器头 32 位尺寸必须为 0xFFFFFFFF，实际为 0x{actual_size_32:08X}"
                )
            }
            Self::UnexpectedFirstChunk { chunk_id } => {
                write!(f, "RF64 首个子块必须为 ds64，实际为 {chunk_id}")
            }
            Self::MisplacedJunkPlaceholder { offset, expected } => {
                write!(
                    f,
                    "JUNK 占位块偏移非法：实际位于 {offset}，预期位于 {expected}"
                )
            }
            Self::JunkPlaceholderTooSmall {
                available,
                required,
            } => {
                write!(
                    f,
                    "JUNK 占位块容量不足以升级为 ds64：可用 {available} 字节，需要 {required} 字节"
                )
            }
            Self::UnalignedJunkRemainder { remainder } => {
                write!(
                    f,
                    "JUNK 升级为 ds64 后剩余 {remainder} 字节，无法构成合法子块头（至少 8 字节）"
                )
            }
            Self::TrailingJunkNotAllowed {
                trailing_payload_size,
            } => {
                write!(
                    f,
                    "当前策略禁止保留尾部 JUNK 填充块（剩余载荷 {trailing_payload_size} 字节）"
                )
            }
            Self::MissingDs64Override { chunk_id } => {
                write!(
                    f,
                    "块 {chunk_id} 的 32 位尺寸为 0xFFFFFFFF，但 ds64 中缺少对应的 64 位覆盖值"
                )
            }
            Self::InconsistentDataSizeOverride {
                header_size_32,
                ds64_size,
            } => {
                write!(
                    f,
                    "data 块 32 位尺寸 0x{header_size_32:08X} 与 ds64 data_size ({ds64_size}) 不一致"
                )
            }
            Self::InconsistentChunkSizeOverride {
                chunk_id,
                header_size_32,
                ds64_size,
            } => {
                write!(
                    f,
                    "块 {chunk_id} 的 32 位尺寸 0x{header_size_32:08X} 与 ds64 扩展表尺寸 ({ds64_size}) 不一致"
                )
            }
            Self::RiffSizeSmallerThanData {
                riff_size,
                data_size,
            } => {
                write!(
                    f,
                    "ds64 riff_size ({riff_size}) 小于 data_size ({data_size})"
                )
            }
            Self::ZeroBlockAlign => {
                write!(f, "音频帧对齐字节数 block_align 不能为 0")
            }
            Self::UnalignedDataSize {
                data_size,
                block_align,
            } => {
                write!(
                    f,
                    "data_size ({data_size}) 不能被 block_align ({block_align}) 整除"
                )
            }
            Self::SampleCountMismatch { declared, expected } => {
                write!(
                    f,
                    "ds64 sample_count ({declared}) 与按 data_size 计算的帧数 ({expected}) 不一致"
                )
            }
            Self::BufferOutOfBounds { offset, len, total } => {
                write!(
                    f,
                    "缓冲区读取越界：偏移 {offset}，需要 {len} 字节，总长 {total} 字节"
                )
            }
        }
    }
}

impl std::error::Error for Rf64SpecError {}

pub fn needs_rf64_upgrade(riff_size: u64, data_size: u64, table: &[ChunkSizeEntry]) -> bool {
    let sentinel = u64::from(RIFF_SIZE_SENTINEL);
    riff_size >= sentinel
        || data_size >= sentinel
        || table.iter().any(|entry| entry.chunk_size >= sentinel)
}

pub fn plan_junk_upgrade(
    placeholder: JunkPlaceholderSpec,
    ds64: &Ds64Chunk,
    policy: &ValidationPolicy,
) -> Result<JunkUpgradePlan, Rf64SpecError> {
    let _ = ds64.to_table_map()?;
    if placeholder.chunk_offset != 12 {
        return Err(Rf64SpecError::MisplacedJunkPlaceholder {
            offset: placeholder.chunk_offset,
            expected: 12,
        });
    }
    let required_payload = ds64.payload_len()?;
    if !needs_rf64_upgrade(ds64.riff_size, ds64.data_size, &ds64.table) {
        let header_size =
            u32::try_from(ds64.riff_size).map_err(|_| Rf64SpecError::ArithmeticOverflow {
                field: "RIFF 32 位容器尺寸",
            })?;
        return Ok(JunkUpgradePlan {
            target_container: FourCc(RIFF_ID),
            target_header_size_32: header_size,
            ds64_payload_size: required_payload,
            strategy: UpgradeStrategy::KeepRiff,
        });
    }
    if placeholder.payload_size < required_payload {
        return Err(Rf64SpecError::JunkPlaceholderTooSmall {
            available: placeholder.payload_size,
            required: required_payload,
        });
    }
    let remainder = placeholder.payload_size - required_payload;
    if remainder == 0 {
        return Ok(JunkUpgradePlan {
            target_container: FourCc(RF64_ID),
            target_header_size_32: RIFF_SIZE_SENTINEL,
            ds64_payload_size: required_payload,
            strategy: UpgradeStrategy::InPlaceExact,
        });
    }
    if remainder < CHUNK_HEADER_LEN {
        return Err(Rf64SpecError::UnalignedJunkRemainder { remainder });
    }
    let trailing_payload_size = remainder - CHUNK_HEADER_LEN;
    if !policy.allow_trailing_junk_on_upgrade {
        return Err(Rf64SpecError::TrailingJunkNotAllowed {
            trailing_payload_size,
        });
    }
    Ok(JunkUpgradePlan {
        target_container: FourCc(RF64_ID),
        target_header_size_32: RIFF_SIZE_SENTINEL,
        ds64_payload_size: required_payload,
        strategy: UpgradeStrategy::InPlaceWithTrailingJunk {
            trailing_payload_size,
        },
    })
}

pub fn resolve_chunk_size(
    descriptor: &ChunkDescriptor,
    ds64: &Ds64Chunk,
    table_map: &BTreeMap<FourCc, u64>,
) -> Result<ResolvedChunkSize, Rf64SpecError> {
    if !descriptor.chunk_id.is_valid_ascii() {
        return Err(Rf64SpecError::InvalidFourCc {
            chunk_id: descriptor.chunk_id,
        });
    }
    let size_64 = u64::from(descriptor.size_32);
    if descriptor.chunk_id.0 == DATA_ID {
        if descriptor.size_32 == RIFF_SIZE_SENTINEL {
            return Ok(ResolvedChunkSize {
                chunk_id: descriptor.chunk_id,
                effective_size: ds64.data_size,
                overridden_by_ds64: true,
                pad_byte_required: ds64.data_size % 2 == 1,
            });
        }
        if ds64.data_size != size_64 {
            return Err(Rf64SpecError::InconsistentDataSizeOverride {
                header_size_32: descriptor.size_32,
                ds64_size: ds64.data_size,
            });
        }
        return Ok(ResolvedChunkSize {
            chunk_id: descriptor.chunk_id,
            effective_size: size_64,
            overridden_by_ds64: false,
            pad_byte_required: size_64 % 2 == 1,
        });
    }
    if let Some(&override_size) = table_map.get(&descriptor.chunk_id) {
        if descriptor.size_32 != RIFF_SIZE_SENTINEL && override_size != size_64 {
            return Err(Rf64SpecError::InconsistentChunkSizeOverride {
                chunk_id: descriptor.chunk_id,
                header_size_32: descriptor.size_32,
                ds64_size: override_size,
            });
        }
        return Ok(ResolvedChunkSize {
            chunk_id: descriptor.chunk_id,
            effective_size: override_size,
            overridden_by_ds64: descriptor.size_32 == RIFF_SIZE_SENTINEL,
            pad_byte_required: override_size % 2 == 1,
        });
    }
    if descriptor.size_32 == RIFF_SIZE_SENTINEL {
        return Err(Rf64SpecError::MissingDs64Override {
            chunk_id: descriptor.chunk_id,
        });
    }
    Ok(ResolvedChunkSize {
        chunk_id: descriptor.chunk_id,
        effective_size: size_64,
        overridden_by_ds64: false,
        pad_byte_required: size_64 % 2 == 1,
    })
}

pub fn validate_rf64_layout(
    header: &ContainerHeader,
    ds64: &Ds64Chunk,
    chunks: &[ChunkDescriptor],
    block_align: Option<u32>,
    policy: &ValidationPolicy,
) -> Result<ValidationReport, Rf64SpecError> {
    if !header.is_rf64() && !header.is_riff() {
        return Err(Rf64SpecError::UnsupportedContainerId {
            container_id: header.container_id,
        });
    }
    if header.form_type.0 != WAVE_ID {
        return Err(Rf64SpecError::UnsupportedFormType {
            form_type: header.form_type,
        });
    }
    let table_map = ds64.to_table_map()?;
    if header.is_rf64() && policy.require_rf64_sentinel && header.size_32 != RIFF_SIZE_SENTINEL {
        return Err(Rf64SpecError::InvalidHeaderSentinel {
            actual_size_32: header.size_32,
        });
    }
    if header.is_rf64() {
        match chunks.first() {
            Some(first) if first.chunk_id.0 == DS64_ID => {}
            Some(first) => {
                return Err(Rf64SpecError::UnexpectedFirstChunk {
                    chunk_id: first.chunk_id,
                });
            }
            None => {
                return Err(Rf64SpecError::UnexpectedFirstChunk {
                    chunk_id: FourCc([0; 4]),
                });
            }
        }
    }
    if ds64.riff_size < ds64.data_size {
        return Err(Rf64SpecError::RiffSizeSmallerThanData {
            riff_size: ds64.riff_size,
            data_size: ds64.data_size,
        });
    }
    let file_size =
        ds64.riff_size
            .checked_add(CHUNK_HEADER_LEN)
            .ok_or(Rf64SpecError::ArithmeticOverflow {
                field: "容器总文件字节数",
            })?;
    let total_frames = match block_align {
        Some(0) => return Err(Rf64SpecError::ZeroBlockAlign),
        Some(align) => {
            let align_u64 = u64::from(align);
            if ds64.data_size % align_u64 != 0 {
                return Err(Rf64SpecError::UnalignedDataSize {
                    data_size: ds64.data_size,
                    block_align: align,
                });
            }
            let frames = ds64.data_size / align_u64;
            if policy.require_sample_count_match && ds64.sample_count != frames {
                return Err(Rf64SpecError::SampleCountMismatch {
                    declared: ds64.sample_count,
                    expected: frames,
                });
            }
            Some(frames)
        }
        None => None,
    };
    let mut resolved_chunks = Vec::with_capacity(chunks.len());
    for chunk in chunks {
        resolved_chunks.push(resolve_chunk_size(chunk, ds64, &table_map)?);
    }
    let upgrade_needed = needs_rf64_upgrade(ds64.riff_size, ds64.data_size, &ds64.table);
    Ok(ValidationReport {
        file_size,
        resolved_chunks,
        total_frames,
        upgrade_needed,
    })
}

fn read_u32_le(bytes: &[u8], offset: usize) -> Result<u32, Rf64SpecError> {
    let end = offset
        .checked_add(4)
        .ok_or(Rf64SpecError::ArithmeticOverflow {
            field: "u32 读取偏移",
        })?;
    let slice = bytes
        .get(offset..end)
        .ok_or(Rf64SpecError::BufferOutOfBounds {
            offset,
            len: 4,
            total: bytes.len(),
        })?;
    let array = [slice[0], slice[1], slice[2], slice[3]];
    Ok(u32::from_le_bytes(array))
}

fn read_u64_le(bytes: &[u8], offset: usize) -> Result<u64, Rf64SpecError> {
    let end = offset
        .checked_add(8)
        .ok_or(Rf64SpecError::ArithmeticOverflow {
            field: "u64 读取偏移",
        })?;
    let slice = bytes
        .get(offset..end)
        .ok_or(Rf64SpecError::BufferOutOfBounds {
            offset,
            len: 8,
            total: bytes.len(),
        })?;
    let array = [
        slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
    ];
    Ok(u64::from_le_bytes(array))
}

fn read_fourcc(bytes: &[u8], offset: usize) -> Result<FourCc, Rf64SpecError> {
    let end = offset
        .checked_add(4)
        .ok_or(Rf64SpecError::ArithmeticOverflow {
            field: "FourCC 读取偏移",
        })?;
    let slice = bytes
        .get(offset..end)
        .ok_or(Rf64SpecError::BufferOutOfBounds {
            offset,
            len: 4,
            total: bytes.len(),
        })?;
    Ok(FourCc([slice[0], slice[1], slice[2], slice[3]]))
}

#[cfg(test)]
mod tests;

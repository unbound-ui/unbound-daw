use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const SENTINEL_U32: u32 = u32::MAX;
const SAFE_RIFF_MAX_SIZE: u64 = (u32::MAX - 1) as u64;
const DS64_FIXED_HEADER_BYTES: usize = 28;
const DS64_TABLE_ENTRY_BYTES: usize = 12;
const MAX_DS64_TABLE_ENTRIES: usize = 1024;
const CHUNK_HEADER_BYTES: u64 = 8;
const FORM_TYPE_BYTES: u64 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ContainerMagic {
    Riff,
    Rf64,
    Bw64,
}

impl ContainerMagic {
    pub fn as_four_bytes(self) -> [u8; 4] {
        match self {
            Self::Riff => *b"RIFF",
            Self::Rf64 => *b"RF64",
            Self::Bw64 => *b"BW64",
        }
    }

    pub fn from_four_bytes(bytes: [u8; 4]) -> Result<Self, Ds64SpecError> {
        match &bytes {
            b"RIFF" => Ok(Self::Riff),
            b"RF64" => Ok(Self::Rf64),
            b"BW64" => Ok(Self::Bw64),
            _ => {
                let text = String::from_utf8_lossy(&bytes).into_owned();
                Err(Ds64SpecError::UnsupportedMagic(text))
            }
        }
    }

    pub fn is_extended_64(self) -> bool {
        matches!(self, Self::Rf64 | Self::Bw64)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Riff => "RIFF",
            Self::Rf64 => "RF64",
            Self::Bw64 => "BW64",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FourCc([u8; 4]);

impl FourCc {
    pub fn new(bytes: [u8; 4]) -> Result<Self, Ds64SpecError> {
        for &byte in &bytes {
            if !(0x20..=0x7E).contains(&byte) {
                return Err(Ds64SpecError::InvalidFourCc(format!("{:?}", bytes)));
            }
        }
        Ok(Self(bytes))
    }

    pub fn from_ascii_str(s: &str) -> Result<Self, Ds64SpecError> {
        let bytes = s.as_bytes();
        if bytes.len() != 4 {
            return Err(Ds64SpecError::InvalidFourCc(s.to_owned()));
        }
        Self::new([bytes[0], bytes[1], bytes[2], bytes[3]])
    }

    pub fn as_bytes(self) -> [u8; 4] {
        self.0
    }

    pub fn as_str(&self) -> String {
        String::from_utf8_lossy(&self.0).into_owned()
    }

    pub fn is_data_chunk(self) -> bool {
        self.0 == *b"data"
    }

    pub fn is_ds64_chunk(self) -> bool {
        self.0 == *b"ds64"
    }

    pub fn is_junk_chunk(self) -> bool {
        self.0 == *b"JUNK"
    }

    pub fn is_reserved_ds64_table_target(self) -> bool {
        matches!(
            &self.0,
            b"data" | b"fmt " | b"ds64" | b"RIFF" | b"RF64" | b"BW64"
        )
    }
}

impl fmt::Display for FourCc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ds64Header {
    pub riff_size: u64,
    pub data_size: u64,
    pub sample_count: u64,
    pub table: BTreeMap<FourCc, u64>,
}

impl Ds64Header {
    pub fn new(riff_size: u64, data_size: u64, sample_count: u64) -> Self {
        Self {
            riff_size,
            data_size,
            sample_count,
            table: BTreeMap::new(),
        }
    }

    pub fn insert_table_entry(
        &mut self,
        chunk_id: FourCc,
        size_bytes: u64,
    ) -> Result<(), Ds64SpecError> {
        if chunk_id.is_reserved_ds64_table_target() {
            return Err(Ds64SpecError::ReservedTableTarget(chunk_id.as_str()));
        }
        if self.table.contains_key(&chunk_id) {
            return Err(Ds64SpecError::DuplicateTableEntry(chunk_id.as_str()));
        }
        if self.table.len() >= MAX_DS64_TABLE_ENTRIES {
            return Err(Ds64SpecError::TableEntryOverflow {
                limit: MAX_DS64_TABLE_ENTRIES,
                actual: self.table.len() + 1,
            });
        }
        self.table.insert(chunk_id, size_bytes);
        Ok(())
    }

    pub fn validate(&self) -> Result<(), Ds64SpecError> {
        if self.table.len() > MAX_DS64_TABLE_ENTRIES {
            return Err(Ds64SpecError::TableEntryOverflow {
                limit: MAX_DS64_TABLE_ENTRIES,
                actual: self.table.len(),
            });
        }
        for &chunk_id in self.table.keys() {
            if chunk_id.is_reserved_ds64_table_target() {
                return Err(Ds64SpecError::ReservedTableTarget(chunk_id.as_str()));
            }
        }
        if self.data_size > 0 && self.sample_count == 0 {
            return Err(Ds64SpecError::ZeroSampleCountWithData);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChunkRecord {
    pub id: FourCc,
    pub header_size_field: u32,
    pub physical_size: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContainerSnapshot {
    pub magic: ContainerMagic,
    pub outer_header_size: u32,
    pub file_size_bytes: u64,
    pub ds64_position_index: Option<usize>,
    pub ds64: Option<Ds64Header>,
    pub chunks: Vec<ChunkRecord>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverrideResolutionSource {
    Header32,
    Ds64PrimaryField,
    Ds64TableEntry,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedChunkSize {
    pub id: FourCc,
    pub resolved_size: u64,
    pub source: OverrideResolutionSource,
    pub padding_byte: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DowngradePolicy {
    PreserveExtended,
    DowngradeToRiffWhenSafe,
    StrictRejectDowngrade,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DowngradeAction {
    NoChange,
    ConvertToRiffReplaceDs64WithJunk {
        new_riff_size: u32,
        junk_payload_bytes: u32,
    },
    ConvertToRiffStripDs64 {
        new_riff_size: u32,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValidationSeverity {
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationIssue {
    pub code: &'static str,
    pub severity: ValidationSeverity,
    pub chunk_id: Option<FourCc>,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DowngradeAssessment {
    pub target_magic: ContainerMagic,
    pub action: DowngradeAction,
    pub safe_to_downgrade: bool,
    pub reasons: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationReport {
    pub magic: ContainerMagic,
    pub effective_riff_size: u64,
    pub effective_data_size: u64,
    pub resolved_chunks: Vec<ResolvedChunkSize>,
    pub issues: Vec<ValidationIssue>,
    pub is_valid: bool,
    pub downgrade_assessment: DowngradeAssessment,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ds64SpecError {
    InvalidFourCc(String),
    DuplicateTableEntry(String),
    ReservedTableTarget(String),
    TableEntryOverflow {
        limit: usize,
        actual: usize,
    },
    MissingDs64Chunk,
    Ds64NotFirstChunk(usize),
    MissingTableOverride(String),
    ContainerSizeMismatch {
        expected: u64,
        actual: u64,
    },
    ChunkSizeMismatch {
        chunk: String,
        expected: u64,
        actual: u64,
    },
    IntegerOverflow(String),
    DowngradeBlocked(String),
    SerializationTruncated {
        expected: usize,
        actual: usize,
    },
    InvalidDs64PayloadSize(usize),
    ZeroSampleCountWithData,
    UnsupportedMagic(String),
}

impl fmt::Display for Ds64SpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidFourCc(raw) => {
                write!(f, "块标识 FourCC 非法（仅允许可见 ASCII 字符）：{raw}")
            }
            Self::DuplicateTableEntry(id) => {
                write!(f, "ds64 块表存在重复的块标识覆写项：{id}")
            }
            Self::ReservedTableTarget(id) => {
                write!(f, "ds64 块表不允许覆写保留块标识：{id}")
            }
            Self::TableEntryOverflow { limit, actual } => {
                write!(
                    f,
                    "ds64 块表条目数量超出规范上限：上限 {limit}，实际 {actual}"
                )
            }
            Self::MissingDs64Chunk => {
                write!(f, "RF64/BW64 容器缺少必需的 ds64 扩展长度块")
            }
            Self::Ds64NotFirstChunk(idx) => {
                write!(
                    f,
                    "ds64 块必须位于 WAVE 容器首个子块位置（索引 0），当前索引：{idx}"
                )
            }
            Self::MissingTableOverride(id) => {
                write!(
                    f,
                    "子块 {id} 头长度为 0xFFFFFFFF 哨兵值，但 ds64 块表缺少对应 64 位覆写项"
                )
            }
            Self::ContainerSizeMismatch { expected, actual } => {
                write!(
                    f,
                    "容器有效总长度与文件物理大小不一致：期望 {expected} 字节，实际 {actual} 字节"
                )
            }
            Self::ChunkSizeMismatch {
                chunk,
                expected,
                actual,
            } => {
                write!(
                    f,
                    "子块 {chunk} 解析长度与物理长度不一致：期望 {expected} 字节，实际 {actual} 字节"
                )
            }
            Self::IntegerOverflow(ctx) => {
                write!(f, "长度计算发生整数溢出：{ctx}")
            }
            Self::DowngradeBlocked(reason) => {
                write!(f, "禁止降级为标准 RIFF 容器：{reason}")
            }
            Self::SerializationTruncated { expected, actual } => {
                write!(
                    f,
                    "ds64 载荷反序列化数据被截断：至少需要 {expected} 字节，实际 {actual} 字节"
                )
            }
            Self::InvalidDs64PayloadSize(len) => {
                write!(f, "ds64 载荷总字节数不符合条目对齐规范：{len} 字节")
            }
            Self::ZeroSampleCountWithData => {
                write!(f, "ds64 声明 data 块长度大于 0，但采样帧数为 0")
            }
            Self::UnsupportedMagic(magic) => {
                write!(f, "不支持的音频容器魔数标识：{magic}")
            }
        }
    }
}

impl std::error::Error for Ds64SpecError {}

pub fn compute_padded_chunk_bytes(payload_size: u64) -> Result<u64, Ds64SpecError> {
    let pad = payload_size & 1;
    let body = payload_size
        .checked_add(pad)
        .ok_or_else(|| Ds64SpecError::IntegerOverflow("子块对齐补零计算".to_owned()))?;
    CHUNK_HEADER_BYTES
        .checked_add(body)
        .ok_or_else(|| Ds64SpecError::IntegerOverflow("子块头与载荷总长计算".to_owned()))
}

pub fn compute_total_container_bytes(chunks: &[ResolvedChunkSize]) -> Result<u64, Ds64SpecError> {
    let mut total = FORM_TYPE_BYTES;
    for chunk in chunks {
        let padded = compute_padded_chunk_bytes(chunk.resolved_size)?;
        total = total
            .checked_add(padded)
            .ok_or_else(|| Ds64SpecError::IntegerOverflow("容器总载荷累加".to_owned()))?;
    }
    Ok(total)
}

pub fn check_u32_boundary_upgrade(
    riff_size: u64,
    data_size: u64,
    extras: &BTreeMap<FourCc, u64>,
) -> bool {
    if riff_size > SAFE_RIFF_MAX_SIZE || data_size > SAFE_RIFF_MAX_SIZE {
        return true;
    }
    extras.values().any(|&size| size > SAFE_RIFF_MAX_SIZE)
}

pub fn encode_ds64_payload(header: &Ds64Header) -> Result<Vec<u8>, Ds64SpecError> {
    header.validate()?;
    let table_len = header.table.len();
    let table_len_u32 = u32::try_from(table_len)
        .map_err(|_| Ds64SpecError::IntegerOverflow("ds64 块表长度转换 u32".to_owned()))?;
    let total_bytes = table_len
        .checked_mul(DS64_TABLE_ENTRY_BYTES)
        .and_then(|v| v.checked_add(DS64_FIXED_HEADER_BYTES))
        .ok_or_else(|| Ds64SpecError::IntegerOverflow("ds64 序列化缓冲区容量".to_owned()))?;
    let mut buf = Vec::with_capacity(total_bytes);
    buf.extend_from_slice(&header.riff_size.to_le_bytes());
    buf.extend_from_slice(&header.data_size.to_le_bytes());
    buf.extend_from_slice(&header.sample_count.to_le_bytes());
    buf.extend_from_slice(&table_len_u32.to_le_bytes());
    for (chunk_id, &size_bytes) in &header.table {
        buf.extend_from_slice(&chunk_id.as_bytes());
        buf.extend_from_slice(&size_bytes.to_le_bytes());
    }
    Ok(buf)
}

pub fn decode_ds64_payload(bytes: &[u8]) -> Result<Ds64Header, Ds64SpecError> {
    if bytes.len() < DS64_FIXED_HEADER_BYTES {
        return Err(Ds64SpecError::SerializationTruncated {
            expected: DS64_FIXED_HEADER_BYTES,
            actual: bytes.len(),
        });
    }
    let riff_size = read_u64_le(bytes, 0)?;
    let data_size = read_u64_le(bytes, 8)?;
    let sample_count = read_u64_le(bytes, 16)?;
    let table_len_u32 = read_u32_le(bytes, 24)?;
    let table_len = usize::try_from(table_len_u32)
        .map_err(|_| Ds64SpecError::IntegerOverflow("ds64 表条目数转换 usize".to_owned()))?;
    if table_len > MAX_DS64_TABLE_ENTRIES {
        return Err(Ds64SpecError::TableEntryOverflow {
            limit: MAX_DS64_TABLE_ENTRIES,
            actual: table_len,
        });
    }
    let expected_bytes = table_len
        .checked_mul(DS64_TABLE_ENTRY_BYTES)
        .and_then(|v| v.checked_add(DS64_FIXED_HEADER_BYTES))
        .ok_or_else(|| Ds64SpecError::IntegerOverflow("ds64 期望总字节数计算".to_owned()))?;
    if bytes.len() < expected_bytes {
        return Err(Ds64SpecError::SerializationTruncated {
            expected: expected_bytes,
            actual: bytes.len(),
        });
    }
    if bytes.len() != expected_bytes {
        return Err(Ds64SpecError::InvalidDs64PayloadSize(bytes.len()));
    }
    let mut header = Ds64Header::new(riff_size, data_size, sample_count);
    for idx in 0..table_len {
        let offset = DS64_FIXED_HEADER_BYTES + idx * DS64_TABLE_ENTRY_BYTES;
        let id = FourCc::new([
            bytes[offset],
            bytes[offset + 1],
            bytes[offset + 2],
            bytes[offset + 3],
        ])?;
        let size_bytes = read_u64_le(bytes, offset + 4)?;
        header.insert_table_entry(id, size_bytes)?;
    }
    header.validate()?;
    Ok(header)
}

fn read_u32_le(bytes: &[u8], offset: usize) -> Result<u32, Ds64SpecError> {
    let end = offset
        .checked_add(4)
        .ok_or_else(|| Ds64SpecError::IntegerOverflow("读取 u32 偏移溢出".to_owned()))?;
    let slice = bytes
        .get(offset..end)
        .ok_or(Ds64SpecError::SerializationTruncated {
            expected: end,
            actual: bytes.len(),
        })?;
    let arr: [u8; 4] = slice
        .try_into()
        .map_err(|_| Ds64SpecError::SerializationTruncated {
            expected: end,
            actual: bytes.len(),
        })?;
    Ok(u32::from_le_bytes(arr))
}

fn read_u64_le(bytes: &[u8], offset: usize) -> Result<u64, Ds64SpecError> {
    let end = offset
        .checked_add(8)
        .ok_or_else(|| Ds64SpecError::IntegerOverflow("读取 u64 偏移溢出".to_owned()))?;
    let slice = bytes
        .get(offset..end)
        .ok_or(Ds64SpecError::SerializationTruncated {
            expected: end,
            actual: bytes.len(),
        })?;
    let arr: [u8; 8] = slice
        .try_into()
        .map_err(|_| Ds64SpecError::SerializationTruncated {
            expected: end,
            actual: bytes.len(),
        })?;
    Ok(u64::from_le_bytes(arr))
}

pub fn resolve_chunk_size(
    magic: ContainerMagic,
    record: &ChunkRecord,
    ds64: Option<&Ds64Header>,
) -> Result<ResolvedChunkSize, Ds64SpecError> {
    let (resolved_size, source) = if record.header_size_field == SENTINEL_U32 {
        if !magic.is_extended_64() {
            return Err(Ds64SpecError::MissingDs64Chunk);
        }
        let header = ds64.ok_or(Ds64SpecError::MissingDs64Chunk)?;
        if record.id.is_data_chunk() {
            (header.data_size, OverrideResolutionSource::Ds64PrimaryField)
        } else if let Some(&entry_size) = header.table.get(&record.id) {
            (entry_size, OverrideResolutionSource::Ds64TableEntry)
        } else {
            return Err(Ds64SpecError::MissingTableOverride(record.id.as_str()));
        }
    } else if magic.is_extended_64()
        && let Some(header) = ds64
        && let Some(&entry_size) = header.table.get(&record.id)
    {
        (entry_size, OverrideResolutionSource::Ds64TableEntry)
    } else {
        (
            u64::from(record.header_size_field),
            OverrideResolutionSource::Header32,
        )
    };
    let padding_byte = resolved_size & 1;
    Ok(ResolvedChunkSize {
        id: record.id,
        resolved_size,
        source,
        padding_byte,
    })
}

pub fn assess_downgrade(
    snapshot: &ContainerSnapshot,
    policy: DowngradePolicy,
) -> DowngradeAssessment {
    let mut reasons = Vec::new();
    if !snapshot.magic.is_extended_64() {
        return DowngradeAssessment {
            target_magic: ContainerMagic::Riff,
            action: DowngradeAction::NoChange,
            safe_to_downgrade: false,
            reasons: vec!["当前容器已是标准 RIFF 格式，无需降级".to_owned()],
        };
    }
    if matches!(policy, DowngradePolicy::PreserveExtended) {
        return DowngradeAssessment {
            target_magic: snapshot.magic,
            action: DowngradeAction::NoChange,
            safe_to_downgrade: false,
            reasons: vec!["策略配置为保留 RF64/BW64 扩展容器".to_owned()],
        };
    }
    let Some(ds64) = snapshot.ds64.as_ref() else {
        return DowngradeAssessment {
            target_magic: snapshot.magic,
            action: DowngradeAction::NoChange,
            safe_to_downgrade: false,
            reasons: vec!["缺少 ds64 扩展头，无法安全评估降级".to_owned()],
        };
    };
    if ds64.riff_size > SAFE_RIFF_MAX_SIZE {
        reasons.push(format!(
            "容器总长度 {} 字节超出 RIFF 32 位安全上限 {}",
            ds64.riff_size, SAFE_RIFF_MAX_SIZE
        ));
    }
    if ds64.data_size > SAFE_RIFF_MAX_SIZE {
        reasons.push(format!(
            "data 块长度 {} 字节超出 RIFF 32 位安全上限 {}",
            ds64.data_size, SAFE_RIFF_MAX_SIZE
        ));
    }
    for (id, &size) in &ds64.table {
        if size > SAFE_RIFF_MAX_SIZE {
            reasons.push(format!(
                "子块 {} 长度 {} 字节超出 RIFF 32 位安全上限 {}",
                id, size, SAFE_RIFF_MAX_SIZE
            ));
        }
    }
    if matches!(policy, DowngradePolicy::StrictRejectDowngrade) && !ds64.table.is_empty() {
        reasons.push("严格策略禁止降级包含非空 ds64 块表的容器".to_owned());
    }
    if !reasons.is_empty() {
        return DowngradeAssessment {
            target_magic: snapshot.magic,
            action: DowngradeAction::NoChange,
            safe_to_downgrade: false,
            reasons,
        };
    }
    let new_riff_size = match u32::try_from(ds64.riff_size) {
        Ok(v) => v,
        Err(_) => {
            return DowngradeAssessment {
                target_magic: snapshot.magic,
                action: DowngradeAction::NoChange,
                safe_to_downgrade: false,
                reasons: vec!["容器长度无法安全收窄为 u32".to_owned()],
            };
        }
    };
    let ds64_payload_len = DS64_FIXED_HEADER_BYTES + ds64.table.len() * DS64_TABLE_ENTRY_BYTES;
    let junk_payload_bytes = u32::try_from(ds64_payload_len).unwrap_or(0);
    let action = if junk_payload_bytes > 0 {
        DowngradeAction::ConvertToRiffReplaceDs64WithJunk {
            new_riff_size,
            junk_payload_bytes,
        }
    } else {
        DowngradeAction::ConvertToRiffStripDs64 { new_riff_size }
    };
    DowngradeAssessment {
        target_magic: ContainerMagic::Riff,
        action,
        safe_to_downgrade: true,
        reasons: vec!["所有长度字段与块表项均在 32 位 RIFF 安全区间内".to_owned()],
    }
}

pub fn validate_and_resolve(
    snapshot: &ContainerSnapshot,
    policy: DowngradePolicy,
) -> Result<ValidationReport, Ds64SpecError> {
    let mut issues = Vec::new();
    let effective_riff_size = if snapshot.magic.is_extended_64() {
        let ds64 = snapshot
            .ds64
            .as_ref()
            .ok_or(Ds64SpecError::MissingDs64Chunk)?;
        ds64.validate()?;
        let pos = snapshot
            .ds64_position_index
            .ok_or(Ds64SpecError::MissingDs64Chunk)?;
        if pos != 0 {
            return Err(Ds64SpecError::Ds64NotFirstChunk(pos));
        }
        if snapshot.outer_header_size == SENTINEL_U32 {
            ds64.riff_size
        } else {
            if u64::from(snapshot.outer_header_size) != ds64.riff_size {
                issues.push(ValidationIssue {
                    code: "DS64_OUTER_SIZE_DIVERGENCE",
                    severity: ValidationSeverity::Warning,
                    chunk_id: None,
                    message: format!(
                        "容器头 32 位长度 {} 与 ds64.riff_size {} 不一致，已采用 ds64 覆写值",
                        snapshot.outer_header_size, ds64.riff_size
                    ),
                });
            }
            ds64.riff_size
        }
    } else {
        if snapshot.outer_header_size == SENTINEL_U32 {
            return Err(Ds64SpecError::MissingDs64Chunk);
        }
        if snapshot.ds64.is_some() {
            issues.push(ValidationIssue {
                code: "RIFF_CONTAINS_UNUSED_DS64",
                severity: ValidationSeverity::Warning,
                chunk_id: None,
                message: "标准 RIFF 容器包含多余的 ds64 块，建议降级清理或改为 JUNK 填充"
                    .to_owned(),
            });
        }
        u64::from(snapshot.outer_header_size)
    };
    let expected_file_size = effective_riff_size
        .checked_add(CHUNK_HEADER_BYTES)
        .ok_or_else(|| Ds64SpecError::IntegerOverflow("文件物理总大小校验计算".to_owned()))?;
    if snapshot.file_size_bytes != expected_file_size {
        return Err(Ds64SpecError::ContainerSizeMismatch {
            expected: expected_file_size,
            actual: snapshot.file_size_bytes,
        });
    }
    let mut resolved_chunks = Vec::with_capacity(snapshot.chunks.len());
    let mut seen_table_keys = BTreeSet::new();
    let mut effective_data_size = 0u64;
    for record in &snapshot.chunks {
        let resolved = resolve_chunk_size(snapshot.magic, record, snapshot.ds64.as_ref())?;
        if resolved.resolved_size != record.physical_size {
            return Err(Ds64SpecError::ChunkSizeMismatch {
                chunk: record.id.as_str(),
                expected: resolved.resolved_size,
                actual: record.physical_size,
            });
        }
        if resolved.source == OverrideResolutionSource::Ds64TableEntry {
            seen_table_keys.insert(record.id);
            if record.header_size_field != SENTINEL_U32 {
                issues.push(ValidationIssue {
                    code: "DS64_TABLE_REDUNDANT_OVERRIDE",
                    severity: ValidationSeverity::Warning,
                    chunk_id: Some(record.id),
                    message: format!(
                        "子块 {} 头部长度 {} 未设为 0xFFFFFFFF，但仍命中 ds64 块表覆写 {}",
                        record.id, record.header_size_field, resolved.resolved_size
                    ),
                });
            }
        }
        if record.id.is_data_chunk() {
            effective_data_size = resolved.resolved_size;
        }
        resolved_chunks.push(resolved);
    }
    if let Some(ds64) = snapshot.ds64.as_ref() {
        for &table_key in ds64.table.keys() {
            if !seen_table_keys.contains(&table_key) {
                issues.push(ValidationIssue {
                    code: "DS64_ORPHAN_TABLE_ENTRY",
                    severity: ValidationSeverity::Warning,
                    chunk_id: Some(table_key),
                    message: format!(
                        "ds64 块表存在未在容器子块列表中出现的孤立条目：{}",
                        table_key
                    ),
                });
            }
        }
    }
    let is_valid = !issues
        .iter()
        .any(|issue| issue.severity == ValidationSeverity::Error);
    let downgrade_assessment = assess_downgrade(snapshot, policy);
    Ok(ValidationReport {
        magic: snapshot.magic,
        effective_riff_size,
        effective_data_size,
        resolved_chunks,
        issues,
        is_valid,
        downgrade_assessment,
    })
}

pub fn apply_downgrade_transform(
    snapshot: &ContainerSnapshot,
    policy: DowngradePolicy,
) -> Result<ContainerSnapshot, Ds64SpecError> {
    let assessment = assess_downgrade(snapshot, policy);
    if !assessment.safe_to_downgrade {
        let joined = assessment.reasons.join("；");
        return Err(Ds64SpecError::DowngradeBlocked(joined));
    }
    let junk_id = FourCc::from_ascii_str("JUNK")?;
    let mut new_chunks = Vec::with_capacity(snapshot.chunks.len());
    for chunk in &snapshot.chunks {
        if chunk.id.is_ds64_chunk() {
            match assessment.action {
                DowngradeAction::ConvertToRiffReplaceDs64WithJunk {
                    junk_payload_bytes, ..
                } => {
                    new_chunks.push(ChunkRecord {
                        id: junk_id,
                        header_size_field: junk_payload_bytes,
                        physical_size: u64::from(junk_payload_bytes),
                    });
                }
                DowngradeAction::ConvertToRiffStripDs64 { .. } => {}
                DowngradeAction::NoChange => {
                    new_chunks.push(chunk.clone());
                }
            }
        } else {
            let new_header_size = if chunk.header_size_field == SENTINEL_U32 {
                u32::try_from(chunk.physical_size).map_err(|_| {
                    Ds64SpecError::IntegerOverflow("子块长度降级转换 u32".to_owned())
                })?
            } else {
                chunk.header_size_field
            };
            new_chunks.push(ChunkRecord {
                id: chunk.id,
                header_size_field: new_header_size,
                physical_size: chunk.physical_size,
            });
        }
    }
    let new_outer_size = match assessment.action {
        DowngradeAction::ConvertToRiffReplaceDs64WithJunk { new_riff_size, .. }
        | DowngradeAction::ConvertToRiffStripDs64 { new_riff_size } => new_riff_size,
        DowngradeAction::NoChange => snapshot.outer_header_size,
    };
    Ok(ContainerSnapshot {
        magic: ContainerMagic::Riff,
        outer_header_size: new_outer_size,
        file_size_bytes: snapshot.file_size_bytes,
        ds64_position_index: None,
        ds64: None,
        chunks: new_chunks,
    })
}

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ByteOrder {
    LittleEndian,
    BigEndian,
}

impl ByteOrder {
    pub fn read_u32(self, bytes: [u8; 4]) -> u32 {
        match self {
            ByteOrder::LittleEndian => u32::from_le_bytes(bytes),
            ByteOrder::BigEndian => u32::from_be_bytes(bytes),
        }
    }

    pub fn write_u32(self, value: u32) -> [u8; 4] {
        match self {
            ByteOrder::LittleEndian => value.to_le_bytes(),
            ByteOrder::BigEndian => value.to_be_bytes(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FourCc([u8; 4]);

impl FourCc {
    pub fn from_bytes(bytes: [u8; 4]) -> Result<Self, CprSpecError> {
        for byte in bytes {
            if !(0x20..=0x7E).contains(&byte) {
                return Err(CprSpecError::InvalidFourCc { bytes });
            }
        }
        Ok(Self(bytes))
    }

    pub fn from_ascii(text: &str) -> Result<Self, CprSpecError> {
        let raw = text.as_bytes();
        if raw.len() != 4 {
            let mut bytes = [0u8; 4];
            for (idx, item) in raw.iter().take(4).enumerate() {
                bytes[idx] = *item;
            }
            return Err(CprSpecError::InvalidFourCc { bytes });
        }
        Self::from_bytes([raw[0], raw[1], raw[2], raw[3]])
    }

    pub fn as_bytes(self) -> [u8; 4] {
        self.0
    }

    pub fn as_str(&self) -> Result<&str, CprSpecError> {
        std::str::from_utf8(&self.0).map_err(|_| CprSpecError::InvalidFourCc { bytes: self.0 })
    }
}

impl fmt::Display for FourCc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.as_str() {
            Ok(text) => f.write_str(text),
            Err(_) => write!(
                f,
                "\\x{:02X}\\x{:02X}\\x{:02X}\\x{:02X}",
                self.0[0], self.0[1], self.0[2], self.0[3]
            ),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CprChunkKind {
    RootRiff,
    FormType,
    ListContainer,
    ProjectHeader,
    TrackTable,
    TempoMap,
    MarkerList,
    AudioPool,
    MidiEventStream,
    AutomationCurve,
    PluginState,
    InfoMetadata,
    Custom(FourCc),
}

impl CprChunkKind {
    pub fn label(&self) -> String {
        match self {
            CprChunkKind::RootRiff => "RIFF 根容器".to_string(),
            CprChunkKind::FormType => "工程表单类型".to_string(),
            CprChunkKind::ListContainer => "LIST 子容器".to_string(),
            CprChunkKind::ProjectHeader => "工程头信息".to_string(),
            CprChunkKind::TrackTable => "轨道表".to_string(),
            CprChunkKind::TempoMap => "速度映射".to_string(),
            CprChunkKind::MarkerList => "标记列表".to_string(),
            CprChunkKind::AudioPool => "音频素材池".to_string(),
            CprChunkKind::MidiEventStream => "MIDI 事件流".to_string(),
            CprChunkKind::AutomationCurve => "自动化曲线".to_string(),
            CprChunkKind::PluginState => "插件状态".to_string(),
            CprChunkKind::InfoMetadata => "INFO 元数据".to_string(),
            CprChunkKind::Custom(id) => format!("自定义块({id})"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CprChunkHeader {
    pub id: FourCc,
    pub payload_size: u32,
    pub offset: u64,
    pub padded_size: u64,
    pub byte_order: ByteOrder,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CprChunkMeta {
    pub header: CprChunkHeader,
    pub kind: CprChunkKind,
    pub depth: u8,
    pub form_type: Option<FourCc>,
    pub parent_offset: Option<u64>,
    pub attributes: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CprValidationPolicy {
    pub max_file_size: u64,
    pub max_chunk_size: u32,
    pub max_depth: u8,
    pub max_chunk_count: usize,
    pub require_even_padding: bool,
    pub reject_nonzero_padding: bool,
    pub allowed_form_types: BTreeSet<FourCc>,
    pub required_chunks: BTreeSet<CprChunkKind>,
    pub unique_chunks: BTreeSet<CprChunkKind>,
}

impl Default for CprValidationPolicy {
    fn default() -> Self {
        let mut allowed_form_types = BTreeSet::new();
        if let Ok(cub2) = FourCc::from_bytes(*b"Cub2") {
            allowed_form_types.insert(cub2);
        }
        if let Ok(cpr1) = FourCc::from_bytes(*b"CPR1") {
            allowed_form_types.insert(cpr1);
        }
        if let Ok(cub3) = FourCc::from_bytes(*b"CUB3") {
            allowed_form_types.insert(cub3);
        }

        let mut unique_chunks = BTreeSet::new();
        unique_chunks.insert(CprChunkKind::ProjectHeader);
        unique_chunks.insert(CprChunkKind::TempoMap);
        unique_chunks.insert(CprChunkKind::AudioPool);

        Self {
            max_file_size: 256 * 1024 * 1024,
            max_chunk_size: 64 * 1024 * 1024,
            max_depth: 8,
            max_chunk_count: 16_384,
            require_even_padding: true,
            reject_nonzero_padding: true,
            allowed_form_types,
            required_chunks: BTreeSet::new(),
            unique_chunks,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CprSpecError {
    BufferTooShort {
        expected: usize,
        actual: usize,
    },
    InvalidMagic {
        found: [u8; 4],
    },
    InvalidFourCc {
        bytes: [u8; 4],
    },
    UnsupportedFormType {
        form_type: String,
    },
    ChunkSizeOverflow {
        offset: u64,
        declared: u32,
    },
    ChunkExceedsBounds {
        id: String,
        offset: u64,
        end: u64,
        limit: u64,
    },
    ChunkSizeLimitExceeded {
        id: String,
        size: u32,
        max_size: u32,
    },
    DepthLimitExceeded {
        id: String,
        depth: u8,
        max_depth: u8,
    },
    ChunkCountLimitExceeded {
        count: usize,
        max_count: usize,
    },
    MissingPaddingByte {
        id: String,
        offset: u64,
    },
    NonZeroPaddingByte {
        id: String,
        offset: u64,
        value: u8,
    },
    FileSizeLimitExceeded {
        size: u64,
        max_size: u64,
    },
    MissingRequiredChunk {
        kind: String,
    },
    DuplicateUniqueChunk {
        kind: String,
        offset: u64,
    },
    InvalidHeaderPayload {
        id: String,
        reason: String,
    },
}

impl fmt::Display for CprSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CprSpecError::BufferTooShort { expected, actual } => {
                write!(
                    f,
                    "缓冲区长度不足：需要 {expected} 字节，实际 {actual} 字节"
                )
            }
            CprSpecError::InvalidMagic { found } => {
                write!(
                    f,
                    "无效的容器魔数：[{:02X}, {:02X}, {:02X}, {:02X}]，仅支持 RIFF 或 RIFX",
                    found[0], found[1], found[2], found[3]
                )
            }
            CprSpecError::InvalidFourCc { bytes } => {
                write!(
                    f,
                    "非法的 FourCC 标识符：[{:02X}, {:02X}, {:02X}, {:02X}]",
                    bytes[0], bytes[1], bytes[2], bytes[3]
                )
            }
            CprSpecError::UnsupportedFormType { form_type } => {
                write!(f, "不支持的工程表单类型：{form_type}")
            }
            CprSpecError::ChunkSizeOverflow { offset, declared } => {
                write!(
                    f,
                    "偏移 {offset} 处块长度计算溢出：声明大小 {declared} 字节"
                )
            }
            CprSpecError::ChunkExceedsBounds {
                id,
                offset,
                end,
                limit,
            } => {
                write!(
                    f,
                    "块 {id}（偏移 {offset}）越界：结束位置 {end} 超过边界 {limit}"
                )
            }
            CprSpecError::ChunkSizeLimitExceeded { id, size, max_size } => {
                write!(f, "块 {id} 大小超限：{size} 字节超过上限 {max_size} 字节")
            }
            CprSpecError::DepthLimitExceeded {
                id,
                depth,
                max_depth,
            } => {
                write!(f, "块 {id} 嵌套深度超限：当前 {depth}，上限 {max_depth}")
            }
            CprSpecError::ChunkCountLimitExceeded { count, max_count } => {
                write!(f, "块数量超限：当前 {count}，上限 {max_count}")
            }
            CprSpecError::MissingPaddingByte { id, offset } => {
                write!(f, "块 {id}（偏移 {offset}）缺少偶数字节对齐填充字节")
            }
            CprSpecError::NonZeroPaddingByte { id, offset, value } => {
                write!(f, "块 {id}（偏移 {offset}）的填充字节非零：0x{value:02X}")
            }
            CprSpecError::FileSizeLimitExceeded { size, max_size } => {
                write!(f, "文件总大小超限：{size} 字节超过上限 {max_size} 字节")
            }
            CprSpecError::MissingRequiredChunk { kind } => {
                write!(f, "缺少必需的数据块：{kind}")
            }
            CprSpecError::DuplicateUniqueChunk { kind, offset } => {
                write!(f, "唯一数据块重复出现：{kind}（偏移 {offset}）")
            }
            CprSpecError::InvalidHeaderPayload { id, reason } => {
                write!(f, "块 {id} 头部负载非法：{reason}")
            }
        }
    }
}

impl Error for CprSpecError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CprInspectionReport {
    pub byte_order: ByteOrder,
    pub form_type: FourCc,
    pub declared_root_size: u32,
    pub total_bytes: u64,
    pub chunks: Vec<CprChunkMeta>,
    pub kind_counts: BTreeMap<CprChunkKind, usize>,
    pub unknown_fourccs: BTreeSet<FourCc>,
    pub warnings: Vec<String>,
}

pub struct CprRegistry {
    mapping: BTreeMap<FourCc, CprChunkKind>,
}

impl Default for CprRegistry {
    fn default() -> Self {
        let mut mapping = BTreeMap::new();
        let pairs: [([u8; 4], CprChunkKind); 9] = [
            (*b"LIST", CprChunkKind::ListContainer),
            (*b"HDR ", CprChunkKind::ProjectHeader),
            (*b"TRKS", CprChunkKind::TrackTable),
            (*b"TMPO", CprChunkKind::TempoMap),
            (*b"MRKS", CprChunkKind::MarkerList),
            (*b"POOL", CprChunkKind::AudioPool),
            (*b"MIDI", CprChunkKind::MidiEventStream),
            (*b"AUTO", CprChunkKind::AutomationCurve),
            (*b"PLUG", CprChunkKind::PluginState),
        ];
        for (raw, kind) in pairs {
            if let Ok(id) = FourCc::from_bytes(raw) {
                mapping.insert(id, kind);
            }
        }
        if let Ok(info) = FourCc::from_bytes(*b"INFO") {
            mapping.insert(info, CprChunkKind::InfoMetadata);
        }
        Self { mapping }
    }
}

impl CprRegistry {
    pub fn classify(&self, id: FourCc) -> CprChunkKind {
        match self.mapping.get(&id) {
            Some(kind) => *kind,
            None => CprChunkKind::Custom(id),
        }
    }

    pub fn register(&mut self, id: FourCc, kind: CprChunkKind) {
        self.mapping.insert(id, kind);
    }

    pub fn is_known(&self, id: FourCc) -> bool {
        self.mapping.contains_key(&id)
    }
}

pub fn classify_chunk(id: FourCc) -> CprChunkKind {
    match &id.0 {
        b"RIFF" | b"RIFX" => CprChunkKind::RootRiff,
        b"LIST" => CprChunkKind::ListContainer,
        b"HDR " => CprChunkKind::ProjectHeader,
        b"TRKS" => CprChunkKind::TrackTable,
        b"TMPO" => CprChunkKind::TempoMap,
        b"MRKS" => CprChunkKind::MarkerList,
        b"POOL" => CprChunkKind::AudioPool,
        b"MIDI" => CprChunkKind::MidiEventStream,
        b"AUTO" => CprChunkKind::AutomationCurve,
        b"PLUG" => CprChunkKind::PluginState,
        b"INFO" => CprChunkKind::InfoMetadata,
        _ => CprChunkKind::Custom(id),
    }
}

pub fn parse_chunk_header(
    bytes: &[u8],
    offset: u64,
    byte_order: ByteOrder,
) -> Result<CprChunkHeader, CprSpecError> {
    if bytes.len() < 8 {
        return Err(CprSpecError::BufferTooShort {
            expected: 8,
            actual: bytes.len(),
        });
    }
    let id = FourCc::from_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])?;
    let payload_size = byte_order.read_u32([bytes[4], bytes[5], bytes[6], bytes[7]]);
    let padding = u64::from(payload_size & 1);
    let padded_size =
        u64::from(payload_size)
            .checked_add(padding)
            .ok_or(CprSpecError::ChunkSizeOverflow {
                offset,
                declared: payload_size,
            })?;
    Ok(CprChunkHeader {
        id,
        payload_size,
        offset,
        padded_size,
        byte_order,
    })
}

pub fn validate_container_header(
    bytes: &[u8],
    policy: &CprValidationPolicy,
) -> Result<(ByteOrder, u32, FourCc), CprSpecError> {
    let total_bytes = bytes.len() as u64;
    if total_bytes > policy.max_file_size {
        return Err(CprSpecError::FileSizeLimitExceeded {
            size: total_bytes,
            max_size: policy.max_file_size,
        });
    }
    if bytes.len() < 12 {
        return Err(CprSpecError::BufferTooShort {
            expected: 12,
            actual: bytes.len(),
        });
    }
    let magic = [bytes[0], bytes[1], bytes[2], bytes[3]];
    let byte_order = match &magic {
        b"RIFF" => ByteOrder::LittleEndian,
        b"RIFX" => ByteOrder::BigEndian,
        _ => return Err(CprSpecError::InvalidMagic { found: magic }),
    };
    let declared_size = byte_order.read_u32([bytes[4], bytes[5], bytes[6], bytes[7]]);
    if declared_size < 4 {
        return Err(CprSpecError::InvalidHeaderPayload {
            id: String::from_utf8_lossy(&magic).to_string(),
            reason: format!("容器声明大小 {declared_size} 小于表单类型所需的 4 字节"),
        });
    }
    let expected_end =
        8u64.checked_add(u64::from(declared_size))
            .ok_or(CprSpecError::ChunkSizeOverflow {
                offset: 0,
                declared: declared_size,
            })?;
    if expected_end > total_bytes {
        return Err(CprSpecError::ChunkExceedsBounds {
            id: String::from_utf8_lossy(&magic).to_string(),
            offset: 0,
            end: expected_end,
            limit: total_bytes,
        });
    }
    let form_type = FourCc::from_bytes([bytes[8], bytes[9], bytes[10], bytes[11]])?;
    if !policy.allowed_form_types.is_empty() && !policy.allowed_form_types.contains(&form_type) {
        return Err(CprSpecError::UnsupportedFormType {
            form_type: form_type.to_string(),
        });
    }
    Ok((byte_order, declared_size, form_type))
}

fn scan_range(
    bytes: &[u8],
    range_start: usize,
    range_end: usize,
    depth: u8,
    parent_offset: Option<u64>,
    byte_order: ByteOrder,
    policy: &CprValidationPolicy,
    registry: &CprRegistry,
    report: &mut CprInspectionReport,
) -> Result<(), CprSpecError> {
    let mut cursor = range_start;
    while cursor < range_end {
        let remaining = range_end - cursor;
        if remaining < 8 {
            return Err(CprSpecError::BufferTooShort {
                expected: 8,
                actual: remaining,
            });
        }
        let header = parse_chunk_header(&bytes[cursor..cursor + 8], cursor as u64, byte_order)?;
        if header.payload_size > policy.max_chunk_size {
            return Err(CprSpecError::ChunkSizeLimitExceeded {
                id: header.id.to_string(),
                size: header.payload_size,
                max_size: policy.max_chunk_size,
            });
        }
        if depth > policy.max_depth {
            return Err(CprSpecError::DepthLimitExceeded {
                id: header.id.to_string(),
                depth,
                max_depth: policy.max_depth,
            });
        }
        let next_count = report.chunks.len() + 1;
        if next_count > policy.max_chunk_count {
            return Err(CprSpecError::ChunkCountLimitExceeded {
                count: next_count,
                max_count: policy.max_chunk_count,
            });
        }

        let payload_start = cursor + 8;
        let payload_end = payload_start
            .checked_add(header.payload_size as usize)
            .ok_or(CprSpecError::ChunkSizeOverflow {
                offset: header.offset,
                declared: header.payload_size,
            })?;
        if payload_end > range_end {
            return Err(CprSpecError::ChunkExceedsBounds {
                id: header.id.to_string(),
                offset: header.offset,
                end: payload_end as u64,
                limit: range_end as u64,
            });
        }

        let is_odd = (header.payload_size & 1) == 1;
        let padded_end = if is_odd {
            if payload_end >= range_end {
                if policy.require_even_padding {
                    return Err(CprSpecError::MissingPaddingByte {
                        id: header.id.to_string(),
                        offset: payload_end as u64,
                    });
                }
                report.warnings.push(format!(
                    "块 {}（偏移 {}）末尾缺少对齐字节",
                    header.id, header.offset
                ));
                payload_end
            } else {
                let pad_val = bytes[payload_end];
                if policy.reject_nonzero_padding && pad_val != 0 {
                    return Err(CprSpecError::NonZeroPaddingByte {
                        id: header.id.to_string(),
                        offset: payload_end as u64,
                        value: pad_val,
                    });
                }
                payload_end + 1
            }
        } else {
            payload_end
        };

        let kind = registry.classify(header.id);
        let mut form_type = None;
        let mut attributes = BTreeMap::new();
        attributes.insert("byte_order".to_string(), format!("{byte_order:?}"));
        attributes.insert("payload_size".to_string(), header.payload_size.to_string());
        if is_odd {
            attributes.insert("padded".to_string(), "true".to_string());
        }

        if kind == CprChunkKind::ListContainer {
            if header.payload_size < 4 {
                return Err(CprSpecError::InvalidHeaderPayload {
                    id: header.id.to_string(),
                    reason: "LIST 容器负载长度小于 4 字节，无法读取子表单类型".to_string(),
                });
            }
            let sub_form = FourCc::from_bytes([
                bytes[payload_start],
                bytes[payload_start + 1],
                bytes[payload_start + 2],
                bytes[payload_start + 3],
            ])?;
            form_type = Some(sub_form);
            attributes.insert("list_form".to_string(), sub_form.to_string());
        }

        let current_count = report.kind_counts.entry(kind).or_insert(0);
        *current_count += 1;
        if policy.unique_chunks.contains(&kind) && *current_count > 1 {
            return Err(CprSpecError::DuplicateUniqueChunk {
                kind: kind.label(),
                offset: header.offset,
            });
        }
        if !registry.is_known(header.id) {
            report.unknown_fourccs.insert(header.id);
        }

        let current_offset = header.offset;
        report.chunks.push(CprChunkMeta {
            header,
            kind,
            depth,
            form_type,
            parent_offset,
            attributes,
        });

        if kind == CprChunkKind::ListContainer {
            let next_depth = depth
                .checked_add(1)
                .ok_or(CprSpecError::DepthLimitExceeded {
                    id: "LIST".to_string(),
                    depth: u8::MAX,
                    max_depth: policy.max_depth,
                })?;
            scan_range(
                bytes,
                payload_start + 4,
                payload_end,
                next_depth,
                Some(current_offset),
                byte_order,
                policy,
                registry,
                report,
            )?;
        }

        cursor = padded_end;
    }
    Ok(())
}

pub fn validate_report_summary(
    report: &CprInspectionReport,
    policy: &CprValidationPolicy,
) -> Result<(), CprSpecError> {
    for required in &policy.required_chunks {
        let count = report.kind_counts.get(required).copied().unwrap_or(0);
        if count == 0 {
            return Err(CprSpecError::MissingRequiredChunk {
                kind: required.label(),
            });
        }
    }
    Ok(())
}

pub fn inspect_cpr_bytes(
    bytes: &[u8],
    policy: &CprValidationPolicy,
) -> Result<CprInspectionReport, CprSpecError> {
    let (byte_order, declared_root_size, form_type) = validate_container_header(bytes, policy)?;
    let container_end = 8 + declared_root_size as usize;
    let registry = CprRegistry::default();
    let mut report = CprInspectionReport {
        byte_order,
        form_type,
        declared_root_size,
        total_bytes: bytes.len() as u64,
        chunks: Vec::new(),
        kind_counts: BTreeMap::new(),
        unknown_fourccs: BTreeSet::new(),
        warnings: Vec::new(),
    };
    scan_range(
        bytes,
        12,
        container_end,
        1,
        Some(0),
        byte_order,
        policy,
        &registry,
        &mut report,
    )?;
    if container_end < bytes.len() {
        report.warnings.push(format!(
            "容器末尾存在 {} 字节未归属尾部数据",
            bytes.len() - container_end
        ));
    }
    validate_report_summary(&report, policy)?;
    Ok(report)
}

pub fn build_minimal_cpr(
    byte_order: ByteOrder,
    form_type: FourCc,
    chunks: &[(FourCc, &[u8])],
) -> Vec<u8> {
    let mut body = Vec::new();
    body.extend_from_slice(&form_type.as_bytes());
    for (id, payload) in chunks {
        body.extend_from_slice(&id.as_bytes());
        body.extend_from_slice(&byte_order.write_u32(payload.len() as u32));
        body.extend_from_slice(payload);
        if (payload.len() & 1) == 1 {
            body.push(0);
        }
    }
    let mut out = Vec::with_capacity(8 + body.len());
    match byte_order {
        ByteOrder::LittleEndian => out.extend_from_slice(b"RIFF"),
        ByteOrder::BigEndian => out.extend_from_slice(b"RIFX"),
    }
    out.extend_from_slice(&byte_order.write_u32(body.len() as u32));
    out.extend_from_slice(&body);
    out
}

#[cfg(test)]
mod tests;

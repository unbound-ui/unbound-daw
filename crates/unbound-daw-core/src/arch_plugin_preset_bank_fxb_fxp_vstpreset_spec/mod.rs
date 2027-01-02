use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAGIC_CCNK: [u8; 4] = *b"CcnK";
const MAGIC_FXCK: [u8; 4] = *b"FxCk";
const MAGIC_FPCH: [u8; 4] = *b"FPCh";
const MAGIC_FXBK: [u8; 4] = *b"FxBk";
const MAGIC_FBCH: [u8; 4] = *b"FBCh";
const MAGIC_VST3: [u8; 4] = *b"VST3";
const MAGIC_LIST: [u8; 4] = *b"List";
const CHUNK_ID_COMP: [u8; 4] = *b"Comp";
const CHUNK_ID_CONT: [u8; 4] = *b"Cont";
const CHUNK_ID_INFO: [u8; 4] = *b"Info";

const FXP_HEADER_BYTES: usize = 56;
const FXB_HEADER_BYTES: usize = 156;
const VSTPRESET_HEADER_BYTES: usize = 48;
const VSTPRESET_ENTRY_BYTES: usize = 20;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PresetSpecError {
    EmptyPayload,
    UnexpectedEof {
        context: String,
        expected: usize,
        actual: usize,
    },
    InvalidMagic {
        expected: String,
        actual: String,
    },
    UnsupportedSubMagic {
        magic: String,
    },
    UnsupportedContainerVersion {
        format: String,
        version: u32,
    },
    ByteSizeMismatch {
        declared: u32,
        actual: usize,
    },
    ChunkBudgetExceeded {
        size: usize,
        limit: usize,
    },
    ProgramCountExceeded {
        count: usize,
        limit: usize,
    },
    ParameterCountExceeded {
        count: usize,
        limit: usize,
    },
    InvalidFloatParameter {
        index: usize,
        bits: u32,
    },
    InvalidClassId {
        value: String,
    },
    InvalidChunkListOffset {
        offset: u64,
        total_len: usize,
    },
    ChunkOutOfBounds {
        chunk_id: String,
        offset: u64,
        size: u64,
        limit: u64,
    },
    OverlappingChunks {
        first_id: String,
        second_id: String,
        first_end: u64,
        second_start: u64,
    },
    DuplicateChunkId {
        chunk_id: String,
    },
    MissingRequiredChunk {
        chunk_id: String,
    },
    InvalidXmlMetadata {
        detail: String,
    },
    InvalidConfig {
        field: String,
        detail: String,
    },
    FactoryPresetReadOnly {
        uid: u64,
        name: String,
    },
    PresetConflictRejected {
        logical_key: String,
        existing_uid: u64,
    },
    PresetNotFound {
        uid: u64,
    },
    CollectionNotFound {
        collection_id: String,
    },
    DuplicateCollectionId {
        collection_id: String,
    },
    InvalidRating {
        rating: u8,
    },
    InvalidPluginIdentity {
        detail: String,
    },
    ShadowOriginMissing {
        user_uid: u64,
    },
    IndexIntegrityViolation {
        detail: String,
    },
}

impl fmt::Display for PresetSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyPayload => write!(f, "音色容器字节载荷为空，无法执行解析"),
            Self::UnexpectedEof {
                context,
                expected,
                actual,
            } => write!(
                f,
                "解析{}时字节长度不足：至少需要 {} 字节，实际仅剩 {} 字节",
                context, expected, actual
            ),
            Self::InvalidMagic { expected, actual } => write!(
                f,
                "容器魔数校验失败：期望 {}，实际读取到 {}",
                expected, actual
            ),
            Self::UnsupportedSubMagic { magic } => {
                write!(f, "不支持的插件音色子块魔数类型：{}", magic)
            }
            Self::UnsupportedContainerVersion { format, version } => {
                write!(f, "{} 容器版本 {} 不在受支持的规范范围内", format, version)
            }
            Self::ByteSizeMismatch { declared, actual } => write!(
                f,
                "容器头部声明载荷长度与实际数据不匹配：声明 {} 字节，实际 {} 字节",
                declared, actual
            ),
            Self::ChunkBudgetExceeded { size, limit } => write!(
                f,
                "数据块体积 {} 字节超出安全解析预算上限 {} 字节",
                size, limit
            ),
            Self::ProgramCountExceeded { count, limit } => {
                write!(f, "音色库包含 {} 个程序，超出单库上限 {}", count, limit)
            }
            Self::ParameterCountExceeded { count, limit } => {
                write!(f, "单音色包含 {} 个参数，超出参数数量上限 {}", count, limit)
            }
            Self::InvalidFloatParameter { index, bits } => write!(
                f,
                "第 {} 号浮点参数包含非法非有限值（原始位模式 0x{:08X}）",
                index, bits
            ),
            Self::InvalidClassId { value } => {
                write!(
                    f,
                    "VSTPreset 类标识符格式无效（需 32 位十六进制）：{}",
                    value
                )
            }
            Self::InvalidChunkListOffset { offset, total_len } => write!(
                f,
                "VSTPreset 块表偏移 {} 越界或指向头部区（文件总长 {} 字节）",
                offset, total_len
            ),
            Self::ChunkOutOfBounds {
                chunk_id,
                offset,
                size,
                limit,
            } => write!(
                f,
                "VSTPreset 数据块 {} 范围 [{}..{}] 超出有效载荷边界 {}",
                chunk_id,
                offset,
                offset.saturating_add(*size),
                limit
            ),
            Self::OverlappingChunks {
                first_id,
                second_id,
                first_end,
                second_start,
            } => write!(
                f,
                "VSTPreset 数据块区间重叠：块 {} 结束于 {}，而块 {} 起始于 {}",
                first_id, first_end, second_id, second_start
            ),
            Self::DuplicateChunkId { chunk_id } => {
                write!(f, "VSTPreset 块表中出现重复的数据块标识：{}", chunk_id)
            }
            Self::MissingRequiredChunk { chunk_id } => {
                write!(f, "VSTPreset 容器缺少必需的核心数据块：{}", chunk_id)
            }
            Self::InvalidXmlMetadata { detail } => {
                write!(f, "VSTPreset 元数据块 XML 解析失败：{}", detail)
            }
            Self::InvalidConfig { field, detail } => {
                write!(f, "规范配置字段 {} 校验失败：{}", field, detail)
            }
            Self::FactoryPresetReadOnly { uid, name } => write!(
                f,
                "工厂只读音色（编号 {}，名称“{}”）禁止直接覆写，请使用用户覆盖副本策略",
                uid, name
            ),
            Self::PresetConflictRejected {
                logical_key,
                existing_uid,
            } => write!(
                f,
                "音色逻辑键“{}”与既有音色编号 {} 发生冲突，当前策略已拒绝写入",
                logical_key, existing_uid
            ),
            Self::PresetNotFound { uid } => write!(f, "未找到编号为 {} 的音色索引记录", uid),
            Self::CollectionNotFound { collection_id } => {
                write!(f, "未找到标识为“{}”的收藏夹分组", collection_id)
            }
            Self::DuplicateCollectionId { collection_id } => {
                write!(f, "收藏夹分组标识“{}”已存在，禁止重复创建", collection_id)
            }
            Self::InvalidRating { rating } => {
                write!(f, "音色星级评分 {} 无效，允许范围为 0 至 5", rating)
            }
            Self::InvalidPluginIdentity { detail } => {
                write!(f, "插件身份标识校验失败：{}", detail)
            }
            Self::ShadowOriginMissing { user_uid } => {
                write!(
                    f,
                    "用户音色编号 {} 未关联任何被遮蔽的工厂原版音色",
                    user_uid
                )
            }
            Self::IndexIntegrityViolation { detail } => {
                write!(f, "音色元数据倒排索引一致性自检失败：{}", detail)
            }
        }
    }
}

impl std::error::Error for PresetSpecError {}

pub fn compute_fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

fn format_fourcc(bytes: [u8; 4]) -> String {
    let mut out = String::with_capacity(4);
    for b in bytes {
        if b.is_ascii_graphic() || b == b' ' {
            out.push(char::from(b));
        } else {
            out.push('?');
        }
    }
    out
}

fn read_be_u32(data: &[u8], offset: usize, context: &str) -> Result<u32, PresetSpecError> {
    let end = offset
        .checked_add(4)
        .ok_or_else(|| PresetSpecError::UnexpectedEof {
            context: context.to_string(),
            expected: 4,
            actual: 0,
        })?;
    if end > data.len() {
        return Err(PresetSpecError::UnexpectedEof {
            context: context.to_string(),
            expected: 4,
            actual: data.len().saturating_sub(offset),
        });
    }
    Ok(u32::from_be_bytes([
        data[offset],
        data[offset + 1],
        data[offset + 2],
        data[offset + 3],
    ]))
}

fn read_le_u32(data: &[u8], offset: usize, context: &str) -> Result<u32, PresetSpecError> {
    let end = offset
        .checked_add(4)
        .ok_or_else(|| PresetSpecError::UnexpectedEof {
            context: context.to_string(),
            expected: 4,
            actual: 0,
        })?;
    if end > data.len() {
        return Err(PresetSpecError::UnexpectedEof {
            context: context.to_string(),
            expected: 4,
            actual: data.len().saturating_sub(offset),
        });
    }
    Ok(u32::from_le_bytes([
        data[offset],
        data[offset + 1],
        data[offset + 2],
        data[offset + 3],
    ]))
}

fn read_le_u64(data: &[u8], offset: usize, context: &str) -> Result<u64, PresetSpecError> {
    let end = offset
        .checked_add(8)
        .ok_or_else(|| PresetSpecError::UnexpectedEof {
            context: context.to_string(),
            expected: 8,
            actual: 0,
        })?;
    if end > data.len() {
        return Err(PresetSpecError::UnexpectedEof {
            context: context.to_string(),
            expected: 8,
            actual: data.len().saturating_sub(offset),
        });
    }
    Ok(u64::from_le_bytes([
        data[offset],
        data[offset + 1],
        data[offset + 2],
        data[offset + 3],
        data[offset + 4],
        data[offset + 5],
        data[offset + 6],
        data[offset + 7],
    ]))
}

fn read_fourcc(data: &[u8], offset: usize, context: &str) -> Result<[u8; 4], PresetSpecError> {
    let end = offset
        .checked_add(4)
        .ok_or_else(|| PresetSpecError::UnexpectedEof {
            context: context.to_string(),
            expected: 4,
            actual: 0,
        })?;
    if end > data.len() {
        return Err(PresetSpecError::UnexpectedEof {
            context: context.to_string(),
            expected: 4,
            actual: data.len().saturating_sub(offset),
        });
    }
    Ok([
        data[offset],
        data[offset + 1],
        data[offset + 2],
        data[offset + 3],
    ])
}

fn decode_fixed_cstr(slice: &[u8]) -> String {
    let zero_pos = match slice.iter().position(|b| *b == 0) {
        Some(pos) => pos,
        None => slice.len(),
    };
    String::from_utf8_lossy(&slice[..zero_pos])
        .trim()
        .to_string()
}

fn encode_fixed_cstr(name: &str, len: usize) -> Vec<u8> {
    let mut buf = vec![0u8; len];
    let bytes = name.as_bytes();
    let copy_len = bytes.len().min(len.saturating_sub(1));
    buf[..copy_len].copy_from_slice(&bytes[..copy_len]);
    buf
}

fn normalize_token(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut prev_space = false;
    for ch in input.trim().chars() {
        if ch.is_whitespace() {
            if !prev_space {
                out.push(' ');
                prev_space = true;
            }
        } else {
            for lower in ch.to_lowercase() {
                out.push(lower);
            }
            prev_space = false;
        }
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ContainerFormat {
    FxpRegular,
    FxpOpaqueChunk,
    FxbRegularBank,
    FxbOpaqueChunkBank,
    VstPreset,
}

impl ContainerFormat {
    pub fn file_extension(self) -> &'static str {
        match self {
            Self::FxpRegular | Self::FxpOpaqueChunk => "fxp",
            Self::FxbRegularBank | Self::FxbOpaqueChunkBank => "fxb",
            Self::VstPreset => "vstpreset",
        }
    }

    pub fn is_bank(self) -> bool {
        matches!(self, Self::FxbRegularBank | Self::FxbOpaqueChunkBank)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::FxpRegular => "VST2 参数数组音色（FXP/FxCk）",
            Self::FxpOpaqueChunk => "VST2 不透明块音色（FXP/FPCh）",
            Self::FxbRegularBank => "VST2 常规音色库（FXB/FxBk）",
            Self::FxbOpaqueChunkBank => "VST2 不透明块音色库（FXB/FBCh）",
            Self::VstPreset => "VST3 音色容器（VSTPreset）",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParserPolicy {
    pub max_chunk_bytes: usize,
    pub max_programs_per_bank: usize,
    pub max_params_per_program: usize,
    pub strict_byte_size_check: bool,
    pub reject_non_finite_params: bool,
    pub require_vst3_component_chunk: bool,
    pub max_vst3_chunk_entries: usize,
}

impl Default for ParserPolicy {
    fn default() -> Self {
        Self {
            max_chunk_bytes: 32 * 1024 * 1024,
            max_programs_per_bank: 2048,
            max_params_per_program: 65_536,
            strict_byte_size_check: true,
            reject_non_finite_params: true,
            require_vst3_component_chunk: true,
            max_vst3_chunk_entries: 64,
        }
    }
}

impl ParserPolicy {
    pub fn validate(&self) -> Result<(), PresetSpecError> {
        if self.max_chunk_bytes == 0 {
            return Err(PresetSpecError::InvalidConfig {
                field: "max_chunk_bytes".to_string(),
                detail: "单块体积上限必须大于 0".to_string(),
            });
        }
        if self.max_programs_per_bank == 0 {
            return Err(PresetSpecError::InvalidConfig {
                field: "max_programs_per_bank".to_string(),
                detail: "单库程序数上限必须大于 0".to_string(),
            });
        }
        if self.max_params_per_program == 0 {
            return Err(PresetSpecError::InvalidConfig {
                field: "max_params_per_program".to_string(),
                detail: "单程序参数数上限必须大于 0".to_string(),
            });
        }
        if self.max_vst3_chunk_entries == 0 {
            return Err(PresetSpecError::InvalidConfig {
                field: "max_vst3_chunk_entries".to_string(),
                detail: "VST3 块表条目上限必须大于 0".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum FxpPayload {
    RegularParams(Vec<f32>),
    OpaqueChunk(Vec<u8>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct FxpContainer {
    pub version: u32,
    pub fx_id: [u8; 4],
    pub fx_version: u32,
    pub num_params: u32,
    pub program_name: String,
    pub payload: FxpPayload,
    pub content_hash: u64,
}

impl FxpContainer {
    pub fn format(&self) -> ContainerFormat {
        match self.payload {
            FxpPayload::RegularParams(_) => ContainerFormat::FxpRegular,
            FxpPayload::OpaqueChunk(_) => ContainerFormat::FxpOpaqueChunk,
        }
    }

    pub fn fx_id_str(&self) -> String {
        format_fourcc(self.fx_id)
    }

    pub fn encode(&self) -> Result<Vec<u8>, PresetSpecError> {
        let mut body = Vec::new();
        match &self.payload {
            FxpPayload::RegularParams(params) => {
                body.extend_from_slice(&MAGIC_FXCK);
                body.extend_from_slice(&self.version.to_be_bytes());
                body.extend_from_slice(&self.fx_id);
                body.extend_from_slice(&self.fx_version.to_be_bytes());
                let count = u32::try_from(params.len()).map_err(|_| {
                    PresetSpecError::ParameterCountExceeded {
                        count: params.len(),
                        limit: u32::MAX as usize,
                    }
                })?;
                body.extend_from_slice(&count.to_be_bytes());
                body.extend_from_slice(&encode_fixed_cstr(&self.program_name, 28));
                for (idx, val) in params.iter().enumerate() {
                    if !val.is_finite() {
                        return Err(PresetSpecError::InvalidFloatParameter {
                            index: idx,
                            bits: val.to_bits(),
                        });
                    }
                    body.extend_from_slice(&val.to_be_bytes());
                }
            }
            FxpPayload::OpaqueChunk(chunk) => {
                body.extend_from_slice(&MAGIC_FPCH);
                body.extend_from_slice(&self.version.to_be_bytes());
                body.extend_from_slice(&self.fx_id);
                body.extend_from_slice(&self.fx_version.to_be_bytes());
                body.extend_from_slice(&self.num_params.to_be_bytes());
                body.extend_from_slice(&encode_fixed_cstr(&self.program_name, 28));
                let chunk_len = u32::try_from(chunk.len()).map_err(|_| {
                    PresetSpecError::ChunkBudgetExceeded {
                        size: chunk.len(),
                        limit: u32::MAX as usize,
                    }
                })?;
                body.extend_from_slice(&chunk_len.to_be_bytes());
                body.extend_from_slice(chunk);
            }
        }
        let byte_size =
            u32::try_from(body.len()).map_err(|_| PresetSpecError::ChunkBudgetExceeded {
                size: body.len(),
                limit: u32::MAX as usize,
            })?;
        let mut out = Vec::with_capacity(8 + body.len());
        out.extend_from_slice(&MAGIC_CCNK);
        out.extend_from_slice(&byte_size.to_be_bytes());
        out.extend_from_slice(&body);
        Ok(out)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum FxbPayload {
    RegularPrograms(Vec<FxpContainer>),
    OpaqueBankChunk(Vec<u8>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct FxbContainer {
    pub version: u32,
    pub fx_id: [u8; 4],
    pub fx_version: u32,
    pub num_programs: u32,
    pub current_program: u32,
    pub payload: FxbPayload,
    pub content_hash: u64,
}

impl FxbContainer {
    pub fn format(&self) -> ContainerFormat {
        match self.payload {
            FxbPayload::RegularPrograms(_) => ContainerFormat::FxbRegularBank,
            FxbPayload::OpaqueBankChunk(_) => ContainerFormat::FxbOpaqueChunkBank,
        }
    }

    pub fn fx_id_str(&self) -> String {
        format_fourcc(self.fx_id)
    }

    pub fn encode(&self) -> Result<Vec<u8>, PresetSpecError> {
        let mut body = Vec::new();
        match &self.payload {
            FxbPayload::RegularPrograms(programs) => {
                body.extend_from_slice(&MAGIC_FXBK);
                body.extend_from_slice(&self.version.to_be_bytes());
                body.extend_from_slice(&self.fx_id);
                body.extend_from_slice(&self.fx_version.to_be_bytes());
                let count = u32::try_from(programs.len()).map_err(|_| {
                    PresetSpecError::ProgramCountExceeded {
                        count: programs.len(),
                        limit: u32::MAX as usize,
                    }
                })?;
                body.extend_from_slice(&count.to_be_bytes());
                body.extend_from_slice(&self.current_program.to_be_bytes());
                body.extend_from_slice(&[0u8; 124]);
                for prog in programs {
                    let encoded = prog.encode()?;
                    body.extend_from_slice(&encoded);
                }
            }
            FxbPayload::OpaqueBankChunk(chunk) => {
                body.extend_from_slice(&MAGIC_FBCH);
                body.extend_from_slice(&self.version.to_be_bytes());
                body.extend_from_slice(&self.fx_id);
                body.extend_from_slice(&self.fx_version.to_be_bytes());
                body.extend_from_slice(&self.num_programs.to_be_bytes());
                body.extend_from_slice(&self.current_program.to_be_bytes());
                body.extend_from_slice(&[0u8; 124]);
                let chunk_len = u32::try_from(chunk.len()).map_err(|_| {
                    PresetSpecError::ChunkBudgetExceeded {
                        size: chunk.len(),
                        limit: u32::MAX as usize,
                    }
                })?;
                body.extend_from_slice(&chunk_len.to_be_bytes());
                body.extend_from_slice(chunk);
            }
        }
        let byte_size =
            u32::try_from(body.len()).map_err(|_| PresetSpecError::ChunkBudgetExceeded {
                size: body.len(),
                limit: u32::MAX as usize,
            })?;
        let mut out = Vec::with_capacity(8 + body.len());
        out.extend_from_slice(&MAGIC_CCNK);
        out.extend_from_slice(&byte_size.to_be_bytes());
        out.extend_from_slice(&body);
        Ok(out)
    }
}

pub fn parse_fxp(data: &[u8], policy: &ParserPolicy) -> Result<FxpContainer, PresetSpecError> {
    policy.validate()?;
    let (container, consumed) = parse_fxp_at(data, 0, policy)?;
    if policy.strict_byte_size_check && consumed != data.len() {
        return Err(PresetSpecError::ByteSizeMismatch {
            declared: match u32::try_from(consumed.saturating_sub(8)) {
                Ok(v) => v,
                Err(_) => u32::MAX,
            },
            actual: data.len().saturating_sub(8),
        });
    }
    Ok(container)
}

fn parse_fxp_at(
    data: &[u8],
    base: usize,
    policy: &ParserPolicy,
) -> Result<(FxpContainer, usize), PresetSpecError> {
    if data.is_empty() || base >= data.len() {
        return Err(PresetSpecError::EmptyPayload);
    }
    if data.len().saturating_sub(base) < FXP_HEADER_BYTES {
        return Err(PresetSpecError::UnexpectedEof {
            context: "FXP 容器头部".to_string(),
            expected: FXP_HEADER_BYTES,
            actual: data.len().saturating_sub(base),
        });
    }
    let chunk_magic = read_fourcc(data, base, "FXP 外层魔数")?;
    if chunk_magic != MAGIC_CCNK {
        return Err(PresetSpecError::InvalidMagic {
            expected: "CcnK".to_string(),
            actual: format_fourcc(chunk_magic),
        });
    }
    let byte_size = read_be_u32(data, base + 4, "FXP 载荷字节长度")?;
    let total_needed = 8usize.checked_add(byte_size as usize).ok_or_else(|| {
        PresetSpecError::ChunkBudgetExceeded {
            size: usize::MAX,
            limit: policy.max_chunk_bytes,
        }
    })?;
    if base.saturating_add(total_needed) > data.len() {
        return Err(PresetSpecError::UnexpectedEof {
            context: "FXP 完整容器体".to_string(),
            expected: total_needed,
            actual: data.len().saturating_sub(base),
        });
    }
    let fx_magic = read_fourcc(data, base + 8, "FXP 子块魔数")?;
    let version = read_be_u32(data, base + 12, "FXP 版本号")?;
    if version == 0 || version > 2 {
        return Err(PresetSpecError::UnsupportedContainerVersion {
            format: "FXP".to_string(),
            version,
        });
    }
    let fx_id = read_fourcc(data, base + 16, "FXP 插件标识")?;
    let fx_version = read_be_u32(data, base + 20, "FXP 插件版本")?;
    let num_params = read_be_u32(data, base + 24, "FXP 参数数量")?;
    let program_name = decode_fixed_cstr(&data[base + 28..base + 56]);

    let payload = if fx_magic == MAGIC_FXCK {
        let count = num_params as usize;
        if count > policy.max_params_per_program {
            return Err(PresetSpecError::ParameterCountExceeded {
                count,
                limit: policy.max_params_per_program,
            });
        }
        let param_bytes =
            count
                .checked_mul(4)
                .ok_or_else(|| PresetSpecError::ParameterCountExceeded {
                    count,
                    limit: policy.max_params_per_program,
                })?;
        let end_pos = base + FXP_HEADER_BYTES + param_bytes;
        if end_pos > base + total_needed {
            return Err(PresetSpecError::UnexpectedEof {
                context: "FXP 浮点参数数组".to_string(),
                expected: param_bytes,
                actual: (base + total_needed).saturating_sub(base + FXP_HEADER_BYTES),
            });
        }
        let mut params = Vec::with_capacity(count);
        for idx in 0..count {
            let bits = read_be_u32(data, base + FXP_HEADER_BYTES + idx * 4, "FXP 参数项")?;
            let val = f32::from_bits(bits);
            if !val.is_finite() {
                if policy.reject_non_finite_params {
                    return Err(PresetSpecError::InvalidFloatParameter { index: idx, bits });
                }
                params.push(0.0);
            } else {
                params.push(val);
            }
        }
        FxpPayload::RegularParams(params)
    } else if fx_magic == MAGIC_FPCH {
        let chunk_len = read_be_u32(data, base + FXP_HEADER_BYTES, "FXP 不透明块长度")? as usize;
        if chunk_len > policy.max_chunk_bytes {
            return Err(PresetSpecError::ChunkBudgetExceeded {
                size: chunk_len,
                limit: policy.max_chunk_bytes,
            });
        }
        let chunk_start = base + FXP_HEADER_BYTES + 4;
        let chunk_end = chunk_start.checked_add(chunk_len).ok_or_else(|| {
            PresetSpecError::ChunkBudgetExceeded {
                size: usize::MAX,
                limit: policy.max_chunk_bytes,
            }
        })?;
        if chunk_end > base + total_needed {
            return Err(PresetSpecError::UnexpectedEof {
                context: "FXP 不透明块载荷".to_string(),
                expected: chunk_len,
                actual: (base + total_needed).saturating_sub(chunk_start),
            });
        }
        FxpPayload::OpaqueChunk(data[chunk_start..chunk_end].to_vec())
    } else {
        return Err(PresetSpecError::UnsupportedSubMagic {
            magic: format_fourcc(fx_magic),
        });
    };

    let content_hash = compute_fnv1a_64(&data[base..base + total_needed]);
    Ok((
        FxpContainer {
            version,
            fx_id,
            fx_version,
            num_params,
            program_name,
            payload,
            content_hash,
        },
        total_needed,
    ))
}

pub fn parse_fxb(data: &[u8], policy: &ParserPolicy) -> Result<FxbContainer, PresetSpecError> {
    policy.validate()?;
    if data.is_empty() {
        return Err(PresetSpecError::EmptyPayload);
    }
    if data.len() < FXB_HEADER_BYTES {
        return Err(PresetSpecError::UnexpectedEof {
            context: "FXB 音色库头部".to_string(),
            expected: FXB_HEADER_BYTES,
            actual: data.len(),
        });
    }
    let chunk_magic = read_fourcc(data, 0, "FXB 外层魔数")?;
    if chunk_magic != MAGIC_CCNK {
        return Err(PresetSpecError::InvalidMagic {
            expected: "CcnK".to_string(),
            actual: format_fourcc(chunk_magic),
        });
    }
    let byte_size = read_be_u32(data, 4, "FXB 载荷字节长度")?;
    let total_needed = 8usize.checked_add(byte_size as usize).ok_or_else(|| {
        PresetSpecError::ChunkBudgetExceeded {
            size: usize::MAX,
            limit: policy.max_chunk_bytes,
        }
    })?;
    if total_needed > data.len() {
        return Err(PresetSpecError::UnexpectedEof {
            context: "FXB 完整容器体".to_string(),
            expected: total_needed,
            actual: data.len(),
        });
    }
    if policy.strict_byte_size_check && total_needed != data.len() {
        return Err(PresetSpecError::ByteSizeMismatch {
            declared: byte_size,
            actual: data.len().saturating_sub(8),
        });
    }
    let fx_magic = read_fourcc(data, 8, "FXB 子块魔数")?;
    let version = read_be_u32(data, 12, "FXB 版本号")?;
    if version == 0 || version > 2 {
        return Err(PresetSpecError::UnsupportedContainerVersion {
            format: "FXB".to_string(),
            version,
        });
    }
    let fx_id = read_fourcc(data, 16, "FXB 插件标识")?;
    let fx_version = read_be_u32(data, 20, "FXB 插件版本")?;
    let num_programs = read_be_u32(data, 24, "FXB 程序数量")?;
    let current_program = read_be_u32(data, 28, "FXB 当前程序序号")?;

    let payload = if fx_magic == MAGIC_FXBK {
        let count = num_programs as usize;
        if count > policy.max_programs_per_bank {
            return Err(PresetSpecError::ProgramCountExceeded {
                count,
                limit: policy.max_programs_per_bank,
            });
        }
        let mut cursor = FXB_HEADER_BYTES;
        let mut programs = Vec::with_capacity(count);
        for _ in 0..count {
            let (prog, consumed) = parse_fxp_at(&data[..total_needed], cursor, policy)?;
            cursor = cursor.saturating_add(consumed);
            programs.push(prog);
        }
        FxbPayload::RegularPrograms(programs)
    } else if fx_magic == MAGIC_FBCH {
        let chunk_len = read_be_u32(data, FXB_HEADER_BYTES, "FXB 不透明库块长度")? as usize;
        if chunk_len > policy.max_chunk_bytes {
            return Err(PresetSpecError::ChunkBudgetExceeded {
                size: chunk_len,
                limit: policy.max_chunk_bytes,
            });
        }
        let chunk_start = FXB_HEADER_BYTES + 4;
        let chunk_end = chunk_start.checked_add(chunk_len).ok_or_else(|| {
            PresetSpecError::ChunkBudgetExceeded {
                size: usize::MAX,
                limit: policy.max_chunk_bytes,
            }
        })?;
        if chunk_end > total_needed {
            return Err(PresetSpecError::UnexpectedEof {
                context: "FXB 不透明库块载荷".to_string(),
                expected: chunk_len,
                actual: total_needed.saturating_sub(chunk_start),
            });
        }
        FxbPayload::OpaqueBankChunk(data[chunk_start..chunk_end].to_vec())
    } else {
        return Err(PresetSpecError::UnsupportedSubMagic {
            magic: format_fourcc(fx_magic),
        });
    };

    let content_hash = compute_fnv1a_64(&data[..total_needed]);
    Ok(FxbContainer {
        version,
        fx_id,
        fx_version,
        num_programs,
        current_program,
        payload,
        content_hash,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VstPresetChunkKind {
    ComponentState,
    ControllerState,
    MetaInfoXml,
    Custom([u8; 4]),
}

impl VstPresetChunkKind {
    pub fn from_fourcc(id: [u8; 4]) -> Self {
        if id == CHUNK_ID_COMP {
            Self::ComponentState
        } else if id == CHUNK_ID_CONT {
            Self::ControllerState
        } else if id == CHUNK_ID_INFO {
            Self::MetaInfoXml
        } else {
            Self::Custom(id)
        }
    }

    pub fn to_fourcc(self) -> [u8; 4] {
        match self {
            Self::ComponentState => CHUNK_ID_COMP,
            Self::ControllerState => CHUNK_ID_CONT,
            Self::MetaInfoXml => CHUNK_ID_INFO,
            Self::Custom(id) => id,
        }
    }

    pub fn label(self) -> String {
        format_fourcc(self.to_fourcc())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VstPresetChunkEntry {
    pub kind: VstPresetChunkKind,
    pub offset: u64,
    pub size: u64,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VstPresetContainer {
    pub version: u32,
    pub class_id: String,
    pub chunks: Vec<VstPresetChunkEntry>,
    pub xml_attributes: BTreeMap<String, String>,
    pub content_hash: u64,
}

fn validate_vst3_class_id(class_id: &str) -> Result<String, PresetSpecError> {
    if class_id.len() != 32 || !class_id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(PresetSpecError::InvalidClassId {
            value: class_id.to_string(),
        });
    }
    Ok(class_id.to_ascii_uppercase())
}

impl VstPresetContainer {
    pub fn chunk_by_kind(&self, kind: VstPresetChunkKind) -> Option<&VstPresetChunkEntry> {
        self.chunks.iter().find(|entry| entry.kind == kind)
    }

    pub fn encode(&self) -> Result<Vec<u8>, PresetSpecError> {
        let normalized_id = validate_vst3_class_id(&self.class_id)?;
        let mut seen = BTreeSet::new();
        for chunk in &self.chunks {
            let fourcc = chunk.kind.to_fourcc();
            if !seen.insert(fourcc) {
                return Err(PresetSpecError::DuplicateChunkId {
                    chunk_id: format_fourcc(fourcc),
                });
            }
        }
        let mut payload_buf = Vec::new();
        let mut table_entries: Vec<([u8; 4], u64, u64)> = Vec::with_capacity(self.chunks.len());
        let mut cursor = VSTPRESET_HEADER_BYTES as u64;
        for chunk in &self.chunks {
            let size = chunk.data.len() as u64;
            table_entries.push((chunk.kind.to_fourcc(), cursor, size));
            payload_buf.extend_from_slice(&chunk.data);
            cursor = cursor.saturating_add(size);
        }
        let list_offset = cursor;
        let mut out = Vec::with_capacity(
            VSTPRESET_HEADER_BYTES
                + payload_buf.len()
                + 8
                + table_entries.len() * VSTPRESET_ENTRY_BYTES,
        );
        out.extend_from_slice(&MAGIC_VST3);
        out.extend_from_slice(&self.version.to_le_bytes());
        out.extend_from_slice(normalized_id.as_bytes());
        out.extend_from_slice(&list_offset.to_le_bytes());
        out.extend_from_slice(&payload_buf);
        out.extend_from_slice(&MAGIC_LIST);
        let entry_count = u32::try_from(table_entries.len()).map_err(|_| {
            PresetSpecError::ChunkBudgetExceeded {
                size: table_entries.len(),
                limit: u32::MAX as usize,
            }
        })?;
        out.extend_from_slice(&entry_count.to_le_bytes());
        for (id, offset, size) in table_entries {
            out.extend_from_slice(&id);
            out.extend_from_slice(&offset.to_le_bytes());
            out.extend_from_slice(&size.to_le_bytes());
        }
        Ok(out)
    }
}

fn extract_xml_attr(tag: &str, attr_name: &str) -> Option<String> {
    let pattern = format!("{}=\"", attr_name);
    let start = tag.find(&pattern)? + pattern.len();
    let rest = &tag[start..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

pub fn parse_vstpreset_info_xml(bytes: &[u8]) -> Result<BTreeMap<String, String>, PresetSpecError> {
    let text = std::str::from_utf8(bytes).map_err(|_| PresetSpecError::InvalidXmlMetadata {
        detail: "Info 块不是合法的 UTF-8 编码文本".to_string(),
    })?;
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Ok(BTreeMap::new());
    }
    if !trimmed.contains("<MetaInfo") && !trimmed.contains("<Attribute") {
        return Err(PresetSpecError::InvalidXmlMetadata {
            detail: "缺少 MetaInfo 或 Attribute 节点标记".to_string(),
        });
    }
    let mut attrs = BTreeMap::new();
    let mut cursor = 0usize;
    while let Some(rel_start) = trimmed[cursor..].find("<Attribute") {
        let abs_start = cursor + rel_start;
        let Some(rel_end) = trimmed[abs_start..].find('>') else {
            return Err(PresetSpecError::InvalidXmlMetadata {
                detail: "存在未闭合的 Attribute XML 标签".to_string(),
            });
        };
        let tag_slice = &trimmed[abs_start..abs_start + rel_end + 1];
        if let (Some(id), Some(val)) = (
            extract_xml_attr(tag_slice, "id"),
            extract_xml_attr(tag_slice, "value"),
        ) {
            if !id.trim().is_empty() {
                attrs.insert(id.trim().to_string(), val.trim().to_string());
            }
        }
        cursor = abs_start + rel_end + 1;
    }
    Ok(attrs)
}

pub fn build_vstpreset_info_xml(attributes: &BTreeMap<String, String>) -> Vec<u8> {
    let mut xml = String::from("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<MetaInfo>\n");
    for (k, v) in attributes {
        let safe_k = k.replace('"', "'");
        let safe_v = v.replace('"', "'");
        xml.push_str(&format!(
            "  <Attribute id=\"{}\" value=\"{}\" type=\"string\" flags=\"writeProtected\"/>\n",
            safe_k, safe_v
        ));
    }
    xml.push_str("</MetaInfo>\n");
    xml.into_bytes()
}

pub fn parse_vstpreset(
    data: &[u8],
    policy: &ParserPolicy,
) -> Result<VstPresetContainer, PresetSpecError> {
    policy.validate()?;
    if data.is_empty() {
        return Err(PresetSpecError::EmptyPayload);
    }
    if data.len() < VSTPRESET_HEADER_BYTES {
        return Err(PresetSpecError::UnexpectedEof {
            context: "VSTPreset 头部".to_string(),
            expected: VSTPRESET_HEADER_BYTES,
            actual: data.len(),
        });
    }
    let magic = read_fourcc(data, 0, "VSTPreset 魔数")?;
    if magic != MAGIC_VST3 {
        return Err(PresetSpecError::InvalidMagic {
            expected: "VST3".to_string(),
            actual: format_fourcc(magic),
        });
    }
    let version = read_le_u32(data, 4, "VSTPreset 版本号")?;
    if version == 0 || version > 2 {
        return Err(PresetSpecError::UnsupportedContainerVersion {
            format: "VSTPreset".to_string(),
            version,
        });
    }
    let raw_class_id =
        std::str::from_utf8(&data[8..40]).map_err(|_| PresetSpecError::InvalidClassId {
            value: "非 UTF-8 字节序列".to_string(),
        })?;
    let class_id = validate_vst3_class_id(raw_class_id)?;
    let list_offset = read_le_u64(data, 40, "VSTPreset 块表偏移")?;
    let list_offset_usize =
        usize::try_from(list_offset).map_err(|_| PresetSpecError::InvalidChunkListOffset {
            offset: list_offset,
            total_len: data.len(),
        })?;
    if list_offset_usize < VSTPRESET_HEADER_BYTES || list_offset_usize + 8 > data.len() {
        return Err(PresetSpecError::InvalidChunkListOffset {
            offset: list_offset,
            total_len: data.len(),
        });
    }
    let list_magic = read_fourcc(data, list_offset_usize, "VSTPreset 块表魔数")?;
    if list_magic != MAGIC_LIST {
        return Err(PresetSpecError::InvalidMagic {
            expected: "List".to_string(),
            actual: format_fourcc(list_magic),
        });
    }
    let entry_count = read_le_u32(data, list_offset_usize + 4, "VSTPreset 块表条目数")? as usize;
    if entry_count > policy.max_vst3_chunk_entries {
        return Err(PresetSpecError::ChunkBudgetExceeded {
            size: entry_count,
            limit: policy.max_vst3_chunk_entries,
        });
    }
    let table_bytes = entry_count
        .checked_mul(VSTPRESET_ENTRY_BYTES)
        .ok_or_else(|| PresetSpecError::ChunkBudgetExceeded {
            size: usize::MAX,
            limit: policy.max_chunk_bytes,
        })?;
    let table_start = list_offset_usize + 8;
    let table_end =
        table_start
            .checked_add(table_bytes)
            .ok_or_else(|| PresetSpecError::UnexpectedEof {
                context: "VSTPreset 块表内容".to_string(),
                expected: table_bytes,
                actual: data.len().saturating_sub(table_start),
            })?;
    if table_end > data.len() {
        return Err(PresetSpecError::UnexpectedEof {
            context: "VSTPreset 块表内容".to_string(),
            expected: table_bytes,
            actual: data.len().saturating_sub(table_start),
        });
    }

    let mut raw_entries = Vec::with_capacity(entry_count);
    let mut seen_ids = BTreeSet::new();
    for idx in 0..entry_count {
        let pos = table_start + idx * VSTPRESET_ENTRY_BYTES;
        let id = read_fourcc(data, pos, "VSTPreset 块标识")?;
        let offset = read_le_u64(data, pos + 4, "VSTPreset 块偏移")?;
        let size = read_le_u64(data, pos + 12, "VSTPreset 块大小")?;
        if !seen_ids.insert(id) {
            return Err(PresetSpecError::DuplicateChunkId {
                chunk_id: format_fourcc(id),
            });
        }
        if size as usize > policy.max_chunk_bytes {
            return Err(PresetSpecError::ChunkBudgetExceeded {
                size: size as usize,
                limit: policy.max_chunk_bytes,
            });
        }
        let end = offset
            .checked_add(size)
            .ok_or_else(|| PresetSpecError::ChunkOutOfBounds {
                chunk_id: format_fourcc(id),
                offset,
                size,
                limit: list_offset,
            })?;
        if offset < VSTPRESET_HEADER_BYTES as u64 || end > list_offset {
            return Err(PresetSpecError::ChunkOutOfBounds {
                chunk_id: format_fourcc(id),
                offset,
                size,
                limit: list_offset,
            });
        }
        raw_entries.push((id, offset, size));
    }

    let mut sorted_spans: Vec<(u64, u64, [u8; 4])> = raw_entries
        .iter()
        .map(|(id, offset, size)| (*offset, offset.saturating_add(*size), *id))
        .collect();
    sorted_spans.sort_by_key(|(start, end, _)| (*start, *end));
    for pair in sorted_spans.windows(2) {
        let (_, first_end, first_id) = pair[0];
        let (second_start, _, second_id) = pair[1];
        if first_end > second_start {
            return Err(PresetSpecError::OverlappingChunks {
                first_id: format_fourcc(first_id),
                second_id: format_fourcc(second_id),
                first_end,
                second_start,
            });
        }
    }

    let mut chunks = Vec::with_capacity(entry_count);
    let mut xml_attributes = BTreeMap::new();
    let mut has_comp = false;
    for (id, offset, size) in raw_entries {
        let kind = VstPresetChunkKind::from_fourcc(id);
        if kind == VstPresetChunkKind::ComponentState {
            has_comp = true;
        }
        let start_u = offset as usize;
        let end_u = (offset + size) as usize;
        let chunk_data = data[start_u..end_u].to_vec();
        if kind == VstPresetChunkKind::MetaInfoXml {
            xml_attributes = parse_vstpreset_info_xml(&chunk_data)?;
        }
        chunks.push(VstPresetChunkEntry {
            kind,
            offset,
            size,
            data: chunk_data,
        });
    }

    if policy.require_vst3_component_chunk && !has_comp {
        return Err(PresetSpecError::MissingRequiredChunk {
            chunk_id: "Comp".to_string(),
        });
    }

    let content_hash = compute_fnv1a_64(data);
    Ok(VstPresetContainer {
        version,
        class_id,
        chunks,
        xml_attributes,
        content_hash,
    })
}

pub fn detect_container_format(data: &[u8]) -> Result<ContainerFormat, PresetSpecError> {
    if data.is_empty() {
        return Err(PresetSpecError::EmptyPayload);
    }
    if data.len() < 4 {
        return Err(PresetSpecError::UnexpectedEof {
            context: "容器魔数探测".to_string(),
            expected: 4,
            actual: data.len(),
        });
    }
    let head = [data[0], data[1], data[2], data[3]];
    if head == MAGIC_VST3 {
        return Ok(ContainerFormat::VstPreset);
    }
    if head == MAGIC_CCNK {
        if data.len() < 12 {
            return Err(PresetSpecError::UnexpectedEof {
                context: "FXP/FXB 子块魔数探测".to_string(),
                expected: 12,
                actual: data.len(),
            });
        }
        let sub = [data[8], data[9], data[10], data[11]];
        if sub == MAGIC_FXCK {
            return Ok(ContainerFormat::FxpRegular);
        }
        if sub == MAGIC_FPCH {
            return Ok(ContainerFormat::FxpOpaqueChunk);
        }
        if sub == MAGIC_FXBK {
            return Ok(ContainerFormat::FxbRegularBank);
        }
        if sub == MAGIC_FBCH {
            return Ok(ContainerFormat::FxbOpaqueChunkBank);
        }
        return Err(PresetSpecError::UnsupportedSubMagic {
            magic: format_fourcc(sub),
        });
    }
    Err(PresetSpecError::InvalidMagic {
        expected: "CcnK 或 VST3".to_string(),
        actual: format_fourcc(head),
    })
}

#[derive(Debug, Clone, PartialEq)]
pub enum ParsedContainer {
    Fxp(FxpContainer),
    Fxb(FxbContainer),
    VstPreset(VstPresetContainer),
}

impl ParsedContainer {
    pub fn format(&self) -> ContainerFormat {
        match self {
            Self::Fxp(c) => c.format(),
            Self::Fxb(c) => c.format(),
            Self::VstPreset(_) => ContainerFormat::VstPreset,
        }
    }

    pub fn content_hash(&self) -> u64 {
        match self {
            Self::Fxp(c) => c.content_hash,
            Self::Fxb(c) => c.content_hash,
            Self::VstPreset(c) => c.content_hash,
        }
    }
}

pub fn parse_any_container(
    data: &[u8],
    policy: &ParserPolicy,
) -> Result<ParsedContainer, PresetSpecError> {
    match detect_container_format(data)? {
        ContainerFormat::FxpRegular | ContainerFormat::FxpOpaqueChunk => {
            Ok(ParsedContainer::Fxp(parse_fxp(data, policy)?))
        }
        ContainerFormat::FxbRegularBank | ContainerFormat::FxbOpaqueChunkBank => {
            Ok(ParsedContainer::Fxb(parse_fxb(data, policy)?))
        }
        ContainerFormat::VstPreset => {
            Ok(ParsedContainer::VstPreset(parse_vstpreset(data, policy)?))
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum InstrumentCategory {
    SynthLead,
    SynthPad,
    Bass,
    Keys,
    Drums,
    Strings,
    Brass,
    Woodwind,
    Guitar,
    Vocal,
    FxSweep,
    Utility,
    Custom(String),
}

impl InstrumentCategory {
    pub fn parse_label(raw: &str) -> Self {
        let norm = normalize_token(raw);
        match norm.as_str() {
            "lead" | "synth lead" | "synthlead" => Self::SynthLead,
            "pad" | "synth pad" | "synthpad" => Self::SynthPad,
            "bass" | "sub bass" | "synth bass" => Self::Bass,
            "keys" | "piano" | "keyboard" | "organ" => Self::Keys,
            "drums" | "drum" | "percussion" | "kit" => Self::Drums,
            "strings" | "string" | "orchestral" => Self::Strings,
            "brass" | "horn" => Self::Brass,
            "woodwind" | "flute" | "reed" => Self::Woodwind,
            "guitar" | "pluck" => Self::Guitar,
            "vocal" | "choir" | "voice" => Self::Vocal,
            "fx" | "sfx" | "sweep" | "riser" => Self::FxSweep,
            "utility" | "init" | "default" => Self::Utility,
            other => Self::Custom(other.to_string()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SoundCharacter {
    Warm,
    Bright,
    Dark,
    Aggressive,
    Analog,
    Digital,
    Clean,
    Distorted,
    Ambient,
    Percussive,
    Evolving,
    Subby,
}

impl SoundCharacter {
    pub fn parse_label(raw: &str) -> Option<Self> {
        match normalize_token(raw).as_str() {
            "warm" => Some(Self::Warm),
            "bright" => Some(Self::Bright),
            "dark" => Some(Self::Dark),
            "aggressive" | "harsh" => Some(Self::Aggressive),
            "analog" | "analogue" | "vintage" => Some(Self::Analog),
            "digital" | "modern" => Some(Self::Digital),
            "clean" | "pure" => Some(Self::Clean),
            "distorted" | "dirty" | "saturated" => Some(Self::Distorted),
            "ambient" | "wide" | "atmospheric" => Some(Self::Ambient),
            "percussive" | "punchy" | "plucky" => Some(Self::Percussive),
            "evolving" | "moving" | "modulated" => Some(Self::Evolving),
            "subby" | "deep" | "sub" => Some(Self::Subby),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PresetLibraryOrigin {
    Factory,
    ThirdPartyExpansion,
    User,
    ProjectEmbedded,
}

impl PresetLibraryOrigin {
    pub fn is_read_only(self) -> bool {
        matches!(self, Self::Factory)
    }

    pub fn precedence_rank(self) -> u8 {
        match self {
            Self::Factory => 1,
            Self::ThirdPartyExpansion => 2,
            Self::User => 3,
            Self::ProjectEmbedded => 4,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct PluginIdentity {
    pub plugin_uid: String,
    pub plugin_name: String,
    pub plugin_version: u32,
}

impl PluginIdentity {
    pub fn new(
        plugin_uid: impl Into<String>,
        plugin_name: impl Into<String>,
        plugin_version: u32,
    ) -> Result<Self, PresetSpecError> {
        let uid = plugin_uid.into().trim().to_string();
        let name = plugin_name.into().trim().to_string();
        if uid.is_empty() {
            return Err(PresetSpecError::InvalidPluginIdentity {
                detail: "插件唯一标识 plugin_uid 不能为空".to_string(),
            });
        }
        if name.is_empty() {
            return Err(PresetSpecError::InvalidPluginIdentity {
                detail: "插件名称 plugin_name 不能为空".to_string(),
            });
        }
        Ok(Self {
            plugin_uid: uid,
            plugin_name: name,
            plugin_version,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresetMetadataInput {
    pub display_name: String,
    pub bank_name: String,
    pub author: String,
    pub category: InstrumentCategory,
    pub characters: BTreeSet<SoundCharacter>,
    pub tags: BTreeSet<String>,
    pub origin: PresetLibraryOrigin,
    pub source_path: String,
    pub rating: u8,
    pub tempo_bpm: Option<u16>,
    pub created_at_epoch_sec: u64,
    pub updated_at_epoch_sec: u64,
    pub comment: String,
}

impl PresetMetadataInput {
    pub fn validate(&self) -> Result<(), PresetSpecError> {
        if self.rating > 5 {
            return Err(PresetSpecError::InvalidRating {
                rating: self.rating,
            });
        }
        Ok(())
    }

    pub fn normalized_tags(&self) -> BTreeSet<String> {
        self.tags
            .iter()
            .map(|t| normalize_token(t))
            .filter(|t| !t.is_empty())
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresetRecord {
    pub uid: u64,
    pub logical_key: String,
    pub display_name: String,
    pub normalized_name: String,
    pub bank_name: String,
    pub normalized_bank: String,
    pub author: String,
    pub plugin: PluginIdentity,
    pub format: ContainerFormat,
    pub origin: PresetLibraryOrigin,
    pub source_path: String,
    pub category: InstrumentCategory,
    pub characters: BTreeSet<SoundCharacter>,
    pub tags: BTreeSet<String>,
    pub rating: u8,
    pub tempo_bpm: Option<u16>,
    pub content_hash: u64,
    pub payload_bytes: usize,
    pub parent_bank_uid: Option<u64>,
    pub program_index_in_bank: Option<u32>,
    pub shadowed_factory_uid: Option<u64>,
    pub is_shadowed_by_user: bool,
    pub created_at_epoch_sec: u64,
    pub updated_at_epoch_sec: u64,
    pub last_used_epoch_sec: u64,
    pub use_count: u32,
    pub comment: String,
}

fn build_logical_key(plugin_uid: &str, normalized_bank: &str, normalized_name: &str) -> String {
    format!(
        "{}::{}::{}",
        normalize_token(plugin_uid),
        normalized_bank,
        normalized_name
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictResolutionPolicy {
    RejectOnConflict,
    UserShadowsFactory,
    AutoRenameWithSuffix,
    KeepNewestByTimestamp,
    DeduplicateByContentHash,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictKind {
    FactoryReadOnlyProtection,
    LogicalNameCollision,
    ContentHashDuplicate,
    PluginVersionSkew,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictActionTaken {
    InsertedFresh,
    CreatedUserShadowOverride,
    RenamedWithNumericSuffix,
    ReplacedOlderRecord,
    KeptExistingNewerRecord,
    DeduplicatedExisting,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictAuditEntry {
    pub kind: ConflictKind,
    pub action: ConflictActionTaken,
    pub logical_key: String,
    pub existing_uid: Option<u64>,
    pub resulting_uid: u64,
    pub detail: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresetSortOrder {
    RelevanceDesc,
    NameAsc,
    RatingDesc,
    RecentlyUsedDesc,
    UpdatedAtDesc,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresetQuery {
    pub keyword: Option<String>,
    pub plugin_uid: Option<String>,
    pub format: Option<ContainerFormat>,
    pub origin: Option<PresetLibraryOrigin>,
    pub bank_name: Option<String>,
    pub categories: BTreeSet<InstrumentCategory>,
    pub required_tags: BTreeSet<String>,
    pub any_tags: BTreeSet<String>,
    pub excluded_tags: BTreeSet<String>,
    pub required_characters: BTreeSet<SoundCharacter>,
    pub min_rating: Option<u8>,
    pub favorites_only: bool,
    pub collection_id: Option<String>,
    pub include_shadowed_factory: bool,
    pub sort_order: PresetSortOrder,
    pub offset: usize,
    pub limit: usize,
}

impl Default for PresetQuery {
    fn default() -> Self {
        Self {
            keyword: None,
            plugin_uid: None,
            format: None,
            origin: None,
            bank_name: None,
            categories: BTreeSet::new(),
            required_tags: BTreeSet::new(),
            any_tags: BTreeSet::new(),
            excluded_tags: BTreeSet::new(),
            required_characters: BTreeSet::new(),
            min_rating: None,
            favorites_only: false,
            collection_id: None,
            include_shadowed_factory: false,
            sort_order: PresetSortOrder::RelevanceDesc,
            offset: 0,
            limit: 50,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresetSearchHit {
    pub uid: u64,
    pub display_name: String,
    pub plugin_uid: String,
    pub bank_name: String,
    pub origin: PresetLibraryOrigin,
    pub format: ContainerFormat,
    pub rating: u8,
    pub is_favorite: bool,
    pub relevance_score: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FacetSummary {
    pub by_category: BTreeMap<InstrumentCategory, usize>,
    pub by_tag: BTreeMap<String, usize>,
    pub by_origin: BTreeMap<PresetLibraryOrigin, usize>,
    pub by_format: BTreeMap<ContainerFormat, usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresetQueryResult {
    pub total_matched: usize,
    pub hits: Vec<PresetSearchHit>,
    pub facets: FacetSummary,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FavoriteCollection {
    pub collection_id: String,
    pub display_name: String,
    pub color_tag: String,
    pub pinned: bool,
    pub preset_uids: Vec<u64>,
}

#[derive(Debug, Clone, Default)]
pub struct FavoritesManager {
    starred_uids: BTreeSet<u64>,
    collections: BTreeMap<String, FavoriteCollection>,
    recent_uids: Vec<u64>,
    max_recent: usize,
}

impl FavoritesManager {
    pub fn new(max_recent: usize) -> Self {
        Self {
            starred_uids: BTreeSet::new(),
            collections: BTreeMap::new(),
            recent_uids: Vec::new(),
            max_recent: max_recent.max(1),
        }
    }

    pub fn set_favorite(&mut self, uid: u64, favorite: bool) {
        if favorite {
            self.starred_uids.insert(uid);
        } else {
            self.starred_uids.remove(&uid);
        }
    }

    pub fn is_favorite(&self, uid: u64) -> bool {
        self.starred_uids.contains(&uid)
    }

    pub fn all_favorites(&self) -> &BTreeSet<u64> {
        &self.starred_uids
    }

    pub fn create_collection(
        &mut self,
        collection_id: impl Into<String>,
        display_name: impl Into<String>,
        color_tag: impl Into<String>,
        pinned: bool,
    ) -> Result<(), PresetSpecError> {
        let id = collection_id.into().trim().to_string();
        if id.is_empty() {
            return Err(PresetSpecError::InvalidConfig {
                field: "collection_id".to_string(),
                detail: "收藏夹分组标识不能为空".to_string(),
            });
        }
        if self.collections.contains_key(&id) {
            return Err(PresetSpecError::DuplicateCollectionId { collection_id: id });
        }
        self.collections.insert(
            id.clone(),
            FavoriteCollection {
                collection_id: id,
                display_name: display_name.into().trim().to_string(),
                color_tag: color_tag.into().trim().to_string(),
                pinned,
                preset_uids: Vec::new(),
            },
        );
        Ok(())
    }

    pub fn add_to_collection(
        &mut self,
        collection_id: &str,
        uid: u64,
    ) -> Result<bool, PresetSpecError> {
        let col = self.collections.get_mut(collection_id).ok_or_else(|| {
            PresetSpecError::CollectionNotFound {
                collection_id: collection_id.to_string(),
            }
        })?;
        if col.preset_uids.contains(&uid) {
            return Ok(false);
        }
        col.preset_uids.push(uid);
        Ok(true)
    }

    pub fn remove_from_collection(
        &mut self,
        collection_id: &str,
        uid: u64,
    ) -> Result<bool, PresetSpecError> {
        let col = self.collections.get_mut(collection_id).ok_or_else(|| {
            PresetSpecError::CollectionNotFound {
                collection_id: collection_id.to_string(),
            }
        })?;
        let before = col.preset_uids.len();
        col.preset_uids.retain(|x| *x != uid);
        Ok(col.preset_uids.len() != before)
    }

    pub fn collection(&self, collection_id: &str) -> Option<&FavoriteCollection> {
        self.collections.get(collection_id)
    }

    pub fn list_collections(&self) -> Vec<&FavoriteCollection> {
        let mut list: Vec<&FavoriteCollection> = self.collections.values().collect();
        list.sort_by(|a, b| {
            b.pinned
                .cmp(&a.pinned)
                .then_with(|| a.display_name.cmp(&b.display_name))
                .then_with(|| a.collection_id.cmp(&b.collection_id))
        });
        list
    }

    pub fn record_recent_use(&mut self, uid: u64) {
        self.recent_uids.retain(|x| *x != uid);
        self.recent_uids.insert(0, uid);
        if self.recent_uids.len() > self.max_recent {
            self.recent_uids.truncate(self.max_recent);
        }
    }

    pub fn recent_uids(&self) -> &[u64] {
        &self.recent_uids
    }

    pub fn prune_missing(&mut self, valid_uids: &BTreeSet<u64>) -> usize {
        let mut removed = 0usize;
        let stale_favs: Vec<u64> = self
            .starred_uids
            .iter()
            .copied()
            .filter(|uid| !valid_uids.contains(uid))
            .collect();
        for uid in stale_favs {
            self.starred_uids.remove(&uid);
            removed += 1;
        }
        for col in self.collections.values_mut() {
            let before = col.preset_uids.len();
            col.preset_uids.retain(|uid| valid_uids.contains(uid));
            removed += before.saturating_sub(col.preset_uids.len());
        }
        let before_recent = self.recent_uids.len();
        self.recent_uids.retain(|uid| valid_uids.contains(uid));
        removed += before_recent.saturating_sub(self.recent_uids.len());
        removed
    }
}

#[derive(Debug, Clone)]
pub struct PresetMetadataIndex {
    records: BTreeMap<u64, PresetRecord>,
    by_logical_key: BTreeMap<String, BTreeSet<u64>>,
    by_plugin: BTreeMap<String, BTreeSet<u64>>,
    by_category: BTreeMap<InstrumentCategory, BTreeSet<u64>>,
    by_character: BTreeMap<SoundCharacter, BTreeSet<u64>>,
    by_tag: BTreeMap<String, BTreeSet<u64>>,
    by_bank: BTreeMap<String, BTreeSet<u64>>,
    by_origin: BTreeMap<PresetLibraryOrigin, BTreeSet<u64>>,
    by_content_hash: BTreeMap<u64, BTreeSet<u64>>,
}

impl Default for PresetMetadataIndex {
    fn default() -> Self {
        Self::new()
    }
}

impl PresetMetadataIndex {
    pub fn new() -> Self {
        Self {
            records: BTreeMap::new(),
            by_logical_key: BTreeMap::new(),
            by_plugin: BTreeMap::new(),
            by_category: BTreeMap::new(),
            by_character: BTreeMap::new(),
            by_tag: BTreeMap::new(),
            by_bank: BTreeMap::new(),
            by_origin: BTreeMap::new(),
            by_content_hash: BTreeMap::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.records.len()
    }

    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    pub fn get(&self, uid: u64) -> Option<&PresetRecord> {
        self.records.get(&uid)
    }

    pub fn all_uids(&self) -> BTreeSet<u64> {
        self.records.keys().copied().collect()
    }

    pub fn find_by_logical_key(&self, logical_key: &str) -> Vec<&PresetRecord> {
        let Some(uids) = self.by_logical_key.get(logical_key) else {
            return Vec::new();
        };
        uids.iter()
            .filter_map(|uid| self.records.get(uid))
            .collect()
    }

    pub fn find_by_content_hash(&self, content_hash: u64) -> Vec<&PresetRecord> {
        let Some(uids) = self.by_content_hash.get(&content_hash) else {
            return Vec::new();
        };
        uids.iter()
            .filter_map(|uid| self.records.get(uid))
            .collect()
    }

    pub fn insert_record(&mut self, record: PresetRecord) {
        let uid = record.uid;
        if self.records.contains_key(&uid) {
            self.remove_record(uid);
        }
        self.by_logical_key
            .entry(record.logical_key.clone())
            .or_default()
            .insert(uid);
        self.by_plugin
            .entry(normalize_token(&record.plugin.plugin_uid))
            .or_default()
            .insert(uid);
        self.by_category
            .entry(record.category.clone())
            .or_default()
            .insert(uid);
        for ch in &record.characters {
            self.by_character.entry(*ch).or_default().insert(uid);
        }
        for tag in &record.tags {
            self.by_tag.entry(tag.clone()).or_default().insert(uid);
        }
        self.by_bank
            .entry(record.normalized_bank.clone())
            .or_default()
            .insert(uid);
        self.by_origin.entry(record.origin).or_default().insert(uid);
        self.by_content_hash
            .entry(record.content_hash)
            .or_default()
            .insert(uid);
        self.records.insert(uid, record);
    }

    pub fn remove_record(&mut self, uid: u64) -> Option<PresetRecord> {
        let record = self.records.remove(&uid)?;
        remove_from_multimap(&mut self.by_logical_key, &record.logical_key, uid);
        remove_from_multimap(
            &mut self.by_plugin,
            &normalize_token(&record.plugin.plugin_uid),
            uid,
        );
        remove_from_multimap(&mut self.by_category, &record.category, uid);
        for ch in &record.characters {
            remove_from_multimap(&mut self.by_character, ch, uid);
        }
        for tag in &record.tags {
            remove_from_multimap(&mut self.by_tag, tag, uid);
        }
        remove_from_multimap(&mut self.by_bank, &record.normalized_bank, uid);
        remove_from_multimap(&mut self.by_origin, &record.origin, uid);
        remove_from_multimap(&mut self.by_content_hash, &record.content_hash, uid);
        Some(record)
    }

    pub fn mark_shadowed_by_user(
        &mut self,
        factory_uid: u64,
        shadowed: bool,
    ) -> Result<(), PresetSpecError> {
        let rec = self
            .records
            .get_mut(&factory_uid)
            .ok_or(PresetSpecError::PresetNotFound { uid: factory_uid })?;
        rec.is_shadowed_by_user = shadowed;
        Ok(())
    }

    pub fn update_rating(&mut self, uid: u64, rating: u8) -> Result<(), PresetSpecError> {
        if rating > 5 {
            return Err(PresetSpecError::InvalidRating { rating });
        }
        let rec = self
            .records
            .get_mut(&uid)
            .ok_or(PresetSpecError::PresetNotFound { uid })?;
        rec.rating = rating;
        Ok(())
    }

    pub fn record_usage(
        &mut self,
        uid: u64,
        used_at_epoch_sec: u64,
    ) -> Result<(), PresetSpecError> {
        let rec = self
            .records
            .get_mut(&uid)
            .ok_or(PresetSpecError::PresetNotFound { uid })?;
        rec.last_used_epoch_sec = used_at_epoch_sec;
        rec.use_count = rec.use_count.saturating_add(1);
        Ok(())
    }

    pub fn add_tag(&mut self, uid: u64, tag: &str) -> Result<bool, PresetSpecError> {
        let norm = normalize_token(tag);
        if norm.is_empty() {
            return Ok(false);
        }
        let rec = self
            .records
            .get_mut(&uid)
            .ok_or(PresetSpecError::PresetNotFound { uid })?;
        let inserted = rec.tags.insert(norm.clone());
        if inserted {
            self.by_tag.entry(norm).or_default().insert(uid);
        }
        Ok(inserted)
    }

    pub fn remove_tag(&mut self, uid: u64, tag: &str) -> Result<bool, PresetSpecError> {
        let norm = normalize_token(tag);
        let rec = self
            .records
            .get_mut(&uid)
            .ok_or(PresetSpecError::PresetNotFound { uid })?;
        let removed = rec.tags.remove(&norm);
        if removed {
            remove_from_multimap(&mut self.by_tag, &norm, uid);
        }
        Ok(removed)
    }

    pub fn query(
        &self,
        query: &PresetQuery,
        favorites: &FavoritesManager,
    ) -> Result<PresetQueryResult, PresetSpecError> {
        let mut candidates: Option<BTreeSet<u64>> = None;

        if let Some(plugin_uid) = &query.plugin_uid {
            let key = normalize_token(plugin_uid);
            let set = match self.by_plugin.get(&key) {
                Some(s) => s.clone(),
                None => BTreeSet::new(),
            };
            candidates = Some(intersect_opt(candidates, set));
        }

        if let Some(origin) = query.origin {
            let set = match self.by_origin.get(&origin) {
                Some(s) => s.clone(),
                None => BTreeSet::new(),
            };
            candidates = Some(intersect_opt(candidates, set));
        }

        if let Some(bank) = &query.bank_name {
            let key = normalize_token(bank);
            let set = match self.by_bank.get(&key) {
                Some(s) => s.clone(),
                None => BTreeSet::new(),
            };
            candidates = Some(intersect_opt(candidates, set));
        }

        if !query.categories.is_empty() {
            let mut union_set = BTreeSet::new();
            for cat in &query.categories {
                if let Some(set) = self.by_category.get(cat) {
                    union_set.extend(set.iter().copied());
                }
            }
            candidates = Some(intersect_opt(candidates, union_set));
        }

        for req_tag in &query.required_tags {
            let norm = normalize_token(req_tag);
            let set = match self.by_tag.get(&norm) {
                Some(s) => s.clone(),
                None => BTreeSet::new(),
            };
            candidates = Some(intersect_opt(candidates, set));
        }

        if !query.any_tags.is_empty() {
            let mut union_set = BTreeSet::new();
            for tag in &query.any_tags {
                let norm = normalize_token(tag);
                if let Some(set) = self.by_tag.get(&norm) {
                    union_set.extend(set.iter().copied());
                }
            }
            candidates = Some(intersect_opt(candidates, union_set));
        }

        for req_ch in &query.required_characters {
            let set = match self.by_character.get(req_ch) {
                Some(s) => s.clone(),
                None => BTreeSet::new(),
            };
            candidates = Some(intersect_opt(candidates, set));
        }

        if query.favorites_only {
            candidates = Some(intersect_opt(candidates, favorites.all_favorites().clone()));
        }

        if let Some(col_id) = &query.collection_id {
            let col = favorites.collection(col_id).ok_or_else(|| {
                PresetSpecError::CollectionNotFound {
                    collection_id: col_id.clone(),
                }
            })?;
            let set: BTreeSet<u64> = col.preset_uids.iter().copied().collect();
            candidates = Some(intersect_opt(candidates, set));
        }

        let base_pool: BTreeSet<u64> = match candidates {
            Some(set) => set,
            None => self.records.keys().copied().collect(),
        };

        let norm_excluded: BTreeSet<String> = query
            .excluded_tags
            .iter()
            .map(|t| normalize_token(t))
            .filter(|t| !t.is_empty())
            .collect();

        let kw_tokens: Vec<String> = match &query.keyword {
            Some(raw) => normalize_token(raw)
                .split_whitespace()
                .map(|s| s.to_string())
                .collect(),
            None => Vec::new(),
        };

        let mut matched: Vec<(&PresetRecord, u32)> = Vec::new();
        let mut facets = FacetSummary::default();

        for uid in base_pool {
            let Some(rec) = self.records.get(&uid) else {
                continue;
            };
            if !query.include_shadowed_factory && rec.is_shadowed_by_user {
                continue;
            }
            if let Some(fmt_filter) = query.format {
                if rec.format != fmt_filter {
                    continue;
                }
            }
            if let Some(min_r) = query.min_rating {
                if rec.rating < min_r {
                    continue;
                }
            }
            if !norm_excluded.is_empty() && norm_excluded.iter().any(|t| rec.tags.contains(t)) {
                continue;
            }

            let score = if kw_tokens.is_empty() {
                100 + u32::from(rec.rating) * 10 + if favorites.is_favorite(uid) { 15 } else { 0 }
            } else {
                let mut total_score = 0u32;
                let mut all_tokens_hit = true;
                let norm_author = normalize_token(&rec.author);
                let norm_comment = normalize_token(&rec.comment);
                for tok in &kw_tokens {
                    let mut tok_score = 0u32;
                    if rec.normalized_name == *tok {
                        tok_score += 120;
                    } else if rec.normalized_name.starts_with(tok) {
                        tok_score += 90;
                    } else if rec.normalized_name.contains(tok) {
                        tok_score += 65;
                    }
                    if rec.tags.contains(tok) {
                        tok_score += 55;
                    } else if rec.tags.iter().any(|t| t.contains(tok)) {
                        tok_score += 30;
                    }
                    if rec.normalized_bank.contains(tok) {
                        tok_score += 25;
                    }
                    if norm_author.contains(tok) {
                        tok_score += 20;
                    }
                    if norm_comment.contains(tok) {
                        tok_score += 10;
                    }
                    if tok_score == 0 {
                        all_tokens_hit = false;
                        break;
                    }
                    total_score = total_score.saturating_add(tok_score);
                }
                if !all_tokens_hit {
                    continue;
                }
                total_score
                    .saturating_add(u32::from(rec.rating) * 5)
                    .saturating_add(if favorites.is_favorite(uid) { 10 } else { 0 })
            };

            *facets.by_category.entry(rec.category.clone()).or_insert(0) += 1;
            *facets.by_origin.entry(rec.origin).or_insert(0) += 1;
            *facets.by_format.entry(rec.format).or_insert(0) += 1;
            for tag in &rec.tags {
                *facets.by_tag.entry(tag.clone()).or_insert(0) += 1;
            }
            matched.push((rec, score));
        }

        matched.sort_by(|(a, score_a), (b, score_b)| match query.sort_order {
            PresetSortOrder::RelevanceDesc => score_b
                .cmp(score_a)
                .then_with(|| a.normalized_name.cmp(&b.normalized_name))
                .then_with(|| a.uid.cmp(&b.uid)),
            PresetSortOrder::NameAsc => a
                .normalized_name
                .cmp(&b.normalized_name)
                .then_with(|| a.uid.cmp(&b.uid)),
            PresetSortOrder::RatingDesc => b
                .rating
                .cmp(&a.rating)
                .then_with(|| a.normalized_name.cmp(&b.normalized_name))
                .then_with(|| a.uid.cmp(&b.uid)),
            PresetSortOrder::RecentlyUsedDesc => b
                .last_used_epoch_sec
                .cmp(&a.last_used_epoch_sec)
                .then_with(|| b.use_count.cmp(&a.use_count))
                .then_with(|| a.uid.cmp(&b.uid)),
            PresetSortOrder::UpdatedAtDesc => b
                .updated_at_epoch_sec
                .cmp(&a.updated_at_epoch_sec)
                .then_with(|| a.uid.cmp(&b.uid)),
        });

        let total_matched = matched.len();
        let page_limit = if query.limit == 0 {
            total_matched
        } else {
            query.limit
        };
        let hits = matched
            .into_iter()
            .skip(query.offset)
            .take(page_limit)
            .map(|(rec, relevance_score)| PresetSearchHit {
                uid: rec.uid,
                display_name: rec.display_name.clone(),
                plugin_uid: rec.plugin.plugin_uid.clone(),
                bank_name: rec.bank_name.clone(),
                origin: rec.origin,
                format: rec.format,
                rating: rec.rating,
                is_favorite: favorites.is_favorite(rec.uid),
                relevance_score,
            })
            .collect();

        Ok(PresetQueryResult {
            total_matched,
            hits,
            facets,
        })
    }

    pub fn audit_integrity(&self) -> Result<(), PresetSpecError> {
        for (uid, rec) in &self.records {
            if !self
                .by_logical_key
                .get(&rec.logical_key)
                .is_some_and(|s| s.contains(uid))
            {
                return Err(PresetSpecError::IndexIntegrityViolation {
                    detail: format!("逻辑键倒排表缺失音色编号 {}", uid),
                });
            }
            if !self
                .by_plugin
                .get(&normalize_token(&rec.plugin.plugin_uid))
                .is_some_and(|s| s.contains(uid))
            {
                return Err(PresetSpecError::IndexIntegrityViolation {
                    detail: format!("插件倒排表缺失音色编号 {}", uid),
                });
            }
            if !self
                .by_category
                .get(&rec.category)
                .is_some_and(|s| s.contains(uid))
            {
                return Err(PresetSpecError::IndexIntegrityViolation {
                    detail: format!("乐器分类倒排表缺失音色编号 {}", uid),
                });
            }
            for tag in &rec.tags {
                if !self.by_tag.get(tag).is_some_and(|s| s.contains(uid)) {
                    return Err(PresetSpecError::IndexIntegrityViolation {
                        detail: format!("标签“{}”倒排表缺失音色编号 {}", tag, uid),
                    });
                }
            }
            if !self
                .by_content_hash
                .get(&rec.content_hash)
                .is_some_and(|s| s.contains(uid))
            {
                return Err(PresetSpecError::IndexIntegrityViolation {
                    detail: format!("内容哈希倒排表缺失音色编号 {}", uid),
                });
            }
        }
        for (tag, uids) in &self.by_tag {
            for uid in uids {
                let Some(rec) = self.records.get(uid) else {
                    return Err(PresetSpecError::IndexIntegrityViolation {
                        detail: format!("标签“{}”指向不存在的悬空音色编号 {}", tag, uid),
                    });
                };
                if !rec.tags.contains(tag) {
                    return Err(PresetSpecError::IndexIntegrityViolation {
                        detail: format!("标签“{}”与音色编号 {} 主记录不一致", tag, uid),
                    });
                }
            }
        }
        Ok(())
    }

    pub fn deterministic_digest(&self) -> u64 {
        let mut buf = Vec::new();
        for (uid, rec) in &self.records {
            buf.extend_from_slice(&uid.to_le_bytes());
            buf.extend_from_slice(&rec.content_hash.to_le_bytes());
            buf.extend_from_slice(rec.logical_key.as_bytes());
            buf.push(rec.origin.precedence_rank());
            buf.push(rec.rating);
            buf.push(u8::from(rec.is_shadowed_by_user));
        }
        compute_fnv1a_64(&buf)
    }
}

fn remove_from_multimap<K: Ord>(map: &mut BTreeMap<K, BTreeSet<u64>>, key: &K, uid: u64) {
    let should_remove = if let Some(set) = map.get_mut(key) {
        set.remove(&uid);
        set.is_empty()
    } else {
        false
    };
    if should_remove {
        map.remove(key);
    }
}

fn intersect_opt(current: Option<BTreeSet<u64>>, next: BTreeSet<u64>) -> BTreeSet<u64> {
    match current {
        None => next,
        Some(existing) => existing.intersection(&next).copied().collect(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IngestSummary {
    pub container_format: ContainerFormat,
    pub imported_uids: Vec<u64>,
    pub conflicts: Vec<ConflictAuditEntry>,
    pub container_hash: u64,
}

#[derive(Debug, Clone)]
pub struct PresetLibraryOrchestrator {
    parser_policy: ParserPolicy,
    conflict_policy: ConflictResolutionPolicy,
    index: PresetMetadataIndex,
    favorites: FavoritesManager,
    next_uid: u64,
    conflict_history: Vec<ConflictAuditEntry>,
}

impl PresetLibraryOrchestrator {
    pub fn new(
        parser_policy: ParserPolicy,
        conflict_policy: ConflictResolutionPolicy,
    ) -> Result<Self, PresetSpecError> {
        parser_policy.validate()?;
        Ok(Self {
            parser_policy,
            conflict_policy,
            index: PresetMetadataIndex::new(),
            favorites: FavoritesManager::new(64),
            next_uid: 1,
            conflict_history: Vec::new(),
        })
    }

    pub fn set_conflict_policy(&mut self, policy: ConflictResolutionPolicy) {
        self.conflict_policy = policy;
    }

    pub fn index(&self) -> &PresetMetadataIndex {
        &self.index
    }

    pub fn favorites(&self) -> &FavoritesManager {
        &self.favorites
    }

    pub fn favorites_mut(&mut self) -> &mut FavoritesManager {
        &mut self.favorites
    }

    pub fn conflict_history(&self) -> &[ConflictAuditEntry] {
        &self.conflict_history
    }

    fn alloc_uid(&mut self) -> u64 {
        let uid = self.next_uid;
        self.next_uid = self.next_uid.saturating_add(1);
        uid
    }

    pub fn ingest_container_bytes(
        &mut self,
        raw_bytes: &[u8],
        plugin_name_hint: &str,
        mut metadata: PresetMetadataInput,
    ) -> Result<IngestSummary, PresetSpecError> {
        metadata.validate()?;
        let parsed = parse_any_container(raw_bytes, &self.parser_policy)?;
        let container_format = parsed.format();
        let container_hash = parsed.content_hash();

        match parsed {
            ParsedContainer::Fxp(fxp) => {
                let plugin =
                    PluginIdentity::new(fxp.fx_id_str(), plugin_name_hint, fxp.fx_version)?;
                if metadata.display_name.trim().is_empty() {
                    metadata.display_name = if fxp.program_name.is_empty() {
                        "未命名音色".to_string()
                    } else {
                        fxp.program_name.clone()
                    };
                }
                let (uid, audit) = self.register_single_preset(
                    plugin,
                    container_format,
                    fxp.content_hash,
                    raw_bytes.len(),
                    metadata,
                    None,
                    None,
                )?;
                let mut conflicts = Vec::new();
                if let Some(entry) = audit {
                    self.conflict_history.push(entry.clone());
                    conflicts.push(entry);
                }
                Ok(IngestSummary {
                    container_format,
                    imported_uids: vec![uid],
                    conflicts,
                    container_hash,
                })
            }
            ParsedContainer::VstPreset(vst) => {
                let resolved_plugin_name = match vst.xml_attributes.get("PlugInName") {
                    Some(s) if !s.is_empty() => s.clone(),
                    _ => plugin_name_hint.to_string(),
                };
                let plugin =
                    PluginIdentity::new(vst.class_id.clone(), resolved_plugin_name, vst.version)?;
                enrich_metadata_from_vst3_xml(&mut metadata, &vst.xml_attributes);
                if metadata.display_name.trim().is_empty() {
                    metadata.display_name = "未命名 VST3 音色".to_string();
                }
                let (uid, audit) = self.register_single_preset(
                    plugin,
                    ContainerFormat::VstPreset,
                    vst.content_hash,
                    raw_bytes.len(),
                    metadata,
                    None,
                    None,
                )?;
                let mut conflicts = Vec::new();
                if let Some(entry) = audit {
                    self.conflict_history.push(entry.clone());
                    conflicts.push(entry);
                }
                Ok(IngestSummary {
                    container_format,
                    imported_uids: vec![uid],
                    conflicts,
                    container_hash,
                })
            }
            ParsedContainer::Fxb(fxb) => {
                let plugin =
                    PluginIdentity::new(fxb.fx_id_str(), plugin_name_hint, fxb.fx_version)?;
                let bank_label = if metadata.bank_name.trim().is_empty() {
                    if metadata.display_name.trim().is_empty() {
                        "默认音色库".to_string()
                    } else {
                        metadata.display_name.clone()
                    }
                } else {
                    metadata.bank_name.clone()
                };
                match fxb.payload {
                    FxbPayload::RegularPrograms(programs) => {
                        let parent_bank_uid = self.alloc_uid();
                        let mut imported_uids = Vec::with_capacity(programs.len());
                        let mut conflicts = Vec::new();
                        for (idx, prog) in programs.into_iter().enumerate() {
                            let mut prog_meta = metadata.clone();
                            prog_meta.bank_name = bank_label.clone();
                            prog_meta.display_name = if prog.program_name.is_empty() {
                                format!("程序 {:03}", idx + 1)
                            } else {
                                prog.program_name.clone()
                            };
                            let prog_format = prog.format();
                            let prog_hash = prog.content_hash;
                            let prog_plugin = PluginIdentity::new(
                                prog.fx_id_str(),
                                plugin_name_hint,
                                prog.fx_version,
                            )?;
                            let (uid, audit) = self.register_single_preset(
                                prog_plugin,
                                prog_format,
                                prog_hash,
                                raw_bytes.len(),
                                prog_meta,
                                Some(parent_bank_uid),
                                Some(idx as u32),
                            )?;
                            imported_uids.push(uid);
                            if let Some(entry) = audit {
                                self.conflict_history.push(entry.clone());
                                conflicts.push(entry);
                            }
                        }
                        Ok(IngestSummary {
                            container_format,
                            imported_uids,
                            conflicts,
                            container_hash,
                        })
                    }
                    FxbPayload::OpaqueBankChunk(_) => {
                        metadata.bank_name = bank_label.clone();
                        if metadata.display_name.trim().is_empty() {
                            metadata.display_name = bank_label;
                        }
                        let (uid, audit) = self.register_single_preset(
                            plugin,
                            ContainerFormat::FxbOpaqueChunkBank,
                            fxb.content_hash,
                            raw_bytes.len(),
                            metadata,
                            None,
                            None,
                        )?;
                        let mut conflicts = Vec::new();
                        if let Some(entry) = audit {
                            self.conflict_history.push(entry.clone());
                            conflicts.push(entry);
                        }
                        Ok(IngestSummary {
                            container_format,
                            imported_uids: vec![uid],
                            conflicts,
                            container_hash,
                        })
                    }
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn register_single_preset(
        &mut self,
        plugin: PluginIdentity,
        format: ContainerFormat,
        content_hash: u64,
        payload_bytes: usize,
        metadata: PresetMetadataInput,
        parent_bank_uid: Option<u64>,
        program_index_in_bank: Option<u32>,
    ) -> Result<(u64, Option<ConflictAuditEntry>), PresetSpecError> {
        let mut display_name = metadata.display_name.trim().to_string();
        if display_name.is_empty() {
            display_name = "未命名音色".to_string();
        }
        let bank_name = metadata.bank_name.trim().to_string();
        let normalized_bank = normalize_token(&bank_name);
        let mut normalized_name = normalize_token(&display_name);
        let mut logical_key =
            build_logical_key(&plugin.plugin_uid, &normalized_bank, &normalized_name);

        if self.conflict_policy == ConflictResolutionPolicy::DeduplicateByContentHash {
            let dup_uid = self
                .index
                .find_by_content_hash(content_hash)
                .into_iter()
                .find(|rec| {
                    normalize_token(&rec.plugin.plugin_uid) == normalize_token(&plugin.plugin_uid)
                })
                .map(|rec| rec.uid);
            if let Some(existing_uid) = dup_uid {
                let audit = ConflictAuditEntry {
                    kind: ConflictKind::ContentHashDuplicate,
                    action: ConflictActionTaken::DeduplicatedExisting,
                    logical_key,
                    existing_uid: Some(existing_uid),
                    resulting_uid: existing_uid,
                    detail: format!(
                        "检测到完全一致的内容指纹 0x{:016X}，已复用既有音色编号 {}",
                        content_hash, existing_uid
                    ),
                };
                return Ok((existing_uid, Some(audit)));
            }
        }

        let existing_same_key: Vec<(u64, PresetLibraryOrigin, u64, String, u32)> = self
            .index
            .find_by_logical_key(&logical_key)
            .into_iter()
            .map(|r| {
                (
                    r.uid,
                    r.origin,
                    r.updated_at_epoch_sec,
                    r.display_name.clone(),
                    r.plugin.plugin_version,
                )
            })
            .collect();

        let mut shadowed_factory_uid = None;
        let mut audit_entry = None;

        if !existing_same_key.is_empty() {
            let factory_match = existing_same_key
                .iter()
                .find(|(_, origin, _, _, _)| origin.is_read_only())
                .cloned();
            let same_origin_match = existing_same_key
                .iter()
                .find(|(_, origin, _, _, _)| *origin == metadata.origin)
                .cloned();

            if let Some((factory_uid, _, _, factory_name, _)) = factory_match {
                if metadata.origin.is_read_only() {
                    match self.conflict_policy {
                        ConflictResolutionPolicy::RejectOnConflict => {
                            return Err(PresetSpecError::FactoryPresetReadOnly {
                                uid: factory_uid,
                                name: factory_name,
                            });
                        }
                        ConflictResolutionPolicy::AutoRenameWithSuffix => {
                            let (renamed, new_norm, new_key) = self.allocate_suffixed_name(
                                &plugin.plugin_uid,
                                &normalized_bank,
                                &display_name,
                            );
                            display_name = renamed;
                            normalized_name = new_norm;
                            logical_key = new_key;
                            let uid = self.alloc_uid();
                            let rec = build_record(
                                uid,
                                logical_key.clone(),
                                display_name,
                                normalized_name,
                                bank_name,
                                normalized_bank,
                                plugin,
                                format,
                                content_hash,
                                payload_bytes,
                                metadata,
                                parent_bank_uid,
                                program_index_in_bank,
                                None,
                            );
                            self.index.insert_record(rec);
                            let audit = ConflictAuditEntry {
                                kind: ConflictKind::FactoryReadOnlyProtection,
                                action: ConflictActionTaken::RenamedWithNumericSuffix,
                                logical_key,
                                existing_uid: Some(factory_uid),
                                resulting_uid: uid,
                                detail: format!(
                                    "工厂库同键冲突已自动追加序号后缀，保留原工厂编号 {}",
                                    factory_uid
                                ),
                            };
                            return Ok((uid, Some(audit)));
                        }
                        _ => {
                            return Err(PresetSpecError::FactoryPresetReadOnly {
                                uid: factory_uid,
                                name: factory_name,
                            });
                        }
                    }
                } else {
                    match self.conflict_policy {
                        ConflictResolutionPolicy::RejectOnConflict => {
                            return Err(PresetSpecError::FactoryPresetReadOnly {
                                uid: factory_uid,
                                name: factory_name,
                            });
                        }
                        ConflictResolutionPolicy::UserShadowsFactory
                        | ConflictResolutionPolicy::KeepNewestByTimestamp
                        | ConflictResolutionPolicy::DeduplicateByContentHash => {
                            if let Some((old_user_uid, _, _, _, _)) = same_origin_match {
                                self.index.remove_record(old_user_uid);
                            }
                            self.index.mark_shadowed_by_user(factory_uid, true)?;
                            shadowed_factory_uid = Some(factory_uid);
                            audit_entry = Some(ConflictAuditEntry {
                                kind: ConflictKind::FactoryReadOnlyProtection,
                                action: ConflictActionTaken::CreatedUserShadowOverride,
                                logical_key: logical_key.clone(),
                                existing_uid: Some(factory_uid),
                                resulting_uid: 0,
                                detail: format!(
                                    "工厂原版音色编号 {} 保持只读完整，已创建用户遮蔽覆盖副本",
                                    factory_uid
                                ),
                            });
                        }
                        ConflictResolutionPolicy::AutoRenameWithSuffix => {
                            let (renamed, new_norm, new_key) = self.allocate_suffixed_name(
                                &plugin.plugin_uid,
                                &normalized_bank,
                                &display_name,
                            );
                            display_name = renamed;
                            normalized_name = new_norm;
                            logical_key = new_key;
                            audit_entry = Some(ConflictAuditEntry {
                                kind: ConflictKind::FactoryReadOnlyProtection,
                                action: ConflictActionTaken::RenamedWithNumericSuffix,
                                logical_key: logical_key.clone(),
                                existing_uid: Some(factory_uid),
                                resulting_uid: 0,
                                detail: format!(
                                    "与工厂只读音色编号 {} 重名，已为用户音色自动分配独立后缀名称",
                                    factory_uid
                                ),
                            });
                        }
                    }
                }
            } else if let Some((existing_uid, _, existing_updated, _, existing_ver)) =
                existing_same_key.first().cloned()
            {
                let version_skew = existing_ver != plugin.plugin_version;
                let conflict_kind = if version_skew {
                    ConflictKind::PluginVersionSkew
                } else {
                    ConflictKind::LogicalNameCollision
                };
                match self.conflict_policy {
                    ConflictResolutionPolicy::RejectOnConflict => {
                        return Err(PresetSpecError::PresetConflictRejected {
                            logical_key,
                            existing_uid,
                        });
                    }
                    ConflictResolutionPolicy::AutoRenameWithSuffix => {
                        let (renamed, new_norm, new_key) = self.allocate_suffixed_name(
                            &plugin.plugin_uid,
                            &normalized_bank,
                            &display_name,
                        );
                        display_name = renamed;
                        normalized_name = new_norm;
                        logical_key = new_key;
                        audit_entry = Some(ConflictAuditEntry {
                            kind: conflict_kind,
                            action: ConflictActionTaken::RenamedWithNumericSuffix,
                            logical_key: logical_key.clone(),
                            existing_uid: Some(existing_uid),
                            resulting_uid: 0,
                            detail: format!(
                                "与既有音色编号 {} 重名，已自动重命名为“{}”",
                                existing_uid, display_name
                            ),
                        });
                    }
                    ConflictResolutionPolicy::KeepNewestByTimestamp
                    | ConflictResolutionPolicy::UserShadowsFactory
                    | ConflictResolutionPolicy::DeduplicateByContentHash => {
                        if metadata.updated_at_epoch_sec >= existing_updated {
                            self.index.remove_record(existing_uid);
                            audit_entry = Some(ConflictAuditEntry {
                                kind: conflict_kind,
                                action: ConflictActionTaken::ReplacedOlderRecord,
                                logical_key: logical_key.clone(),
                                existing_uid: Some(existing_uid),
                                resulting_uid: 0,
                                detail: format!(
                                    "新音色时间戳不早于既有音色编号 {}，已执行无损替换",
                                    existing_uid
                                ),
                            });
                        } else {
                            let audit = ConflictAuditEntry {
                                kind: conflict_kind,
                                action: ConflictActionTaken::KeptExistingNewerRecord,
                                logical_key,
                                existing_uid: Some(existing_uid),
                                resulting_uid: existing_uid,
                                detail: format!(
                                    "既有音色编号 {} 时间戳更新，已保留原记录并忽略旧版导入",
                                    existing_uid
                                ),
                            };
                            return Ok((existing_uid, Some(audit)));
                        }
                    }
                }
            }
        }

        let uid = self.alloc_uid();
        let record = build_record(
            uid,
            logical_key,
            display_name,
            normalized_name,
            bank_name,
            normalized_bank,
            plugin,
            format,
            content_hash,
            payload_bytes,
            metadata,
            parent_bank_uid,
            program_index_in_bank,
            shadowed_factory_uid,
        );
        self.index.insert_record(record);
        if let Some(entry) = audit_entry.as_mut() {
            entry.resulting_uid = uid;
        }
        Ok((uid, audit_entry))
    }

    fn allocate_suffixed_name(
        &self,
        plugin_uid: &str,
        normalized_bank: &str,
        base_name: &str,
    ) -> (String, String, String) {
        let mut suffix = 2u32;
        loop {
            let candidate = format!("{} ({})", base_name, suffix);
            let norm = normalize_token(&candidate);
            let key = build_logical_key(plugin_uid, normalized_bank, &norm);
            if self.index.find_by_logical_key(&key).is_empty() {
                return (candidate, norm, key);
            }
            suffix = suffix.saturating_add(1);
        }
    }

    pub fn revert_user_shadow_to_factory(&mut self, user_uid: u64) -> Result<u64, PresetSpecError> {
        let factory_uid = self
            .index
            .get(user_uid)
            .ok_or(PresetSpecError::PresetNotFound { uid: user_uid })?
            .shadowed_factory_uid
            .ok_or(PresetSpecError::ShadowOriginMissing { user_uid })?;
        self.index.remove_record(user_uid);
        self.index.mark_shadowed_by_user(factory_uid, false)?;
        let valid = self.index.all_uids();
        self.favorites.prune_missing(&valid);
        Ok(factory_uid)
    }

    pub fn delete_user_preset(&mut self, uid: u64) -> Result<PresetRecord, PresetSpecError> {
        let rec = self
            .index
            .get(uid)
            .ok_or(PresetSpecError::PresetNotFound { uid })?;
        if rec.origin.is_read_only() {
            return Err(PresetSpecError::FactoryPresetReadOnly {
                uid,
                name: rec.display_name.clone(),
            });
        }
        let shadowed_factory = rec.shadowed_factory_uid;
        let removed = self
            .index
            .remove_record(uid)
            .ok_or(PresetSpecError::PresetNotFound { uid })?;
        if let Some(f_uid) = shadowed_factory {
            let _ = self.index.mark_shadowed_by_user(f_uid, false);
        }
        let valid = self.index.all_uids();
        self.favorites.prune_missing(&valid);
        Ok(removed)
    }

    pub fn query_presets(&self, query: &PresetQuery) -> Result<PresetQueryResult, PresetSpecError> {
        self.index.query(query, &self.favorites)
    }

    pub fn toggle_favorite(&mut self, uid: u64, favorite: bool) -> Result<(), PresetSpecError> {
        if self.index.get(uid).is_none() {
            return Err(PresetSpecError::PresetNotFound { uid });
        }
        self.favorites.set_favorite(uid, favorite);
        Ok(())
    }

    pub fn add_preset_to_collection(
        &mut self,
        collection_id: &str,
        uid: u64,
    ) -> Result<bool, PresetSpecError> {
        if self.index.get(uid).is_none() {
            return Err(PresetSpecError::PresetNotFound { uid });
        }
        self.favorites.add_to_collection(collection_id, uid)
    }

    pub fn touch_preset_usage(
        &mut self,
        uid: u64,
        used_at_epoch_sec: u64,
    ) -> Result<(), PresetSpecError> {
        self.index.record_usage(uid, used_at_epoch_sec)?;
        self.favorites.record_recent_use(uid);
        Ok(())
    }

    pub fn set_preset_rating(&mut self, uid: u64, rating: u8) -> Result<(), PresetSpecError> {
        self.index.update_rating(uid, rating)
    }

    pub fn add_preset_tag(&mut self, uid: u64, tag: &str) -> Result<bool, PresetSpecError> {
        self.index.add_tag(uid, tag)
    }

    pub fn remove_preset_tag(&mut self, uid: u64, tag: &str) -> Result<bool, PresetSpecError> {
        self.index.remove_tag(uid, tag)
    }

    pub fn audit_all(&self) -> Result<u64, PresetSpecError> {
        self.index.audit_integrity()?;
        Ok(self.index.deterministic_digest())
    }
}

#[allow(clippy::too_many_arguments)]
fn build_record(
    uid: u64,
    logical_key: String,
    display_name: String,
    normalized_name: String,
    bank_name: String,
    normalized_bank: String,
    plugin: PluginIdentity,
    format: ContainerFormat,
    content_hash: u64,
    payload_bytes: usize,
    metadata: PresetMetadataInput,
    parent_bank_uid: Option<u64>,
    program_index_in_bank: Option<u32>,
    shadowed_factory_uid: Option<u64>,
) -> PresetRecord {
    let tags = metadata.normalized_tags();
    PresetRecord {
        uid,
        logical_key,
        display_name,
        normalized_name,
        bank_name,
        normalized_bank,
        author: metadata.author.trim().to_string(),
        plugin,
        format,
        origin: metadata.origin,
        source_path: metadata.source_path,
        category: metadata.category,
        characters: metadata.characters,
        tags,
        rating: metadata.rating,
        tempo_bpm: metadata.tempo_bpm,
        content_hash,
        payload_bytes,
        parent_bank_uid,
        program_index_in_bank,
        shadowed_factory_uid,
        is_shadowed_by_user: false,
        created_at_epoch_sec: metadata.created_at_epoch_sec,
        updated_at_epoch_sec: metadata.updated_at_epoch_sec,
        last_used_epoch_sec: 0,
        use_count: 0,
        comment: metadata.comment.trim().to_string(),
    }
}

fn enrich_metadata_from_vst3_xml(
    metadata: &mut PresetMetadataInput,
    attrs: &BTreeMap<String, String>,
) {
    if metadata.author.trim().is_empty() {
        if let Some(author) = attrs.get("Author") {
            metadata.author = author.clone();
        }
    }
    if metadata.comment.trim().is_empty() {
        if let Some(comment) = attrs.get("Comment") {
            metadata.comment = comment.clone();
        }
    }
    if let Some(inst) = attrs.get("MusicalInstrument") {
        if matches!(metadata.category, InstrumentCategory::Utility) {
            metadata.category = InstrumentCategory::parse_label(inst);
        }
        for part in inst.split('|') {
            let norm = normalize_token(part);
            if !norm.is_empty() {
                metadata.tags.insert(norm);
            }
        }
    }
    if let Some(style) = attrs.get("MusicalStyle") {
        for part in style.split('|') {
            let norm = normalize_token(part);
            if !norm.is_empty() {
                metadata.tags.insert(norm);
            }
        }
    }
    if let Some(chars) = attrs.get("MusicalCharacter") {
        for part in chars.split('|') {
            if let Some(ch) = SoundCharacter::parse_label(part) {
                metadata.characters.insert(ch);
            }
            let norm = normalize_token(part);
            if !norm.is_empty() {
                metadata.tags.insert(norm);
            }
        }
    }
}

#[cfg(test)]
mod tests;

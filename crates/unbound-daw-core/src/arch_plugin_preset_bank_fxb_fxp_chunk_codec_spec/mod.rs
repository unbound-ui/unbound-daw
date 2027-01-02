use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const OUTER_MAGIC: [u8; 4] = *b"CcnK";
const FXP_PARAM_MAGIC: [u8; 4] = *b"FxCk";
const FXP_CHUNK_MAGIC: [u8; 4] = *b"FPCh";
const FXB_PARAM_MAGIC: [u8; 4] = *b"FxBk";
const FXB_CHUNK_MAGIC: [u8; 4] = *b"FBCh";

const COMMON_HEADER_BYTES: usize = 28;
const PROGRAM_NAME_BYTES: usize = 28;
const FXP_HEADER_BYTES: usize = 56;
const FXB_RESERVED_BYTES: usize = 128;
const FXB_HEADER_BYTES: usize = 156;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct FourCc(pub [u8; 4]);

impl FourCc {
    pub fn from_bytes(bytes: [u8; 4]) -> Self {
        Self(bytes)
    }

    pub fn from_u32_be(value: u32) -> Self {
        Self(value.to_be_bytes())
    }

    pub fn to_u32_be(self) -> u32 {
        u32::from_be_bytes(self.0)
    }

    pub fn as_bytes(&self) -> &[u8; 4] {
        &self.0
    }

    pub fn is_printable_ascii(self) -> bool {
        self.0.iter().all(|b| (0x20..=0x7e).contains(b))
    }

    pub fn to_ascii_display(self) -> String {
        let mut out = String::with_capacity(4);
        for b in self.0 {
            if (0x20..=0x7e).contains(&b) {
                out.push(b as char);
            } else {
                out.push('.');
            }
        }
        out
    }

    pub fn outer_chunk_magic() -> Self {
        Self(OUTER_MAGIC)
    }

    pub fn fxp_param_magic() -> Self {
        Self(FXP_PARAM_MAGIC)
    }

    pub fn fxp_chunk_magic() -> Self {
        Self(FXP_CHUNK_MAGIC)
    }

    pub fn fxb_param_magic() -> Self {
        Self(FXB_PARAM_MAGIC)
    }

    pub fn fxb_chunk_magic() -> Self {
        Self(FXB_CHUNK_MAGIC)
    }
}

impl fmt::Display for FourCc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}(0x{:08X})", self.to_ascii_display(), self.to_u32_be())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum PresetFormatKind {
    FxpParameters,
    FxpOpaqueChunk,
    FxbParameters,
    FxbOpaqueChunk,
}

impl PresetFormatKind {
    pub fn from_fx_magic(magic: FourCc) -> Option<Self> {
        match magic.0 {
            FXP_PARAM_MAGIC => Some(Self::FxpParameters),
            FXP_CHUNK_MAGIC => Some(Self::FxpOpaqueChunk),
            FXB_PARAM_MAGIC => Some(Self::FxbParameters),
            FXB_CHUNK_MAGIC => Some(Self::FxbOpaqueChunk),
            _ => None,
        }
    }

    pub fn to_fx_magic(self) -> FourCc {
        match self {
            Self::FxpParameters => FourCc(FXP_PARAM_MAGIC),
            Self::FxpOpaqueChunk => FourCc(FXP_CHUNK_MAGIC),
            Self::FxbParameters => FourCc(FXB_PARAM_MAGIC),
            Self::FxbOpaqueChunk => FourCc(FXB_CHUNK_MAGIC),
        }
    }

    pub fn is_bank(self) -> bool {
        matches!(self, Self::FxbParameters | Self::FxbOpaqueChunk)
    }

    pub fn is_opaque_chunk(self) -> bool {
        matches!(self, Self::FxpOpaqueChunk | Self::FxbOpaqueChunk)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct CodecLimits {
    pub max_total_bytes: usize,
    pub max_params_per_program: u32,
    pub max_programs_per_bank: u32,
    pub max_chunk_bytes: usize,
    pub strict_byte_size: bool,
    pub allow_non_unit_params: bool,
    pub require_zero_reserved: bool,
    pub reject_trailing_bytes: bool,
}

impl Default for CodecLimits {
    fn default() -> Self {
        Self {
            max_total_bytes: 64 * 1024 * 1024,
            max_params_per_program: 16_384,
            max_programs_per_bank: 1_024,
            max_chunk_bytes: 32 * 1024 * 1024,
            strict_byte_size: true,
            allow_non_unit_params: false,
            require_zero_reserved: false,
            reject_trailing_bytes: true,
        }
    }
}

impl CodecLimits {
    pub fn strict() -> Self {
        Self {
            require_zero_reserved: true,
            ..Self::default()
        }
    }

    pub fn lenient() -> Self {
        Self {
            strict_byte_size: false,
            allow_non_unit_params: true,
            require_zero_reserved: false,
            reject_trailing_bytes: false,
            ..Self::default()
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum CodecError {
    InputTooShort {
        minimum: usize,
        actual: usize,
    },
    ExceedsSizeLimit {
        limit: usize,
        actual: usize,
    },
    InvalidOuterMagic {
        actual: FourCc,
    },
    InvalidFxMagic {
        actual: FourCc,
    },
    UnsupportedFormatVersion {
        kind: PresetFormatKind,
        version: u32,
    },
    ByteSizeMismatch {
        declared: u32,
        actual: usize,
    },
    TrailingBytesDetected {
        consumed: usize,
        total: usize,
    },
    ParamCountExceedsLimit {
        limit: u32,
        actual: u32,
    },
    ProgramCountExceedsLimit {
        limit: u32,
        actual: u32,
    },
    ChunkSizeExceedsLimit {
        limit: usize,
        actual: usize,
    },
    TruncatedInput {
        offset: usize,
        needed: usize,
        available: usize,
    },
    NonFiniteParameter {
        param_index: usize,
    },
    ParameterOutOfRange {
        param_index: usize,
        bits: u32,
    },
    ProgramNameTooLong {
        max_bytes: usize,
        actual_bytes: usize,
    },
    ProgramNameContainsNul,
    CurrentProgramOutOfRange {
        current: u32,
        program_count: u32,
    },
    NonZeroReservedBytes {
        nonzero_count: usize,
    },
    EmbeddedProgramFailed {
        program_index: usize,
        reason: String,
    },
    BankPluginIdMismatch {
        bank_fx_id: FourCc,
        program_index: usize,
        program_fx_id: FourCc,
    },
    PayloadSizeOverflow,
    InvalidDocumentConversion {
        detail: String,
    },
    EmptyBank,
    DuplicateSlotIndex {
        slot_index: usize,
    },
}

impl fmt::Display for CodecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InputTooShort { minimum, actual } => {
                write!(
                    f,
                    "输入字节流过短：至少需要 {} 字节，实际仅 {} 字节",
                    minimum, actual
                )
            }
            Self::ExceedsSizeLimit { limit, actual } => {
                write!(
                    f,
                    "预设文件体积超出上限：允许最大 {} 字节，实际为 {} 字节",
                    limit, actual
                )
            }
            Self::InvalidOuterMagic { actual } => {
                write!(f, "外部块魔数无效：应为 CcnK，实际为 {}", actual)
            }
            Self::InvalidFxMagic { actual } => {
                write!(
                    f,
                    "预设子块魔数无效：应为 FxCk/FPCh/FxBk/FBCh，实际为 {}",
                    actual
                )
            }
            Self::UnsupportedFormatVersion { kind, version } => {
                write!(
                    f,
                    "不支持的预设格式版本：类型 {:?} 不接受版本号 {}",
                    kind, version
                )
            }
            Self::ByteSizeMismatch { declared, actual } => {
                write!(
                    f,
                    "块长度字段与实际载荷不符：头部声明 {} 字节，实际剩余 {} 字节",
                    declared, actual
                )
            }
            Self::TrailingBytesDetected { consumed, total } => {
                write!(
                    f,
                    "检测到未消费的尾部冗余字节：已解析 {} 字节，总计 {} 字节",
                    consumed, total
                )
            }
            Self::ParamCountExceedsLimit { limit, actual } => {
                write!(
                    f,
                    "参数数量超出安全上限：允许最大 {} 个，实际声明 {} 个",
                    limit, actual
                )
            }
            Self::ProgramCountExceedsLimit { limit, actual } => {
                write!(
                    f,
                    "预设库程序数量超出安全上限：允许最大 {} 个，实际声明 {} 个",
                    limit, actual
                )
            }
            Self::ChunkSizeExceedsLimit { limit, actual } => {
                write!(
                    f,
                    "不透明数据块体积超出安全上限：允许最大 {} 字节，实际声明 {} 字节",
                    limit, actual
                )
            }
            Self::TruncatedInput {
                offset,
                needed,
                available,
            } => {
                write!(
                    f,
                    "字节流在偏移 {} 处提前结束：需要读取 {} 字节，仅剩 {} 字节",
                    offset, needed, available
                )
            }
            Self::NonFiniteParameter { param_index } => {
                write!(
                    f,
                    "第 {} 号参数包含非有限浮点数（NaN 或无穷大）",
                    param_index
                )
            }
            Self::ParameterOutOfRange { param_index, bits } => {
                write!(
                    f,
                    "第 {} 号归一化参数超出 [0.0, 1.0] 范围（位模式 0x{:08X}）",
                    param_index, bits
                )
            }
            Self::ProgramNameTooLong {
                max_bytes,
                actual_bytes,
            } => {
                write!(
                    f,
                    "预设名称超出固定字节长度：最大 {} 字节，实际 {} 字节",
                    max_bytes, actual_bytes
                )
            }
            Self::ProgramNameContainsNul => {
                write!(f, "预设名称包含非法内部空字符")
            }
            Self::CurrentProgramOutOfRange {
                current,
                program_count,
            } => {
                write!(
                    f,
                    "当前选中程序索引越界：索引 {} 超出程序总数 {}",
                    current, program_count
                )
            }
            Self::NonZeroReservedBytes { nonzero_count } => {
                write!(
                    f,
                    "预设库保留区检测到 {} 个非零字节，违反严格保留区清零规范",
                    nonzero_count
                )
            }
            Self::EmbeddedProgramFailed {
                program_index,
                reason,
            } => {
                write!(
                    f,
                    "预设库第 {} 号内嵌程序解析失败：{}",
                    program_index, reason
                )
            }
            Self::BankPluginIdMismatch {
                bank_fx_id,
                program_index,
                program_fx_id,
            } => {
                write!(
                    f,
                    "预设库第 {} 号程序插件标识不匹配：库标识 {}，程序标识 {}",
                    program_index, bank_fx_id, program_fx_id
                )
            }
            Self::PayloadSizeOverflow => {
                write!(f, "载荷总字节数超出 32 位块长度上限")
            }
            Self::InvalidDocumentConversion { detail } => {
                write!(f, "预设文档转换失败：{}", detail)
            }
            Self::EmptyBank => {
                write!(f, "参数型预设库至少需要包含一个程序槽位")
            }
            Self::DuplicateSlotIndex { slot_index } => {
                write!(f, "预设库目录索引检测到重复槽位 {}", slot_index)
            }
        }
    }
}

impl Error for CodecError {}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PresetHeader {
    pub fx_id: FourCc,
    pub fx_version: u32,
    pub format_version: u32,
}

impl PresetHeader {
    pub fn new(fx_id: FourCc, fx_version: u32, format_version: u32) -> Self {
        Self {
            fx_id,
            fx_version,
            format_version,
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub enum FxpPayload {
    Parameters(Vec<f32>),
    OpaqueChunk(Vec<u8>),
}

impl FxpPayload {
    pub fn kind(&self) -> PresetFormatKind {
        match self {
            Self::Parameters(_) => PresetFormatKind::FxpParameters,
            Self::OpaqueChunk(_) => PresetFormatKind::FxpOpaqueChunk,
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct FxpProgram {
    pub header: PresetHeader,
    pub name: String,
    pub num_params: u32,
    pub payload: FxpPayload,
}

impl FxpProgram {
    pub fn from_parameters(
        fx_id: FourCc,
        fx_version: u32,
        name: impl Into<String>,
        params: Vec<f32>,
    ) -> Result<Self, CodecError> {
        let count = u32::try_from(params.len()).map_err(|_| CodecError::PayloadSizeOverflow)?;
        Ok(Self {
            header: PresetHeader::new(fx_id, fx_version, 1),
            name: name.into(),
            num_params: count,
            payload: FxpPayload::Parameters(params),
        })
    }

    pub fn from_opaque_chunk(
        fx_id: FourCc,
        fx_version: u32,
        name: impl Into<String>,
        num_params: u32,
        chunk: Vec<u8>,
    ) -> Self {
        Self {
            header: PresetHeader::new(fx_id, fx_version, 1),
            name: name.into(),
            num_params,
            payload: FxpPayload::OpaqueChunk(chunk),
        }
    }

    pub fn kind(&self) -> PresetFormatKind {
        self.payload.kind()
    }

    pub fn digest(&self) -> ChunkDigest {
        compute_fxp_digest(self)
    }
}

#[derive(Clone, PartialEq, Debug)]
pub enum FxbPayload {
    Programs(Vec<FxpProgram>),
    OpaqueChunk(Vec<u8>),
}

impl FxbPayload {
    pub fn kind(&self) -> PresetFormatKind {
        match self {
            Self::Programs(_) => PresetFormatKind::FxbParameters,
            Self::OpaqueChunk(_) => PresetFormatKind::FxbOpaqueChunk,
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct FxbBank {
    pub header: PresetHeader,
    pub num_programs: u32,
    pub current_program: u32,
    pub payload: FxbPayload,
    pub reserved_nonzero_bytes: usize,
}

impl FxbBank {
    pub fn from_programs(
        fx_id: FourCc,
        fx_version: u32,
        current_program: u32,
        programs: Vec<FxpProgram>,
    ) -> Result<Self, CodecError> {
        if programs.is_empty() {
            return Err(CodecError::EmptyBank);
        }
        let num_programs =
            u32::try_from(programs.len()).map_err(|_| CodecError::PayloadSizeOverflow)?;
        if current_program >= num_programs {
            return Err(CodecError::CurrentProgramOutOfRange {
                current: current_program,
                program_count: num_programs,
            });
        }
        for (idx, prog) in programs.iter().enumerate() {
            if prog.header.fx_id != fx_id {
                return Err(CodecError::BankPluginIdMismatch {
                    bank_fx_id: fx_id,
                    program_index: idx,
                    program_fx_id: prog.header.fx_id,
                });
            }
        }
        let format_version = if current_program > 0 { 2 } else { 1 };
        Ok(Self {
            header: PresetHeader::new(fx_id, fx_version, format_version),
            num_programs,
            current_program,
            payload: FxbPayload::Programs(programs),
            reserved_nonzero_bytes: 0,
        })
    }

    pub fn from_opaque_chunk(
        fx_id: FourCc,
        fx_version: u32,
        num_programs: u32,
        current_program: u32,
        chunk: Vec<u8>,
    ) -> Result<Self, CodecError> {
        if num_programs > 0 && current_program >= num_programs {
            return Err(CodecError::CurrentProgramOutOfRange {
                current: current_program,
                program_count: num_programs,
            });
        }
        let format_version = if current_program > 0 { 2 } else { 1 };
        Ok(Self {
            header: PresetHeader::new(fx_id, fx_version, format_version),
            num_programs,
            current_program,
            payload: FxbPayload::OpaqueChunk(chunk),
            reserved_nonzero_bytes: 0,
        })
    }

    pub fn kind(&self) -> PresetFormatKind {
        self.payload.kind()
    }

    pub fn extract_program(&self, index: usize) -> Result<FxpProgram, CodecError> {
        match &self.payload {
            FxbPayload::Programs(list) => {
                list.get(index)
                    .cloned()
                    .ok_or_else(|| CodecError::CurrentProgramOutOfRange {
                        current: match u32::try_from(index) {
                            Ok(v) => v,
                            Err(_) => u32::MAX,
                        },
                        program_count: self.num_programs,
                    })
            }
            FxbPayload::OpaqueChunk(_) => Err(CodecError::InvalidDocumentConversion {
                detail: String::from("不透明块格式预设库不支持直接按槽位提取单个 FXP 程序"),
            }),
        }
    }

    pub fn digest(&self) -> ChunkDigest {
        compute_fxb_digest(self)
    }
}

#[derive(Clone, PartialEq, Debug)]
pub enum PresetDocument {
    Program(FxpProgram),
    Bank(FxbBank),
}

impl PresetDocument {
    pub fn kind(&self) -> PresetFormatKind {
        match self {
            Self::Program(p) => p.kind(),
            Self::Bank(b) => b.kind(),
        }
    }

    pub fn fx_id(&self) -> FourCc {
        match self {
            Self::Program(p) => p.header.fx_id,
            Self::Bank(b) => b.header.fx_id,
        }
    }

    pub fn fx_version(&self) -> u32 {
        match self {
            Self::Program(p) => p.header.fx_version,
            Self::Bank(b) => b.header.fx_version,
        }
    }

    pub fn digest(&self) -> ChunkDigest {
        match self {
            Self::Program(p) => p.digest(),
            Self::Bank(b) => b.digest(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct ChunkDigest {
    pub kind: PresetFormatKind,
    pub fnv1a_64: u64,
    pub payload_bytes: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CompatibilityLevel {
    ExactMatch,
    VersionUpgrade,
    VersionDowngrade,
    PluginIdMismatch,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ParamCountAction {
    Exact,
    Truncate { excess: usize },
    PadWithDefaults { missing: usize },
    OpaquePassThrough,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CompatibilityReport {
    pub level: CompatibilityLevel,
    pub param_action: ParamCountAction,
    pub source_fx_id: FourCc,
    pub target_fx_id: FourCc,
    pub source_version: u32,
    pub target_version: u32,
    pub summary: String,
}

#[derive(Clone, PartialEq, Debug)]
pub struct ParameterDelta {
    pub index: usize,
    pub before: f32,
    pub after: f32,
    pub abs_diff: f32,
}

#[derive(Clone, PartialEq, Debug)]
pub struct ProgramDiff {
    pub name_changed: Option<(String, String)>,
    pub fx_id_changed: Option<(FourCc, FourCc)>,
    pub fx_version_changed: Option<(u32, u32)>,
    pub kind_changed: Option<(PresetFormatKind, PresetFormatKind)>,
    pub param_deltas: Vec<ParameterDelta>,
    pub param_count_changed: Option<(usize, usize)>,
    pub chunk_changed: bool,
}

impl ProgramDiff {
    pub fn is_empty(&self) -> bool {
        self.name_changed.is_none()
            && self.fx_id_changed.is_none()
            && self.fx_version_changed.is_none()
            && self.kind_changed.is_none()
            && self.param_deltas.is_empty()
            && self.param_count_changed.is_none()
            && !self.chunk_changed
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct BankDiff {
    pub fx_id_changed: Option<(FourCc, FourCc)>,
    pub fx_version_changed: Option<(u32, u32)>,
    pub current_program_changed: Option<(u32, u32)>,
    pub added_slots: BTreeSet<usize>,
    pub removed_slots: BTreeSet<usize>,
    pub modified_slots: BTreeMap<usize, ProgramDiff>,
    pub chunk_changed: bool,
}

impl BankDiff {
    pub fn is_empty(&self) -> bool {
        self.fx_id_changed.is_none()
            && self.fx_version_changed.is_none()
            && self.current_program_changed.is_none()
            && self.added_slots.is_empty()
            && self.removed_slots.is_empty()
            && self.modified_slots.is_empty()
            && !self.chunk_changed
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct BankCatalogEntry {
    pub slot_index: usize,
    pub name: String,
    pub kind: PresetFormatKind,
    pub num_params: u32,
    pub digest: ChunkDigest,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct BankCatalogIndex {
    pub fx_id: FourCc,
    pub fx_version: u32,
    pub by_slot: BTreeMap<usize, BankCatalogEntry>,
    pub by_name: BTreeMap<String, Vec<usize>>,
    pub by_digest: BTreeMap<ChunkDigest, Vec<usize>>,
}

impl BankCatalogIndex {
    pub fn build_from_bank(bank: &FxbBank) -> Result<Self, CodecError> {
        let programs = match &bank.payload {
            FxbPayload::Programs(list) => list,
            FxbPayload::OpaqueChunk(_) => {
                return Err(CodecError::InvalidDocumentConversion {
                    detail: String::from("不透明块格式预设库无法构建槽位级目录索引"),
                });
            }
        };
        let mut by_slot = BTreeMap::new();
        let mut by_name: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        let mut by_digest: BTreeMap<ChunkDigest, Vec<usize>> = BTreeMap::new();
        for (slot_index, prog) in programs.iter().enumerate() {
            let digest = prog.digest();
            let entry = BankCatalogEntry {
                slot_index,
                name: prog.name.clone(),
                kind: prog.kind(),
                num_params: prog.num_params,
                digest,
            };
            if by_slot.insert(slot_index, entry).is_some() {
                return Err(CodecError::DuplicateSlotIndex { slot_index });
            }
            by_name
                .entry(prog.name.trim().to_ascii_lowercase())
                .or_default()
                .push(slot_index);
            by_digest.entry(digest).or_default().push(slot_index);
        }
        Ok(Self {
            fx_id: bank.header.fx_id,
            fx_version: bank.header.fx_version,
            by_slot,
            by_name,
            by_digest,
        })
    }

    pub fn duplicate_digest_groups(&self) -> Vec<(ChunkDigest, Vec<usize>)> {
        self.by_digest
            .iter()
            .filter(|(_, slots)| slots.len() > 1)
            .map(|(digest, slots)| (*digest, slots.clone()))
            .collect()
    }

    pub fn find_slots_by_name(&self, query: &str) -> Vec<usize> {
        let key = query.trim().to_ascii_lowercase();
        match self.by_name.get(&key) {
            Some(v) => v.clone(),
            None => Vec::new(),
        }
    }

    pub fn unique_program_count(&self) -> usize {
        self.by_digest.len()
    }
}

pub fn decode_document(bytes: &[u8], limits: &CodecLimits) -> Result<PresetDocument, CodecError> {
    if bytes.len() > limits.max_total_bytes {
        return Err(CodecError::ExceedsSizeLimit {
            limit: limits.max_total_bytes,
            actual: bytes.len(),
        });
    }
    if bytes.len() < COMMON_HEADER_BYTES {
        return Err(CodecError::InputTooShort {
            minimum: COMMON_HEADER_BYTES,
            actual: bytes.len(),
        });
    }
    let outer = read_fourcc(bytes, 0)?;
    if outer.0 != OUTER_MAGIC {
        return Err(CodecError::InvalidOuterMagic { actual: outer });
    }
    let declared_byte_size = read_u32_be(bytes, 4)?;
    let actual_remaining = bytes.len() - 8;
    if limits.strict_byte_size && usize::try_from(declared_byte_size).ok() != Some(actual_remaining)
    {
        return Err(CodecError::ByteSizeMismatch {
            declared: declared_byte_size,
            actual: actual_remaining,
        });
    }
    let fx_magic = read_fourcc(bytes, 8)?;
    let kind = PresetFormatKind::from_fx_magic(fx_magic)
        .ok_or(CodecError::InvalidFxMagic { actual: fx_magic })?;

    let (doc, consumed) = match kind {
        PresetFormatKind::FxpParameters | PresetFormatKind::FxpOpaqueChunk => {
            let (prog, used) = decode_fxp_at(bytes, 0, limits)?;
            (PresetDocument::Program(prog), used)
        }
        PresetFormatKind::FxbParameters | PresetFormatKind::FxbOpaqueChunk => {
            let (bank, used) = decode_fxb_at(bytes, 0, limits)?;
            (PresetDocument::Bank(bank), used)
        }
    };

    if limits.reject_trailing_bytes && consumed != bytes.len() {
        return Err(CodecError::TrailingBytesDetected {
            consumed,
            total: bytes.len(),
        });
    }
    Ok(doc)
}

pub fn decode_fxp(bytes: &[u8], limits: &CodecLimits) -> Result<FxpProgram, CodecError> {
    match decode_document(bytes, limits)? {
        PresetDocument::Program(prog) => Ok(prog),
        PresetDocument::Bank(_) => Err(CodecError::InvalidDocumentConversion {
            detail: String::from("输入内容为 FXB 预设库，无法作为单个 FXP 程序解码"),
        }),
    }
}

pub fn decode_fxb(bytes: &[u8], limits: &CodecLimits) -> Result<FxbBank, CodecError> {
    match decode_document(bytes, limits)? {
        PresetDocument::Bank(bank) => Ok(bank),
        PresetDocument::Program(_) => Err(CodecError::InvalidDocumentConversion {
            detail: String::from("输入内容为单个 FXP 程序，无法作为 FXB 预设库解码"),
        }),
    }
}

pub fn encode_document(doc: &PresetDocument, limits: &CodecLimits) -> Result<Vec<u8>, CodecError> {
    match doc {
        PresetDocument::Program(prog) => encode_fxp(prog, limits),
        PresetDocument::Bank(bank) => encode_fxb(bank, limits),
    }
}

pub fn encode_fxp(program: &FxpProgram, limits: &CodecLimits) -> Result<Vec<u8>, CodecError> {
    if program.header.format_version != 1 {
        return Err(CodecError::UnsupportedFormatVersion {
            kind: program.kind(),
            version: program.header.format_version,
        });
    }
    if program.num_params > limits.max_params_per_program {
        return Err(CodecError::ParamCountExceedsLimit {
            limit: limits.max_params_per_program,
            actual: program.num_params,
        });
    }
    let name_buf = encode_program_name(&program.name)?;
    let mut body = Vec::new();
    body.extend_from_slice(program.kind().to_fx_magic().as_bytes());
    body.extend_from_slice(&program.header.format_version.to_be_bytes());
    body.extend_from_slice(program.header.fx_id.as_bytes());
    body.extend_from_slice(&program.header.fx_version.to_be_bytes());

    match &program.payload {
        FxpPayload::Parameters(params) => {
            let count = u32::try_from(params.len()).map_err(|_| CodecError::PayloadSizeOverflow)?;
            if count > limits.max_params_per_program {
                return Err(CodecError::ParamCountExceedsLimit {
                    limit: limits.max_params_per_program,
                    actual: count,
                });
            }
            body.extend_from_slice(&count.to_be_bytes());
            body.extend_from_slice(&name_buf);
            for (idx, val) in params.iter().enumerate() {
                validate_parameter_value(idx, *val, limits)?;
                body.extend_from_slice(&val.to_be_bytes());
            }
        }
        FxpPayload::OpaqueChunk(chunk) => {
            if chunk.len() > limits.max_chunk_bytes {
                return Err(CodecError::ChunkSizeExceedsLimit {
                    limit: limits.max_chunk_bytes,
                    actual: chunk.len(),
                });
            }
            let chunk_len =
                u32::try_from(chunk.len()).map_err(|_| CodecError::PayloadSizeOverflow)?;
            body.extend_from_slice(&program.num_params.to_be_bytes());
            body.extend_from_slice(&name_buf);
            body.extend_from_slice(&chunk_len.to_be_bytes());
            body.extend_from_slice(chunk);
        }
    }

    wrap_outer_chunk(body, limits)
}

pub fn encode_fxb(bank: &FxbBank, limits: &CodecLimits) -> Result<Vec<u8>, CodecError> {
    let kind = bank.kind();
    if bank.header.format_version != 1 && bank.header.format_version != 2 {
        return Err(CodecError::UnsupportedFormatVersion {
            kind,
            version: bank.header.format_version,
        });
    }
    if bank.num_programs > limits.max_programs_per_bank {
        return Err(CodecError::ProgramCountExceedsLimit {
            limit: limits.max_programs_per_bank,
            actual: bank.num_programs,
        });
    }
    if bank.num_programs > 0 && bank.current_program >= bank.num_programs {
        return Err(CodecError::CurrentProgramOutOfRange {
            current: bank.current_program,
            program_count: bank.num_programs,
        });
    }

    let mut body = Vec::new();
    body.extend_from_slice(kind.to_fx_magic().as_bytes());
    body.extend_from_slice(&bank.header.format_version.to_be_bytes());
    body.extend_from_slice(bank.header.fx_id.as_bytes());
    body.extend_from_slice(&bank.header.fx_version.to_be_bytes());

    match &bank.payload {
        FxbPayload::Programs(programs) => {
            if programs.is_empty() {
                return Err(CodecError::EmptyBank);
            }
            let count =
                u32::try_from(programs.len()).map_err(|_| CodecError::PayloadSizeOverflow)?;
            if count > limits.max_programs_per_bank {
                return Err(CodecError::ProgramCountExceedsLimit {
                    limit: limits.max_programs_per_bank,
                    actual: count,
                });
            }
            if bank.current_program >= count {
                return Err(CodecError::CurrentProgramOutOfRange {
                    current: bank.current_program,
                    program_count: count,
                });
            }
            body.extend_from_slice(&count.to_be_bytes());
            write_fxb_reserved(&mut body, bank.header.format_version, bank.current_program);
            for (idx, prog) in programs.iter().enumerate() {
                if prog.header.fx_id != bank.header.fx_id {
                    return Err(CodecError::BankPluginIdMismatch {
                        bank_fx_id: bank.header.fx_id,
                        program_index: idx,
                        program_fx_id: prog.header.fx_id,
                    });
                }
                let encoded =
                    encode_fxp(prog, limits).map_err(|err| CodecError::EmbeddedProgramFailed {
                        program_index: idx,
                        reason: err.to_string(),
                    })?;
                body.extend_from_slice(&encoded);
            }
        }
        FxbPayload::OpaqueChunk(chunk) => {
            if chunk.len() > limits.max_chunk_bytes {
                return Err(CodecError::ChunkSizeExceedsLimit {
                    limit: limits.max_chunk_bytes,
                    actual: chunk.len(),
                });
            }
            let chunk_len =
                u32::try_from(chunk.len()).map_err(|_| CodecError::PayloadSizeOverflow)?;
            body.extend_from_slice(&bank.num_programs.to_be_bytes());
            write_fxb_reserved(&mut body, bank.header.format_version, bank.current_program);
            body.extend_from_slice(&chunk_len.to_be_bytes());
            body.extend_from_slice(chunk);
        }
    }

    wrap_outer_chunk(body, limits)
}

pub fn assess_plugin_compatibility(
    doc: &PresetDocument,
    target_fx_id: FourCc,
    target_fx_version: u32,
    target_param_count: usize,
) -> CompatibilityReport {
    let source_fx_id = doc.fx_id();
    let source_version = doc.fx_version();
    let level = if source_fx_id != target_fx_id {
        CompatibilityLevel::PluginIdMismatch
    } else if source_version == target_fx_version {
        CompatibilityLevel::ExactMatch
    } else if source_version < target_fx_version {
        CompatibilityLevel::VersionUpgrade
    } else {
        CompatibilityLevel::VersionDowngrade
    };

    let param_action = match doc {
        PresetDocument::Program(prog) => match &prog.payload {
            FxpPayload::Parameters(values) => {
                if values.len() == target_param_count {
                    ParamCountAction::Exact
                } else if values.len() > target_param_count {
                    ParamCountAction::Truncate {
                        excess: values.len() - target_param_count,
                    }
                } else {
                    ParamCountAction::PadWithDefaults {
                        missing: target_param_count - values.len(),
                    }
                }
            }
            FxpPayload::OpaqueChunk(_) => ParamCountAction::OpaquePassThrough,
        },
        PresetDocument::Bank(bank) => match &bank.payload {
            FxbPayload::Programs(list) => match list.first() {
                Some(first) => match &first.payload {
                    FxpPayload::Parameters(values) => {
                        if values.len() == target_param_count {
                            ParamCountAction::Exact
                        } else if values.len() > target_param_count {
                            ParamCountAction::Truncate {
                                excess: values.len() - target_param_count,
                            }
                        } else {
                            ParamCountAction::PadWithDefaults {
                                missing: target_param_count - values.len(),
                            }
                        }
                    }
                    FxpPayload::OpaqueChunk(_) => ParamCountAction::OpaquePassThrough,
                },
                None => ParamCountAction::OpaquePassThrough,
            },
            FxbPayload::OpaqueChunk(_) => ParamCountAction::OpaquePassThrough,
        },
    };

    let summary = match level {
        CompatibilityLevel::ExactMatch => String::from("插件标识与版本号完全一致，可直接加载"),
        CompatibilityLevel::VersionUpgrade => {
            format!(
                "目标插件版本（{}）高于预设版本（{}），建议执行向前兼容迁移",
                target_fx_version, source_version
            )
        }
        CompatibilityLevel::VersionDowngrade => {
            format!(
                "目标插件版本（{}）低于预设版本（{}），加载时可能丢失高版本参数",
                target_fx_version, source_version
            )
        }
        CompatibilityLevel::PluginIdMismatch => {
            format!(
                "插件标识不匹配：预设归属 {}，当前插件为 {}",
                source_fx_id, target_fx_id
            )
        }
    };

    CompatibilityReport {
        level,
        param_action,
        source_fx_id,
        target_fx_id,
        source_version,
        target_version: target_fx_version,
        summary,
    }
}

pub fn reconcile_program_parameters(
    program: &FxpProgram,
    target_param_count: usize,
    default_values: &[f32],
    limits: &CodecLimits,
) -> Result<FxpProgram, CodecError> {
    match &program.payload {
        FxpPayload::OpaqueChunk(_) => Err(CodecError::InvalidDocumentConversion {
            detail: String::from("不透明块预设无法执行参数槽位裁剪或补齐"),
        }),
        FxpPayload::Parameters(existing) => {
            let target_u32 =
                u32::try_from(target_param_count).map_err(|_| CodecError::PayloadSizeOverflow)?;
            if target_u32 > limits.max_params_per_program {
                return Err(CodecError::ParamCountExceedsLimit {
                    limit: limits.max_params_per_program,
                    actual: target_u32,
                });
            }
            let mut next = Vec::with_capacity(target_param_count);
            for idx in 0..target_param_count {
                let val = if let Some(v) = existing.get(idx) {
                    *v
                } else if let Some(d) = default_values.get(idx) {
                    *d
                } else {
                    0.0_f32
                };
                validate_parameter_value(idx, val, limits)?;
                next.push(val);
            }
            Ok(FxpProgram {
                header: program.header,
                name: program.name.clone(),
                num_params: target_u32,
                payload: FxpPayload::Parameters(next),
            })
        }
    }
}

pub fn diff_programs(before: &FxpProgram, after: &FxpProgram, epsilon: f32) -> ProgramDiff {
    let eps = if epsilon.is_finite() && epsilon >= 0.0 {
        epsilon
    } else {
        0.0
    };
    let name_changed = if before.name != after.name {
        Some((before.name.clone(), after.name.clone()))
    } else {
        None
    };
    let fx_id_changed = if before.header.fx_id != after.header.fx_id {
        Some((before.header.fx_id, after.header.fx_id))
    } else {
        None
    };
    let fx_version_changed = if before.header.fx_version != after.header.fx_version {
        Some((before.header.fx_version, after.header.fx_version))
    } else {
        None
    };
    let kind_changed = if before.kind() != after.kind() {
        Some((before.kind(), after.kind()))
    } else {
        None
    };

    let mut param_deltas = Vec::new();
    let mut param_count_changed = None;
    let mut chunk_changed = false;

    match (&before.payload, &after.payload) {
        (FxpPayload::Parameters(lhs), FxpPayload::Parameters(rhs)) => {
            if lhs.len() != rhs.len() {
                param_count_changed = Some((lhs.len(), rhs.len()));
            }
            let shared = lhs.len().min(rhs.len());
            for idx in 0..shared {
                let diff = (rhs[idx] - lhs[idx]).abs();
                if diff > eps {
                    param_deltas.push(ParameterDelta {
                        index: idx,
                        before: lhs[idx],
                        after: rhs[idx],
                        abs_diff: diff,
                    });
                }
            }
        }
        (FxpPayload::OpaqueChunk(lhs), FxpPayload::OpaqueChunk(rhs)) => {
            chunk_changed = lhs != rhs;
        }
        _ => {
            chunk_changed = true;
        }
    }

    ProgramDiff {
        name_changed,
        fx_id_changed,
        fx_version_changed,
        kind_changed,
        param_deltas,
        param_count_changed,
        chunk_changed,
    }
}

pub fn diff_banks(before: &FxbBank, after: &FxbBank, epsilon: f32) -> BankDiff {
    let fx_id_changed = if before.header.fx_id != after.header.fx_id {
        Some((before.header.fx_id, after.header.fx_id))
    } else {
        None
    };
    let fx_version_changed = if before.header.fx_version != after.header.fx_version {
        Some((before.header.fx_version, after.header.fx_version))
    } else {
        None
    };
    let current_program_changed = if before.current_program != after.current_program {
        Some((before.current_program, after.current_program))
    } else {
        None
    };

    let mut added_slots = BTreeSet::new();
    let mut removed_slots = BTreeSet::new();
    let mut modified_slots = BTreeMap::new();
    let mut chunk_changed = false;

    match (&before.payload, &after.payload) {
        (FxbPayload::Programs(lhs), FxbPayload::Programs(rhs)) => {
            let shared = lhs.len().min(rhs.len());
            for idx in 0..shared {
                let d = diff_programs(&lhs[idx], &rhs[idx], epsilon);
                if !d.is_empty() {
                    modified_slots.insert(idx, d);
                }
            }
            for idx in shared..rhs.len() {
                added_slots.insert(idx);
            }
            for idx in shared..lhs.len() {
                removed_slots.insert(idx);
            }
        }
        (FxbPayload::OpaqueChunk(lhs), FxbPayload::OpaqueChunk(rhs)) => {
            chunk_changed = lhs != rhs;
        }
        _ => {
            chunk_changed = true;
        }
    }

    BankDiff {
        fx_id_changed,
        fx_version_changed,
        current_program_changed,
        added_slots,
        removed_slots,
        modified_slots,
        chunk_changed,
    }
}

fn decode_fxp_at(
    bytes: &[u8],
    offset: usize,
    limits: &CodecLimits,
) -> Result<(FxpProgram, usize), CodecError> {
    if bytes.len().saturating_sub(offset) < FXP_HEADER_BYTES {
        return Err(CodecError::TruncatedInput {
            offset,
            needed: FXP_HEADER_BYTES,
            available: bytes.len().saturating_sub(offset),
        });
    }
    let outer = read_fourcc(bytes, offset)?;
    if outer.0 != OUTER_MAGIC {
        return Err(CodecError::InvalidOuterMagic { actual: outer });
    }
    let declared_size = read_u32_be(bytes, offset + 4)?;
    let fx_magic = read_fourcc(bytes, offset + 8)?;
    let kind = PresetFormatKind::from_fx_magic(fx_magic)
        .ok_or(CodecError::InvalidFxMagic { actual: fx_magic })?;
    if kind.is_bank() {
        return Err(CodecError::InvalidFxMagic { actual: fx_magic });
    }
    let format_version = read_u32_be(bytes, offset + 12)?;
    if format_version != 1 {
        return Err(CodecError::UnsupportedFormatVersion {
            kind,
            version: format_version,
        });
    }
    let fx_id = read_fourcc(bytes, offset + 16)?;
    let fx_version = read_u32_be(bytes, offset + 20)?;
    let num_params = read_u32_be(bytes, offset + 24)?;
    if num_params > limits.max_params_per_program {
        return Err(CodecError::ParamCountExceedsLimit {
            limit: limits.max_params_per_program,
            actual: num_params,
        });
    }
    let name_slice = read_slice(bytes, offset + 28, PROGRAM_NAME_BYTES)?;
    let name = decode_program_name(name_slice);

    let (payload, end_offset) = match kind {
        PresetFormatKind::FxpParameters => {
            let count = usize::try_from(num_params).map_err(|_| CodecError::PayloadSizeOverflow)?;
            let param_bytes = count
                .checked_mul(4)
                .ok_or(CodecError::PayloadSizeOverflow)?;
            let start = offset + FXP_HEADER_BYTES;
            let raw = read_slice(bytes, start, param_bytes)?;
            let mut params = Vec::with_capacity(count);
            for idx in 0..count {
                let pos = idx * 4;
                let bits = u32::from_be_bytes([raw[pos], raw[pos + 1], raw[pos + 2], raw[pos + 3]]);
                let val = f32::from_bits(bits);
                validate_parameter_value(idx, val, limits)?;
                params.push(val);
            }
            (FxpPayload::Parameters(params), start + param_bytes)
        }
        PresetFormatKind::FxpOpaqueChunk => {
            let size_offset = offset + FXP_HEADER_BYTES;
            let chunk_size_u32 = read_u32_be(bytes, size_offset)?;
            let chunk_size =
                usize::try_from(chunk_size_u32).map_err(|_| CodecError::PayloadSizeOverflow)?;
            if chunk_size > limits.max_chunk_bytes {
                return Err(CodecError::ChunkSizeExceedsLimit {
                    limit: limits.max_chunk_bytes,
                    actual: chunk_size,
                });
            }
            let data_start = size_offset + 4;
            let raw = read_slice(bytes, data_start, chunk_size)?;
            (
                FxpPayload::OpaqueChunk(raw.to_vec()),
                data_start + chunk_size,
            )
        }
        PresetFormatKind::FxbParameters | PresetFormatKind::FxbOpaqueChunk => {
            return Err(CodecError::InvalidFxMagic { actual: fx_magic });
        }
    };

    let frame_body_len = end_offset - (offset + 8);
    if limits.strict_byte_size && usize::try_from(declared_size).ok() != Some(frame_body_len) {
        return Err(CodecError::ByteSizeMismatch {
            declared: declared_size,
            actual: frame_body_len,
        });
    }

    let program = FxpProgram {
        header: PresetHeader::new(fx_id, fx_version, format_version),
        name,
        num_params,
        payload,
    };
    Ok((program, end_offset))
}

fn decode_fxb_at(
    bytes: &[u8],
    offset: usize,
    limits: &CodecLimits,
) -> Result<(FxbBank, usize), CodecError> {
    if bytes.len().saturating_sub(offset) < FXB_HEADER_BYTES {
        return Err(CodecError::TruncatedInput {
            offset,
            needed: FXB_HEADER_BYTES,
            available: bytes.len().saturating_sub(offset),
        });
    }
    let fx_magic = read_fourcc(bytes, offset + 8)?;
    let kind = PresetFormatKind::from_fx_magic(fx_magic)
        .ok_or(CodecError::InvalidFxMagic { actual: fx_magic })?;
    let format_version = read_u32_be(bytes, offset + 12)?;
    if format_version != 1 && format_version != 2 {
        return Err(CodecError::UnsupportedFormatVersion {
            kind,
            version: format_version,
        });
    }
    let fx_id = read_fourcc(bytes, offset + 16)?;
    let fx_version = read_u32_be(bytes, offset + 20)?;
    let num_programs = read_u32_be(bytes, offset + 24)?;
    if num_programs > limits.max_programs_per_bank {
        return Err(CodecError::ProgramCountExceedsLimit {
            limit: limits.max_programs_per_bank,
            actual: num_programs,
        });
    }

    let (current_program, reserved_slice) = if format_version >= 2 {
        let cur = read_u32_be(bytes, offset + 28)?;
        let res = read_slice(bytes, offset + 32, FXB_RESERVED_BYTES - 4)?;
        (cur, res)
    } else {
        let res = read_slice(bytes, offset + 28, FXB_RESERVED_BYTES)?;
        (0, res)
    };

    if num_programs > 0 && current_program >= num_programs {
        return Err(CodecError::CurrentProgramOutOfRange {
            current: current_program,
            program_count: num_programs,
        });
    }

    let reserved_nonzero_bytes = reserved_slice.iter().filter(|b| **b != 0).count();
    if limits.require_zero_reserved && reserved_nonzero_bytes > 0 {
        return Err(CodecError::NonZeroReservedBytes {
            nonzero_count: reserved_nonzero_bytes,
        });
    }

    let (payload, end_offset) = match kind {
        PresetFormatKind::FxbParameters => {
            let count =
                usize::try_from(num_programs).map_err(|_| CodecError::PayloadSizeOverflow)?;
            if count == 0 {
                return Err(CodecError::EmptyBank);
            }
            let mut cursor = offset + FXB_HEADER_BYTES;
            let mut programs = Vec::with_capacity(count);
            for idx in 0..count {
                let (prog, next_cursor) = decode_fxp_at(bytes, cursor, limits).map_err(|err| {
                    CodecError::EmbeddedProgramFailed {
                        program_index: idx,
                        reason: err.to_string(),
                    }
                })?;
                if prog.header.fx_id != fx_id {
                    return Err(CodecError::BankPluginIdMismatch {
                        bank_fx_id: fx_id,
                        program_index: idx,
                        program_fx_id: prog.header.fx_id,
                    });
                }
                programs.push(prog);
                cursor = next_cursor;
            }
            (FxbPayload::Programs(programs), cursor)
        }
        PresetFormatKind::FxbOpaqueChunk => {
            let size_offset = offset + FXB_HEADER_BYTES;
            let chunk_size_u32 = read_u32_be(bytes, size_offset)?;
            let chunk_size =
                usize::try_from(chunk_size_u32).map_err(|_| CodecError::PayloadSizeOverflow)?;
            if chunk_size > limits.max_chunk_bytes {
                return Err(CodecError::ChunkSizeExceedsLimit {
                    limit: limits.max_chunk_bytes,
                    actual: chunk_size,
                });
            }
            let data_start = size_offset + 4;
            let raw = read_slice(bytes, data_start, chunk_size)?;
            (
                FxbPayload::OpaqueChunk(raw.to_vec()),
                data_start + chunk_size,
            )
        }
        PresetFormatKind::FxpParameters | PresetFormatKind::FxpOpaqueChunk => {
            return Err(CodecError::InvalidFxMagic { actual: fx_magic });
        }
    };

    let bank = FxbBank {
        header: PresetHeader::new(fx_id, fx_version, format_version),
        num_programs,
        current_program,
        payload,
        reserved_nonzero_bytes,
    };
    Ok((bank, end_offset))
}

fn wrap_outer_chunk(body: Vec<u8>, limits: &CodecLimits) -> Result<Vec<u8>, CodecError> {
    let total = body
        .len()
        .checked_add(8)
        .ok_or(CodecError::PayloadSizeOverflow)?;
    if total > limits.max_total_bytes {
        return Err(CodecError::ExceedsSizeLimit {
            limit: limits.max_total_bytes,
            actual: total,
        });
    }
    let body_len = u32::try_from(body.len()).map_err(|_| CodecError::PayloadSizeOverflow)?;
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(&OUTER_MAGIC);
    out.extend_from_slice(&body_len.to_be_bytes());
    out.extend_from_slice(&body);
    Ok(out)
}

fn write_fxb_reserved(body: &mut Vec<u8>, format_version: u32, current_program: u32) {
    if format_version >= 2 {
        body.extend_from_slice(&current_program.to_be_bytes());
        body.resize(body.len() + (FXB_RESERVED_BYTES - 4), 0);
    } else {
        body.resize(body.len() + FXB_RESERVED_BYTES, 0);
    }
}

fn validate_parameter_value(
    param_index: usize,
    value: f32,
    limits: &CodecLimits,
) -> Result<(), CodecError> {
    if !value.is_finite() {
        return Err(CodecError::NonFiniteParameter { param_index });
    }
    if !limits.allow_non_unit_params && !(0.0..=1.0).contains(&value) {
        return Err(CodecError::ParameterOutOfRange {
            param_index,
            bits: value.to_bits(),
        });
    }
    Ok(())
}

fn encode_program_name(name: &str) -> Result<[u8; PROGRAM_NAME_BYTES], CodecError> {
    let raw = name.as_bytes();
    if raw.contains(&0) {
        return Err(CodecError::ProgramNameContainsNul);
    }
    if raw.len() > PROGRAM_NAME_BYTES {
        return Err(CodecError::ProgramNameTooLong {
            max_bytes: PROGRAM_NAME_BYTES,
            actual_bytes: raw.len(),
        });
    }
    let mut buf = [0_u8; PROGRAM_NAME_BYTES];
    buf[..raw.len()].copy_from_slice(raw);
    Ok(buf)
}

fn decode_program_name(raw: &[u8]) -> String {
    let end = match raw.iter().position(|b| *b == 0) {
        Some(pos) => pos,
        None => raw.len(),
    };
    String::from_utf8_lossy(&raw[..end]).into_owned()
}

fn read_slice(bytes: &[u8], offset: usize, len: usize) -> Result<&[u8], CodecError> {
    let end = offset
        .checked_add(len)
        .ok_or(CodecError::PayloadSizeOverflow)?;
    if end > bytes.len() {
        return Err(CodecError::TruncatedInput {
            offset,
            needed: len,
            available: bytes.len().saturating_sub(offset),
        });
    }
    Ok(&bytes[offset..end])
}

fn read_fourcc(bytes: &[u8], offset: usize) -> Result<FourCc, CodecError> {
    let slice = read_slice(bytes, offset, 4)?;
    Ok(FourCc([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_u32_be(bytes: &[u8], offset: usize) -> Result<u32, CodecError> {
    let slice = read_slice(bytes, offset, 4)?;
    Ok(u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn fnv1a_update(mut hash: u64, data: &[u8]) -> u64 {
    for b in data {
        hash ^= u64::from(*b);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

fn compute_fxp_digest(program: &FxpProgram) -> ChunkDigest {
    let mut h = FNV1A_OFFSET_BASIS;
    h = fnv1a_update(h, program.kind().to_fx_magic().as_bytes());
    h = fnv1a_update(h, program.header.fx_id.as_bytes());
    h = fnv1a_update(h, &program.header.fx_version.to_be_bytes());
    h = fnv1a_update(h, &program.num_params.to_be_bytes());
    let payload_bytes = match &program.payload {
        FxpPayload::Parameters(params) => {
            for val in params {
                let normalized = if *val == 0.0 { 0.0_f32 } else { *val };
                h = fnv1a_update(h, &normalized.to_be_bytes());
            }
            params.len() * 4
        }
        FxpPayload::OpaqueChunk(chunk) => {
            h = fnv1a_update(h, chunk);
            chunk.len()
        }
    };
    ChunkDigest {
        kind: program.kind(),
        fnv1a_64: h,
        payload_bytes,
    }
}

fn compute_fxb_digest(bank: &FxbBank) -> ChunkDigest {
    let mut h = FNV1A_OFFSET_BASIS;
    h = fnv1a_update(h, bank.kind().to_fx_magic().as_bytes());
    h = fnv1a_update(h, bank.header.fx_id.as_bytes());
    h = fnv1a_update(h, &bank.header.fx_version.to_be_bytes());
    h = fnv1a_update(h, &bank.num_programs.to_be_bytes());
    h = fnv1a_update(h, &bank.current_program.to_be_bytes());
    let payload_bytes = match &bank.payload {
        FxbPayload::Programs(programs) => {
            let mut total = 0_usize;
            for prog in programs {
                let pd = compute_fxp_digest(prog);
                h = fnv1a_update(h, &pd.fnv1a_64.to_be_bytes());
                total = total.saturating_add(pd.payload_bytes);
            }
            total
        }
        FxbPayload::OpaqueChunk(chunk) => {
            h = fnv1a_update(h, chunk);
            chunk.len()
        }
    };
    ChunkDigest {
        kind: bank.kind(),
        fnv1a_64: h,
        payload_bytes,
    }
}

#[cfg(test)]
mod tests;

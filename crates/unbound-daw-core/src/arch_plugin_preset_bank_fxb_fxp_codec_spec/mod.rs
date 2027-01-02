use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAGIC_CCNK: [u8; 4] = *b"CcnK";
const MAGIC_FXCK: [u8; 4] = *b"FxCk";
const MAGIC_FPCH: [u8; 4] = *b"FPCh";
const MAGIC_FXBK: [u8; 4] = *b"FxBk";
const MAGIC_FBCH: [u8; 4] = *b"FBCh";

const FXP_HEADER_SIZE: usize = 56;
const FXP_BODY_OFFSET: usize = 56;
const FXP_HEADER_AFTER_SIZE: usize = 48;
const FXB_HEADER_SIZE: usize = 156;
const FXB_BODY_OFFSET: usize = 156;
const FXB_HEADER_AFTER_SIZE: usize = 148;
const PROGRAM_NAME_LEN: usize = 28;
const FXB_RESERVED_LEN: usize = 124;

const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x00000100000001b3;

const MANIFEST_HEADER_TAG: &str = "FXB_FXP_COMPAT_MANIFEST_V1";

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct FourCc(pub [u8; 4]);

impl FourCc {
    pub fn from_bytes(bytes: [u8; 4]) -> Self {
        Self(bytes)
    }

    pub fn from_slice(slice: &[u8]) -> Result<Self, CodecError> {
        if slice.len() < 4 {
            return Err(CodecError::BufferTooShort {
                expected: 4,
                actual: slice.len(),
            });
        }
        Ok(Self([slice[0], slice[1], slice[2], slice[3]]))
    }

    pub fn as_bytes(&self) -> [u8; 4] {
        self.0
    }

    pub fn as_u32_be(&self) -> u32 {
        u32::from_be_bytes(self.0)
    }

    pub fn from_u32_be(value: u32) -> Self {
        Self(value.to_be_bytes())
    }

    pub fn is_printable_ascii(&self) -> bool {
        self.0.iter().all(|b| (0x20..=0x7e).contains(b))
    }

    pub fn to_lossy_tag(&self) -> String {
        let mut out = String::with_capacity(4);
        for b in self.0 {
            if (0x20..=0x7e).contains(&b) {
                out.push(b as char);
            } else {
                out.push('?');
            }
        }
        out
    }

    pub fn from_ascii_str(text: &str) -> Result<Self, CodecError> {
        let raw = text.as_bytes();
        if raw.len() != 4 {
            return Err(CodecError::PolicyViolation(
                "插件四字符标识长度必须恰好为四个字节".to_string(),
            ));
        }
        if !raw.iter().all(|b| (0x20..=0x7e).contains(b)) {
            return Err(CodecError::PolicyViolation(
                "插件四字符标识包含非可打印字符".to_string(),
            ));
        }
        Ok(Self([raw[0], raw[1], raw[2], raw[3]]))
    }

    pub fn ccnk() -> Self {
        Self(MAGIC_CCNK)
    }

    pub fn fxck() -> Self {
        Self(MAGIC_FXCK)
    }

    pub fn fpch() -> Self {
        Self(MAGIC_FPCH)
    }

    pub fn fxbk() -> Self {
        Self(MAGIC_FXBK)
    }

    pub fn fbch() -> Self {
        Self(MAGIC_FBCH)
    }
}

impl fmt::Display for FourCc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_lossy_tag())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum FormatContainerKind {
    PresetParams,
    PresetChunk,
    BankParams,
    BankChunk,
}

impl FormatContainerKind {
    pub fn magic(self) -> FourCc {
        match self {
            Self::PresetParams => FourCc(MAGIC_FXCK),
            Self::PresetChunk => FourCc(MAGIC_FPCH),
            Self::BankParams => FourCc(MAGIC_FXBK),
            Self::BankChunk => FourCc(MAGIC_FBCH),
        }
    }

    pub fn from_magic(magic: FourCc) -> Result<Self, CodecError> {
        match magic.0 {
            MAGIC_FXCK => Ok(Self::PresetParams),
            MAGIC_FPCH => Ok(Self::PresetChunk),
            MAGIC_FXBK => Ok(Self::BankParams),
            MAGIC_FBCH => Ok(Self::BankChunk),
            _ => Err(CodecError::UnsupportedFormatMagic {
                actual: magic.as_u32_be(),
            }),
        }
    }

    pub fn is_preset(self) -> bool {
        matches!(self, Self::PresetParams | Self::PresetChunk)
    }

    pub fn is_bank(self) -> bool {
        matches!(self, Self::BankParams | Self::BankChunk)
    }

    pub fn is_opaque_chunk(self) -> bool {
        matches!(self, Self::PresetChunk | Self::BankChunk)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::PresetParams => "单预设参数数组",
            Self::PresetChunk => "单预设不透明数据块",
            Self::BankParams => "预设库参数数组",
            Self::BankChunk => "预设库不透明数据块",
        }
    }

    pub fn code_name(self) -> &'static str {
        match self {
            Self::PresetParams => "FxCk",
            Self::PresetChunk => "FPCh",
            Self::BankParams => "FxBk",
            Self::BankChunk => "FBCh",
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum CodecError {
    BufferTooShort {
        expected: usize,
        actual: usize,
    },
    InvalidChunkMagic {
        actual: u32,
    },
    UnsupportedFormatMagic {
        actual: u32,
    },
    UnsupportedFormatVersion {
        expected_min: i32,
        expected_max: i32,
        actual: i32,
    },
    DeclaredByteSizeMismatch {
        declared: usize,
        actual: usize,
    },
    TrailingBytesDetected {
        count: usize,
    },
    InvalidParameterCount {
        count: i32,
        limit: usize,
    },
    InvalidProgramCount {
        count: i32,
        limit: usize,
    },
    InvalidCurrentProgram {
        index: i32,
        program_count: usize,
    },
    InvalidChunkSize {
        size: i32,
        limit: usize,
    },
    NonFiniteParameterValue {
        index: usize,
    },
    ParameterOutOfRange {
        index: usize,
        value: String,
    },
    NameTooLong {
        len: usize,
        max_len: usize,
    },
    InvalidNameEncoding,
    ControlCharInName {
        index: usize,
    },
    UnterminatedNameField,
    PluginIdMismatch {
        expected: u32,
        actual: u32,
    },
    PluginVersionMismatch {
        expected: i32,
        actual: i32,
    },
    ProgramSlotOutOfBounds {
        index: usize,
        count: usize,
    },
    BankEmpty,
    PayloadKindMismatch,
    TotalSizeLimitExceeded {
        size: usize,
        limit: usize,
    },
    ArithmeticOverflow,
    ChecksumMismatch {
        expected: u64,
        actual: u64,
    },
    ManifestFormatError(String),
    DuplicateEntryId(String),
    EntryNotFound(String),
    PolicyViolation(String),
    MigrationTargetInvalid(String),
}

impl CodecError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::BufferTooShort { expected, actual } => {
                format!("二进制数据长度不足：至少需要 {expected} 字节，实际仅 {actual} 字节")
            }
            Self::InvalidChunkMagic { actual } => {
                format!("容器起始魔数无效：期望标准容器标识，实际值为 0x{actual:08x}")
            }
            Self::UnsupportedFormatMagic { actual } => {
                format!("不支持的预设或预设库子格式魔数：0x{actual:08x}")
            }
            Self::UnsupportedFormatVersion {
                expected_min,
                expected_max,
                actual,
            } => format!(
                "不支持的格式版本号：期望范围 {expected_min}..={expected_max}，实际为 {actual}"
            ),
            Self::DeclaredByteSizeMismatch { declared, actual } => {
                format!("头部声明负载长度与实际不符：声明 {declared} 字节，实际 {actual} 字节")
            }
            Self::TrailingBytesDetected { count } => {
                format!("数据末尾存在未解析的冗余字节：共 {count} 字节")
            }
            Self::InvalidParameterCount { count, limit } => {
                format!("参数数量非法或超出上限：实际 {count}，上限 {limit}")
            }
            Self::InvalidProgramCount { count, limit } => {
                format!("预设槽位数量非法或超出上限：实际 {count}，上限 {limit}")
            }
            Self::InvalidCurrentProgram {
                index,
                program_count,
            } => format!("当前选中预设索引越界：索引 {index}，预设总数 {program_count}"),
            Self::InvalidChunkSize { size, limit } => {
                format!("不透明数据块长度非法或超出上限：实际 {size} 字节，上限 {limit} 字节")
            }
            Self::NonFiniteParameterValue { index } => {
                format!("第 {index} 号参数包含非有限浮点数值")
            }
            Self::ParameterOutOfRange { index, value } => {
                format!("第 {index} 号参数超出标准归一化范围：{value}")
            }
            Self::NameTooLong { len, max_len } => {
                format!("预设名称过长：当前 {len} 字节，最大允许 {max_len} 字节")
            }
            Self::InvalidNameEncoding => "预设名称字段不是有效的文本编码".to_string(),
            Self::ControlCharInName { index } => {
                format!("预设名称第 {index} 字节包含不允许的控制字符")
            }
            Self::UnterminatedNameField => "预设名称定长字段缺少结束空字节".to_string(),
            Self::PluginIdMismatch { expected, actual } => {
                format!("插件标识不匹配：期望 0x{expected:08x}，实际 0x{actual:08x}")
            }
            Self::PluginVersionMismatch { expected, actual } => {
                format!("插件版本不匹配：期望 {expected}，实际 {actual}")
            }
            Self::ProgramSlotOutOfBounds { index, count } => {
                format!("访问预设槽位越界：索引 {index}，总槽位数 {count}")
            }
            Self::BankEmpty => "预设库不包含任何有效预设槽位".to_string(),
            Self::PayloadKindMismatch => "预设负载类型与目标容器类型不一致".to_string(),
            Self::TotalSizeLimitExceeded { size, limit } => {
                format!("编码或解码总字节数超出安全上限：实际 {size} 字节，上限 {limit} 字节")
            }
            Self::ArithmeticOverflow => "二进制偏移或长度计算发生整数溢出".to_string(),
            Self::ChecksumMismatch { expected, actual } => {
                format!("清单校验和不匹配：期望 0x{expected:016x}，实际 0x{actual:016x}")
            }
            Self::ManifestFormatError(detail) => format!("清单格式解析失败：{detail}"),
            Self::DuplicateEntryId(id) => format!("预设库索引已存在重复条目：{id}"),
            Self::EntryNotFound(id) => format!("预设库索引中未找到目标条目：{id}"),
            Self::PolicyViolation(detail) => format!("违反编解码策略约束：{detail}"),
            Self::MigrationTargetInvalid(detail) => format!("参数迁移目标配置无效：{detail}"),
        }
    }
}

impl fmt::Display for CodecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message_zh())
    }
}

impl Error for CodecError {}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CodecPolicy {
    pub max_parameter_count: usize,
    pub max_program_count: usize,
    pub max_chunk_bytes: usize,
    pub max_total_bytes: usize,
    pub allow_trailing_bytes: bool,
    pub allow_non_finite_params: bool,
    pub sanitize_out_of_range_params: bool,
    pub enforce_strict_version: bool,
    pub validate_byte_size_field: bool,
    pub require_nul_terminated_name: bool,
    pub normalize_name_control_chars: bool,
    pub allow_empty_bank: bool,
}

impl CodecPolicy {
    pub fn strict_default() -> Self {
        Self {
            max_parameter_count: 8192,
            max_program_count: 2048,
            max_chunk_bytes: 16 * 1024 * 1024,
            max_total_bytes: 64 * 1024 * 1024,
            allow_trailing_bytes: false,
            allow_non_finite_params: false,
            sanitize_out_of_range_params: false,
            enforce_strict_version: true,
            validate_byte_size_field: true,
            require_nul_terminated_name: false,
            normalize_name_control_chars: true,
            allow_empty_bank: false,
        }
    }

    pub fn legacy_lenient() -> Self {
        Self {
            max_parameter_count: 16384,
            max_program_count: 4096,
            max_chunk_bytes: 32 * 1024 * 1024,
            max_total_bytes: 128 * 1024 * 1024,
            allow_trailing_bytes: true,
            allow_non_finite_params: true,
            sanitize_out_of_range_params: true,
            enforce_strict_version: false,
            validate_byte_size_field: false,
            require_nul_terminated_name: false,
            normalize_name_control_chars: true,
            allow_empty_bank: true,
        }
    }

    pub fn embedded_compact() -> Self {
        Self {
            max_parameter_count: 512,
            max_program_count: 128,
            max_chunk_bytes: 512 * 1024,
            max_total_bytes: 2 * 1024 * 1024,
            allow_trailing_bytes: false,
            allow_non_finite_params: false,
            sanitize_out_of_range_params: false,
            enforce_strict_version: true,
            validate_byte_size_field: true,
            require_nul_terminated_name: true,
            normalize_name_control_chars: false,
            allow_empty_bank: false,
        }
    }

    pub fn validate(&self) -> Result<(), CodecError> {
        if self.max_parameter_count == 0 {
            return Err(CodecError::PolicyViolation(
                "最大参数数量上限必须大于零".to_string(),
            ));
        }
        if self.max_program_count == 0 {
            return Err(CodecError::PolicyViolation(
                "最大预设槽位数量上限必须大于零".to_string(),
            ));
        }
        if self.max_chunk_bytes == 0 {
            return Err(CodecError::PolicyViolation(
                "最大不透明数据块长度必须大于零".to_string(),
            ));
        }
        if self.max_total_bytes < FXB_HEADER_SIZE {
            return Err(CodecError::PolicyViolation(
                "总字节数上限不能小于预设库标准头部长度".to_string(),
            ));
        }
        Ok(())
    }
}

impl Default for CodecPolicy {
    fn default() -> Self {
        Self::strict_default()
    }
}

#[derive(Clone, PartialEq, Debug)]
pub enum FxpPayload {
    Parameters(Vec<f32>),
    OpaqueChunk(Vec<u8>),
}

impl FxpPayload {
    pub fn container_kind(&self) -> FormatContainerKind {
        match self {
            Self::Parameters(_) => FormatContainerKind::PresetParams,
            Self::OpaqueChunk(_) => FormatContainerKind::PresetChunk,
        }
    }

    pub fn parameter_count(&self) -> usize {
        match self {
            Self::Parameters(params) => params.len(),
            Self::OpaqueChunk(_) => 0,
        }
    }

    pub fn chunk_len(&self) -> usize {
        match self {
            Self::Parameters(_) => 0,
            Self::OpaqueChunk(bytes) => bytes.len(),
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct FxpPreset {
    pub format_version: i32,
    pub fx_id: FourCc,
    pub fx_version: i32,
    pub name: String,
    pub num_params_hint: i32,
    pub payload: FxpPayload,
    pub metadata: BTreeMap<String, String>,
}

impl FxpPreset {
    pub fn new_params(
        fx_id: FourCc,
        fx_version: i32,
        name: String,
        params: Vec<f32>,
    ) -> Result<Self, CodecError> {
        let num_params_hint =
            i32::try_from(params.len()).map_err(|_| CodecError::ArithmeticOverflow)?;
        Ok(Self {
            format_version: 1,
            fx_id,
            fx_version,
            name,
            num_params_hint,
            payload: FxpPayload::Parameters(params),
            metadata: BTreeMap::new(),
        })
    }

    pub fn new_chunk(
        fx_id: FourCc,
        fx_version: i32,
        name: String,
        num_params_hint: i32,
        chunk: Vec<u8>,
    ) -> Result<Self, CodecError> {
        if num_params_hint < 0 {
            return Err(CodecError::InvalidParameterCount {
                count: num_params_hint,
                limit: i32::MAX as usize,
            });
        }
        Ok(Self {
            format_version: 1,
            fx_id,
            fx_version,
            name,
            num_params_hint,
            payload: FxpPayload::OpaqueChunk(chunk),
            metadata: BTreeMap::new(),
        })
    }

    pub fn container_kind(&self) -> FormatContainerKind {
        self.payload.container_kind()
    }

    pub fn fingerprint(&self) -> u64 {
        let mut hash = FNV1A_OFFSET_BASIS;
        hash = fnv1a_update(hash, &self.container_kind().magic().as_bytes());
        hash = fnv1a_update(hash, &self.format_version.to_be_bytes());
        hash = fnv1a_update(hash, &self.fx_id.as_bytes());
        hash = fnv1a_update(hash, &self.fx_version.to_be_bytes());
        hash = fnv1a_update(hash, &(self.name.len() as u32).to_be_bytes());
        hash = fnv1a_update(hash, self.name.as_bytes());
        match &self.payload {
            FxpPayload::Parameters(params) => {
                hash = fnv1a_update(hash, &(params.len() as u32).to_be_bytes());
                for p in params {
                    hash = fnv1a_update(hash, &normalize_zero_bits(*p).to_be_bytes());
                }
            }
            FxpPayload::OpaqueChunk(bytes) => {
                hash = fnv1a_update(hash, &self.num_params_hint.to_be_bytes());
                hash = fnv1a_update(hash, &(bytes.len() as u32).to_be_bytes());
                hash = fnv1a_update(hash, bytes);
            }
        }
        hash
    }
}

#[derive(Clone, PartialEq, Debug)]
pub enum FxbPayload {
    RegularPrograms(Vec<FxpPreset>),
    OpaqueChunk(Vec<u8>),
}

impl FxbPayload {
    pub fn container_kind(&self) -> FormatContainerKind {
        match self {
            Self::RegularPrograms(_) => FormatContainerKind::BankParams,
            Self::OpaqueChunk(_) => FormatContainerKind::BankChunk,
        }
    }

    pub fn program_count(&self) -> usize {
        match self {
            Self::RegularPrograms(programs) => programs.len(),
            Self::OpaqueChunk(_) => 0,
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct FxbBank {
    pub format_version: i32,
    pub fx_id: FourCc,
    pub fx_version: i32,
    pub current_program: i32,
    pub program_count_hint: i32,
    pub reserved: [u8; FXB_RESERVED_LEN],
    pub payload: FxbPayload,
    pub metadata: BTreeMap<String, String>,
}

impl FxbBank {
    pub fn new_regular(
        fx_id: FourCc,
        fx_version: i32,
        current_program: i32,
        programs: Vec<FxpPreset>,
    ) -> Result<Self, CodecError> {
        let program_count_hint =
            i32::try_from(programs.len()).map_err(|_| CodecError::ArithmeticOverflow)?;
        if !programs.is_empty()
            && (current_program < 0 || (current_program as usize) >= programs.len())
        {
            return Err(CodecError::InvalidCurrentProgram {
                index: current_program,
                program_count: programs.len(),
            });
        }
        Ok(Self {
            format_version: 2,
            fx_id,
            fx_version,
            current_program,
            program_count_hint,
            reserved: [0u8; FXB_RESERVED_LEN],
            payload: FxbPayload::RegularPrograms(programs),
            metadata: BTreeMap::new(),
        })
    }

    pub fn new_chunk(
        fx_id: FourCc,
        fx_version: i32,
        program_count_hint: i32,
        current_program: i32,
        chunk: Vec<u8>,
    ) -> Result<Self, CodecError> {
        if program_count_hint < 0 {
            return Err(CodecError::InvalidProgramCount {
                count: program_count_hint,
                limit: i32::MAX as usize,
            });
        }
        if program_count_hint > 0 && (current_program < 0 || current_program >= program_count_hint)
        {
            return Err(CodecError::InvalidCurrentProgram {
                index: current_program,
                program_count: program_count_hint as usize,
            });
        }
        Ok(Self {
            format_version: 2,
            fx_id,
            fx_version,
            current_program,
            program_count_hint,
            reserved: [0u8; FXB_RESERVED_LEN],
            payload: FxbPayload::OpaqueChunk(chunk),
            metadata: BTreeMap::new(),
        })
    }

    pub fn container_kind(&self) -> FormatContainerKind {
        self.payload.container_kind()
    }

    pub fn get_program(&self, index: usize) -> Result<&FxpPreset, CodecError> {
        match &self.payload {
            FxbPayload::RegularPrograms(programs) => {
                programs
                    .get(index)
                    .ok_or(CodecError::ProgramSlotOutOfBounds {
                        index,
                        count: programs.len(),
                    })
            }
            FxbPayload::OpaqueChunk(_) => Err(CodecError::PayloadKindMismatch),
        }
    }

    pub fn fingerprint(&self) -> u64 {
        let mut hash = FNV1A_OFFSET_BASIS;
        hash = fnv1a_update(hash, &self.container_kind().magic().as_bytes());
        hash = fnv1a_update(hash, &self.format_version.to_be_bytes());
        hash = fnv1a_update(hash, &self.fx_id.as_bytes());
        hash = fnv1a_update(hash, &self.fx_version.to_be_bytes());
        hash = fnv1a_update(hash, &self.current_program.to_be_bytes());
        hash = fnv1a_update(hash, &self.reserved);
        match &self.payload {
            FxbPayload::RegularPrograms(programs) => {
                hash = fnv1a_update(hash, &(programs.len() as u32).to_be_bytes());
                for p in programs {
                    hash = fnv1a_update(hash, &p.fingerprint().to_be_bytes());
                }
            }
            FxbPayload::OpaqueChunk(bytes) => {
                hash = fnv1a_update(hash, &self.program_count_hint.to_be_bytes());
                hash = fnv1a_update(hash, &(bytes.len() as u32).to_be_bytes());
                hash = fnv1a_update(hash, bytes);
            }
        }
        hash
    }
}

#[derive(Clone, PartialEq, Debug)]
pub enum DecodedDocument {
    Preset(FxpPreset),
    Bank(FxbBank),
}

impl DecodedDocument {
    pub fn container_kind(&self) -> FormatContainerKind {
        match self {
            Self::Preset(preset) => preset.container_kind(),
            Self::Bank(bank) => bank.container_kind(),
        }
    }

    pub fn fx_id(&self) -> FourCc {
        match self {
            Self::Preset(preset) => preset.fx_id,
            Self::Bank(bank) => bank.fx_id,
        }
    }

    pub fn fx_version(&self) -> i32 {
        match self {
            Self::Preset(preset) => preset.fx_version,
            Self::Bank(bank) => bank.fx_version,
        }
    }

    pub fn fingerprint(&self) -> u64 {
        match self {
            Self::Preset(preset) => preset.fingerprint(),
            Self::Bank(bank) => bank.fingerprint(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum VersionRelation {
    ExactMatch,
    OlderCompatible,
    NewerRequiresReview,
    Incompatible,
}

impl VersionRelation {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ExactMatch => "版本完全匹配",
            Self::OlderCompatible => "旧版本兼容",
            Self::NewerRequiresReview => "新版本需人工复核",
            Self::Incompatible => "版本不兼容",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum FindingSeverity {
    Info,
    Warning,
    Error,
}

impl FindingSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Info => "提示",
            Self::Warning => "警告",
            Self::Error => "错误",
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CompatibilityFinding {
    pub severity: FindingSeverity,
    pub code: String,
    pub message_zh: String,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PluginTargetSpec {
    pub fx_id: FourCc,
    pub fx_version: i32,
    pub min_compatible_version: i32,
    pub expected_parameter_count: usize,
    pub prefers_opaque_chunk: bool,
    pub parameter_names: BTreeMap<usize, String>,
    pub default_parameters: BTreeMap<usize, i32>,
}

impl PluginTargetSpec {
    pub fn new(
        fx_id: FourCc,
        fx_version: i32,
        min_compatible_version: i32,
        expected_parameter_count: usize,
    ) -> Result<Self, CodecError> {
        if min_compatible_version > fx_version {
            return Err(CodecError::MigrationTargetInvalid(
                "最低兼容版本不能高于目标插件当前版本".to_string(),
            ));
        }
        Ok(Self {
            fx_id,
            fx_version,
            min_compatible_version,
            expected_parameter_count,
            prefers_opaque_chunk: false,
            parameter_names: BTreeMap::new(),
            default_parameters: BTreeMap::new(),
        })
    }

    pub fn with_parameter_name(mut self, index: usize, name: String) -> Self {
        self.parameter_names.insert(index, name);
        self
    }

    pub fn with_default_parameter(mut self, index: usize, value_bps: i32) -> Self {
        self.default_parameters
            .insert(index, value_bps.clamp(0, 10000));
        self
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CompatibilityReport {
    pub is_compatible: bool,
    pub fx_id_match: bool,
    pub version_relation: VersionRelation,
    pub parameter_count_diff: isize,
    pub findings: Vec<CompatibilityFinding>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct MigrationRule {
    pub source_index: usize,
    pub target_index: usize,
    pub scale: f32,
    pub offset: f32,
    pub invert: bool,
    pub clamp_unit: bool,
}

impl MigrationRule {
    pub fn identity(source_index: usize, target_index: usize) -> Self {
        Self {
            source_index,
            target_index,
            scale: 1.0,
            offset: 0.0,
            invert: false,
            clamp_unit: true,
        }
    }

    pub fn apply(&self, value: f32) -> Result<f32, CodecError> {
        if !value.is_finite() || !self.scale.is_finite() || !self.offset.is_finite() {
            return Err(CodecError::NonFiniteParameterValue {
                index: self.source_index,
            });
        }
        let base = if self.invert { 1.0 - value } else { value };
        let transformed = base * self.scale + self.offset;
        if !transformed.is_finite() {
            return Err(CodecError::NonFiniteParameterValue {
                index: self.target_index,
            });
        }
        if self.clamp_unit {
            Ok(transformed.clamp(0.0, 1.0))
        } else {
            Ok(transformed)
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct MigrationPlan {
    pub rules: Vec<MigrationRule>,
    pub fill_missing_with_defaults: bool,
    pub fallback_value: f32,
}

impl MigrationPlan {
    pub fn new(fill_missing_with_defaults: bool, fallback_value: f32) -> Result<Self, CodecError> {
        if !fallback_value.is_finite() {
            return Err(CodecError::MigrationTargetInvalid(
                "默认填充值必须是有限浮点数".to_string(),
            ));
        }
        Ok(Self {
            rules: Vec::new(),
            fill_missing_with_defaults,
            fallback_value: fallback_value.clamp(0.0, 1.0),
        })
    }

    pub fn add_rule(&mut self, rule: MigrationRule) -> Result<(), CodecError> {
        if self
            .rules
            .iter()
            .any(|r| r.target_index == rule.target_index)
        {
            return Err(CodecError::MigrationTargetInvalid(format!(
                "目标参数槽位 {} 存在重复映射规则",
                rule.target_index
            )));
        }
        self.rules.push(rule);
        Ok(())
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct ParameterDelta {
    pub index: usize,
    pub before: f32,
    pub after: f32,
    pub abs_diff: f32,
}

#[derive(Clone, PartialEq, Debug)]
pub struct PresetDiffReport {
    pub fx_id_changed: bool,
    pub fx_version_changed: bool,
    pub name_changed: bool,
    pub before_name: String,
    pub after_name: String,
    pub payload_kind_changed: bool,
    pub parameter_count_before: usize,
    pub parameter_count_after: usize,
    pub parameter_deltas: Vec<ParameterDelta>,
    pub chunk_changed: bool,
    pub chunk_len_before: usize,
    pub chunk_len_after: usize,
}

impl PresetDiffReport {
    pub fn is_identical(&self) -> bool {
        !self.fx_id_changed
            && !self.fx_version_changed
            && !self.name_changed
            && !self.payload_kind_changed
            && self.parameter_count_before == self.parameter_count_after
            && self.parameter_deltas.is_empty()
            && !self.chunk_changed
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct BankDiffReport {
    pub fx_id_changed: bool,
    pub fx_version_changed: bool,
    pub current_program_changed: bool,
    pub program_count_before: usize,
    pub program_count_after: usize,
    pub modified_slots: BTreeMap<usize, PresetDiffReport>,
    pub added_slots: BTreeSet<usize>,
    pub removed_slots: BTreeSet<usize>,
    pub chunk_changed: bool,
}

impl BankDiffReport {
    pub fn is_identical(&self) -> bool {
        !self.fx_id_changed
            && !self.fx_version_changed
            && !self.current_program_changed
            && self.program_count_before == self.program_count_after
            && self.modified_slots.is_empty()
            && self.added_slots.is_empty()
            && self.removed_slots.is_empty()
            && !self.chunk_changed
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LibraryEntry {
    pub entry_id: String,
    pub kind: FormatContainerKind,
    pub fx_id: FourCc,
    pub fx_version: i32,
    pub display_name: String,
    pub category: String,
    pub byte_len: usize,
    pub fingerprint: u64,
    pub tags: BTreeSet<String>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PresetLibraryIndex {
    entries: BTreeMap<String, LibraryEntry>,
    by_plugin: BTreeMap<FourCc, BTreeSet<String>>,
    by_fingerprint: BTreeMap<u64, BTreeSet<String>>,
}

impl PresetLibraryIndex {
    pub fn new() -> Self {
        Self {
            entries: BTreeMap::new(),
            by_plugin: BTreeMap::new(),
            by_fingerprint: BTreeMap::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn register_entry(&mut self, entry: LibraryEntry) -> Result<(), CodecError> {
        if entry.entry_id.trim().is_empty() {
            return Err(CodecError::PolicyViolation(
                "预设索引条目编号不能为空".to_string(),
            ));
        }
        if self.entries.contains_key(&entry.entry_id) {
            return Err(CodecError::DuplicateEntryId(entry.entry_id));
        }
        self.by_plugin
            .entry(entry.fx_id)
            .or_default()
            .insert(entry.entry_id.clone());
        self.by_fingerprint
            .entry(entry.fingerprint)
            .or_default()
            .insert(entry.entry_id.clone());
        self.entries.insert(entry.entry_id.clone(), entry);
        Ok(())
    }

    pub fn register_document(
        &mut self,
        entry_id: String,
        display_name: String,
        category: String,
        doc: &DecodedDocument,
        encoded_len: usize,
        tags: BTreeSet<String>,
    ) -> Result<(), CodecError> {
        let entry = LibraryEntry {
            entry_id,
            kind: doc.container_kind(),
            fx_id: doc.fx_id(),
            fx_version: doc.fx_version(),
            display_name,
            category,
            byte_len: encoded_len,
            fingerprint: doc.fingerprint(),
            tags,
        };
        self.register_entry(entry)
    }

    pub fn get(&self, entry_id: &str) -> Option<&LibraryEntry> {
        self.entries.get(entry_id)
    }

    pub fn remove(&mut self, entry_id: &str) -> Result<LibraryEntry, CodecError> {
        let removed = self
            .entries
            .remove(entry_id)
            .ok_or_else(|| CodecError::EntryNotFound(entry_id.to_string()))?;
        if let Some(ids) = self.by_plugin.get_mut(&removed.fx_id) {
            ids.remove(entry_id);
            if ids.is_empty() {
                self.by_plugin.remove(&removed.fx_id);
            }
        }
        if let Some(ids) = self.by_fingerprint.get_mut(&removed.fingerprint) {
            ids.remove(entry_id);
            if ids.is_empty() {
                self.by_fingerprint.remove(&removed.fingerprint);
            }
        }
        Ok(removed)
    }

    pub fn find_by_plugin_id(&self, fx_id: FourCc) -> Vec<&LibraryEntry> {
        let Some(ids) = self.by_plugin.get(&fx_id) else {
            return Vec::new();
        };
        ids.iter().filter_map(|id| self.entries.get(id)).collect()
    }

    pub fn find_by_tag(&self, tag: &str) -> Vec<&LibraryEntry> {
        self.entries
            .values()
            .filter(|e| e.tags.contains(tag))
            .collect()
    }

    pub fn find_duplicates(&self) -> BTreeMap<u64, Vec<String>> {
        let mut duplicates = BTreeMap::new();
        for (fp, ids) in &self.by_fingerprint {
            if ids.len() > 1 {
                duplicates.insert(*fp, ids.iter().cloned().collect());
            }
        }
        duplicates
    }

    pub fn export_manifest(&self) -> String {
        let mut body = String::new();
        for entry in self.entries.values() {
            let safe_id = sanitize_manifest_field(&entry.entry_id);
            let safe_name = sanitize_manifest_field(&entry.display_name);
            let safe_cat = sanitize_manifest_field(&entry.category);
            let tags_joined = entry
                .tags
                .iter()
                .map(|t| sanitize_manifest_field(t))
                .collect::<Vec<_>>()
                .join(",");
            body.push_str(&format!(
                "{}\t{}\t{:08x}\t{}\t{}\t{}\t{}\t{:016x}\t{}\n",
                safe_id,
                entry.kind.code_name(),
                entry.fx_id.as_u32_be(),
                entry.fx_version,
                safe_name,
                safe_cat,
                entry.byte_len,
                entry.fingerprint,
                tags_joined
            ));
        }
        let checksum = fnv1a_64(body.as_bytes());
        format!(
            "{}\tCOUNT={}\tCHECKSUM={:016x}\n{}",
            MANIFEST_HEADER_TAG,
            self.entries.len(),
            checksum,
            body
        )
    }

    pub fn verify_manifest(manifest: &str) -> Result<Self, CodecError> {
        let mut lines = manifest.lines();
        let header = lines
            .next()
            .ok_or_else(|| CodecError::ManifestFormatError("清单为空".to_string()))?;
        let header_parts: Vec<&str> = header.split('\t').collect();
        if header_parts.len() != 3 || header_parts[0] != MANIFEST_HEADER_TAG {
            return Err(CodecError::ManifestFormatError(
                "清单头标识无效".to_string(),
            ));
        }
        let count_str = header_parts[1]
            .strip_prefix("COUNT=")
            .ok_or_else(|| CodecError::ManifestFormatError("缺少条目数量字段".to_string()))?;
        let declared_count: usize = count_str
            .parse()
            .map_err(|_| CodecError::ManifestFormatError("条目数量不是有效整数".to_string()))?;
        let checksum_str = header_parts[2]
            .strip_prefix("CHECKSUM=")
            .ok_or_else(|| CodecError::ManifestFormatError("缺少校验和字段".to_string()))?;
        let expected_checksum = parse_hex_u64(checksum_str)?;

        let mut body = String::new();
        let mut index = Self::new();
        for raw_line in lines {
            if raw_line.is_empty() {
                continue;
            }
            body.push_str(raw_line);
            body.push('\n');
            let cols: Vec<&str> = raw_line.split('\t').collect();
            if cols.len() != 9 {
                return Err(CodecError::ManifestFormatError(
                    "清单记录列数不正确".to_string(),
                ));
            }
            let kind = match cols[1] {
                "FxCk" => FormatContainerKind::PresetParams,
                "FPCh" => FormatContainerKind::PresetChunk,
                "FxBk" => FormatContainerKind::BankParams,
                "FBCh" => FormatContainerKind::BankChunk,
                _ => {
                    return Err(CodecError::ManifestFormatError(
                        "清单包含未知容器类型".to_string(),
                    ));
                }
            };
            let fx_id_u32 = u32::from_str_radix(cols[2], 16).map_err(|_| {
                CodecError::ManifestFormatError("清单插件标识十六进制格式错误".to_string())
            })?;
            let fx_version: i32 = cols[3].parse().map_err(|_| {
                CodecError::ManifestFormatError("清单插件版本号格式错误".to_string())
            })?;
            let byte_len: usize = cols[6]
                .parse()
                .map_err(|_| CodecError::ManifestFormatError("清单字节长度格式错误".to_string()))?;
            let fingerprint = parse_hex_u64(cols[7])?;
            let mut tags = BTreeSet::new();
            if !cols[8].is_empty() {
                for tag in cols[8].split(',') {
                    if !tag.is_empty() {
                        tags.insert(tag.to_string());
                    }
                }
            }
            index.register_entry(LibraryEntry {
                entry_id: cols[0].to_string(),
                kind,
                fx_id: FourCc::from_u32_be(fx_id_u32),
                fx_version,
                display_name: cols[4].to_string(),
                category: cols[5].to_string(),
                byte_len,
                fingerprint,
                tags,
            })?;
        }
        let actual_checksum = fnv1a_64(body.as_bytes());
        if actual_checksum != expected_checksum {
            return Err(CodecError::ChecksumMismatch {
                expected: expected_checksum,
                actual: actual_checksum,
            });
        }
        if index.len() != declared_count {
            return Err(CodecError::ManifestFormatError(
                "清单声明条目数与实际解析数不一致".to_string(),
            ));
        }
        Ok(index)
    }
}

impl Default for PresetLibraryIndex {
    fn default() -> Self {
        Self::new()
    }
}

fn sanitize_manifest_field(raw: &str) -> String {
    raw.chars()
        .map(|c| {
            if c == '\t' || c == '\n' || c == '\r' {
                ' '
            } else {
                c
            }
        })
        .collect()
}

fn normalize_zero_bits(value: f32) -> f32 {
    if value == 0.0 { 0.0 } else { value }
}

pub fn fnv1a_update(mut state: u64, bytes: &[u8]) -> u64 {
    for b in bytes {
        state ^= *b as u64;
        state = state.wrapping_mul(FNV1A_PRIME);
    }
    state
}

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    fnv1a_update(FNV1A_OFFSET_BASIS, bytes)
}

pub fn parse_hex_u64(text: &str) -> Result<u64, CodecError> {
    let cleaned = text
        .strip_prefix("0x")
        .or_else(|| text.strip_prefix("0X"))
        .unwrap_or(text);
    if cleaned.is_empty() || cleaned.len() > 16 {
        return Err(CodecError::ManifestFormatError(
            "十六进制校验和长度非法".to_string(),
        ));
    }
    u64::from_str_radix(cleaned, 16)
        .map_err(|_| CodecError::ManifestFormatError("十六进制校验和字符非法".to_string()))
}

fn read_be_u32(bytes: &[u8], offset: usize) -> Result<u32, CodecError> {
    let end = offset
        .checked_add(4)
        .ok_or(CodecError::ArithmeticOverflow)?;
    let slice = bytes.get(offset..end).ok_or(CodecError::BufferTooShort {
        expected: end,
        actual: bytes.len(),
    })?;
    Ok(u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_be_i32(bytes: &[u8], offset: usize) -> Result<i32, CodecError> {
    Ok(i32::from_be_bytes(
        read_be_u32(bytes, offset)?.to_be_bytes(),
    ))
}

fn read_be_f32(bytes: &[u8], offset: usize) -> Result<f32, CodecError> {
    Ok(f32::from_bits(read_be_u32(bytes, offset)?))
}

fn write_be_i32(out: &mut Vec<u8>, value: i32) {
    out.extend_from_slice(&value.to_be_bytes());
}

fn write_be_f32(out: &mut Vec<u8>, value: f32) {
    out.extend_from_slice(&value.to_bits().to_be_bytes());
}

fn encode_fixed_name_28(
    name: &str,
    policy: &CodecPolicy,
) -> Result<[u8; PROGRAM_NAME_LEN], CodecError> {
    let raw = name.as_bytes();
    let max_len = if policy.require_nul_terminated_name {
        PROGRAM_NAME_LEN - 1
    } else {
        PROGRAM_NAME_LEN
    };
    if raw.len() > max_len {
        return Err(CodecError::NameTooLong {
            len: raw.len(),
            max_len,
        });
    }
    let mut buf = [0u8; PROGRAM_NAME_LEN];
    for (i, b) in raw.iter().enumerate() {
        let is_ctrl = *b < 0x20 || *b == 0x7f;
        if is_ctrl {
            if policy.normalize_name_control_chars {
                buf[i] = b' ';
            } else {
                return Err(CodecError::ControlCharInName { index: i });
            }
        } else {
            buf[i] = *b;
        }
    }
    Ok(buf)
}

fn decode_fixed_name_28(slice: &[u8], policy: &CodecPolicy) -> Result<String, CodecError> {
    if slice.len() != PROGRAM_NAME_LEN {
        return Err(CodecError::BufferTooShort {
            expected: PROGRAM_NAME_LEN,
            actual: slice.len(),
        });
    }
    let nul_pos = slice.iter().position(|b| *b == 0);
    if policy.require_nul_terminated_name && nul_pos.is_none() {
        return Err(CodecError::UnterminatedNameField);
    }
    let effective = match nul_pos {
        Some(pos) => &slice[..pos],
        None => slice,
    };
    let mut normalized = Vec::with_capacity(effective.len());
    for (i, b) in effective.iter().enumerate() {
        let is_ctrl = *b < 0x20 || *b == 0x7f;
        if is_ctrl {
            if policy.normalize_name_control_chars {
                normalized.push(b' ');
            } else {
                return Err(CodecError::ControlCharInName { index: i });
            }
        } else {
            normalized.push(*b);
        }
    }
    String::from_utf8(normalized).map_err(|_| CodecError::InvalidNameEncoding)
}

fn sanitize_or_check_param(
    index: usize,
    value: f32,
    policy: &CodecPolicy,
) -> Result<f32, CodecError> {
    if !value.is_finite() {
        if policy.allow_non_finite_params {
            return Ok(0.0);
        }
        return Err(CodecError::NonFiniteParameterValue { index });
    }
    if !(0.0..=1.0).contains(&value) {
        if policy.sanitize_out_of_range_params {
            return Ok(value.clamp(0.0, 1.0));
        }
        return Err(CodecError::ParameterOutOfRange {
            index,
            value: format!("{value:.6}"),
        });
    }
    Ok(normalize_zero_bits(value))
}

pub fn sniff_container_kind(bytes: &[u8]) -> Result<FormatContainerKind, CodecError> {
    if bytes.len() < 12 {
        return Err(CodecError::BufferTooShort {
            expected: 12,
            actual: bytes.len(),
        });
    }
    let ccnk = FourCc::from_slice(&bytes[0..4])?;
    if ccnk.0 != MAGIC_CCNK {
        return Err(CodecError::InvalidChunkMagic {
            actual: ccnk.as_u32_be(),
        });
    }
    let sub = FourCc::from_slice(&bytes[8..12])?;
    FormatContainerKind::from_magic(sub)
}

pub fn encode_fxp(preset: &FxpPreset, policy: &CodecPolicy) -> Result<Vec<u8>, CodecError> {
    policy.validate()?;
    if policy.enforce_strict_version && preset.format_version != 1 {
        return Err(CodecError::UnsupportedFormatVersion {
            expected_min: 1,
            expected_max: 1,
            actual: preset.format_version,
        });
    }
    let encoded_name = encode_fixed_name_28(&preset.name, policy)?;

    let (fx_magic, num_params_field, payload_bytes) = match &preset.payload {
        FxpPayload::Parameters(params) => {
            if params.len() > policy.max_parameter_count {
                return Err(CodecError::InvalidParameterCount {
                    count: params.len() as i32,
                    limit: policy.max_parameter_count,
                });
            }
            let data_len = params
                .len()
                .checked_mul(4)
                .ok_or(CodecError::ArithmeticOverflow)?;
            let mut body = Vec::with_capacity(data_len);
            for (i, v) in params.iter().enumerate() {
                let checked = sanitize_or_check_param(i, *v, policy)?;
                write_be_f32(&mut body, checked);
            }
            let count_i32 =
                i32::try_from(params.len()).map_err(|_| CodecError::ArithmeticOverflow)?;
            (MAGIC_FXCK, count_i32, body)
        }
        FxpPayload::OpaqueChunk(chunk) => {
            if chunk.len() > policy.max_chunk_bytes {
                return Err(CodecError::InvalidChunkSize {
                    size: i32::try_from(chunk.len()).unwrap_or(i32::MAX),
                    limit: policy.max_chunk_bytes,
                });
            }
            if preset.num_params_hint < 0
                || (preset.num_params_hint as usize) > policy.max_parameter_count
            {
                return Err(CodecError::InvalidParameterCount {
                    count: preset.num_params_hint,
                    limit: policy.max_parameter_count,
                });
            }
            let total_body = chunk
                .len()
                .checked_add(4)
                .ok_or(CodecError::ArithmeticOverflow)?;
            let mut body = Vec::with_capacity(total_body);
            let chunk_len_i32 =
                i32::try_from(chunk.len()).map_err(|_| CodecError::ArithmeticOverflow)?;
            write_be_i32(&mut body, chunk_len_i32);
            body.extend_from_slice(chunk);
            (MAGIC_FPCH, preset.num_params_hint, body)
        }
    };

    let byte_size = FXP_HEADER_AFTER_SIZE
        .checked_add(payload_bytes.len())
        .ok_or(CodecError::ArithmeticOverflow)?;
    let total_size = FXP_HEADER_SIZE
        .checked_add(payload_bytes.len())
        .ok_or(CodecError::ArithmeticOverflow)?;
    if total_size > policy.max_total_bytes {
        return Err(CodecError::TotalSizeLimitExceeded {
            size: total_size,
            limit: policy.max_total_bytes,
        });
    }
    let byte_size_i32 = i32::try_from(byte_size).map_err(|_| CodecError::ArithmeticOverflow)?;

    let mut out = Vec::with_capacity(total_size);
    out.extend_from_slice(&MAGIC_CCNK);
    write_be_i32(&mut out, byte_size_i32);
    out.extend_from_slice(&fx_magic);
    write_be_i32(&mut out, preset.format_version);
    out.extend_from_slice(&preset.fx_id.as_bytes());
    write_be_i32(&mut out, preset.fx_version);
    write_be_i32(&mut out, num_params_field);
    out.extend_from_slice(&encoded_name);
    out.extend_from_slice(&payload_bytes);
    Ok(out)
}

fn decode_fxp_at(bytes: &[u8], policy: &CodecPolicy) -> Result<(FxpPreset, usize), CodecError> {
    if bytes.len() < FXP_HEADER_SIZE {
        return Err(CodecError::BufferTooShort {
            expected: FXP_HEADER_SIZE,
            actual: bytes.len(),
        });
    }
    let ccnk = FourCc::from_slice(&bytes[0..4])?;
    if ccnk.0 != MAGIC_CCNK {
        return Err(CodecError::InvalidChunkMagic {
            actual: ccnk.as_u32_be(),
        });
    }
    let declared_byte_size_raw = read_be_i32(bytes, 4)?;
    if declared_byte_size_raw < (FXP_HEADER_AFTER_SIZE as i32) {
        return Err(CodecError::DeclaredByteSizeMismatch {
            declared: declared_byte_size_raw.max(0) as usize,
            actual: bytes.len().saturating_sub(8),
        });
    }
    let declared_byte_size = declared_byte_size_raw as usize;

    let kind = FormatContainerKind::from_magic(FourCc::from_slice(&bytes[8..12])?)?;
    if !kind.is_preset() {
        return Err(CodecError::UnsupportedFormatMagic {
            actual: kind.magic().as_u32_be(),
        });
    }
    let format_version = read_be_i32(bytes, 12)?;
    if policy.enforce_strict_version && format_version != 1 {
        return Err(CodecError::UnsupportedFormatVersion {
            expected_min: 1,
            expected_max: 1,
            actual: format_version,
        });
    }
    let fx_id = FourCc::from_slice(&bytes[16..20])?;
    let fx_version = read_be_i32(bytes, 20)?;
    let num_params_raw = read_be_i32(bytes, 24)?;
    if num_params_raw < 0 || (num_params_raw as usize) > policy.max_parameter_count {
        return Err(CodecError::InvalidParameterCount {
            count: num_params_raw,
            limit: policy.max_parameter_count,
        });
    }
    let name = decode_fixed_name_28(&bytes[28..56], policy)?;

    let (payload, consumed) = match kind {
        FormatContainerKind::PresetParams => {
            let count = num_params_raw as usize;
            let data_len = count.checked_mul(4).ok_or(CodecError::ArithmeticOverflow)?;
            let end = FXP_BODY_OFFSET
                .checked_add(data_len)
                .ok_or(CodecError::ArithmeticOverflow)?;
            if end > policy.max_total_bytes {
                return Err(CodecError::TotalSizeLimitExceeded {
                    size: end,
                    limit: policy.max_total_bytes,
                });
            }
            if bytes.len() < end {
                return Err(CodecError::BufferTooShort {
                    expected: end,
                    actual: bytes.len(),
                });
            }
            let mut params = Vec::with_capacity(count);
            for i in 0..count {
                let raw_val = read_be_f32(bytes, FXP_BODY_OFFSET + i * 4)?;
                params.push(sanitize_or_check_param(i, raw_val, policy)?);
            }
            (FxpPayload::Parameters(params), end)
        }
        FormatContainerKind::PresetChunk => {
            let chunk_size_raw = read_be_i32(bytes, FXP_BODY_OFFSET)?;
            if chunk_size_raw < 0 || (chunk_size_raw as usize) > policy.max_chunk_bytes {
                return Err(CodecError::InvalidChunkSize {
                    size: chunk_size_raw,
                    limit: policy.max_chunk_bytes,
                });
            }
            let chunk_len = chunk_size_raw as usize;
            let start = FXP_BODY_OFFSET
                .checked_add(4)
                .ok_or(CodecError::ArithmeticOverflow)?;
            let end = start
                .checked_add(chunk_len)
                .ok_or(CodecError::ArithmeticOverflow)?;
            if end > policy.max_total_bytes {
                return Err(CodecError::TotalSizeLimitExceeded {
                    size: end,
                    limit: policy.max_total_bytes,
                });
            }
            if bytes.len() < end {
                return Err(CodecError::BufferTooShort {
                    expected: end,
                    actual: bytes.len(),
                });
            }
            (FxpPayload::OpaqueChunk(bytes[start..end].to_vec()), end)
        }
        FormatContainerKind::BankParams | FormatContainerKind::BankChunk => {
            return Err(CodecError::PayloadKindMismatch);
        }
    };

    let actual_byte_size = consumed.saturating_sub(8);
    if policy.validate_byte_size_field && declared_byte_size != actual_byte_size {
        return Err(CodecError::DeclaredByteSizeMismatch {
            declared: declared_byte_size,
            actual: actual_byte_size,
        });
    }

    Ok((
        FxpPreset {
            format_version,
            fx_id,
            fx_version,
            name,
            num_params_hint: num_params_raw,
            payload,
            metadata: BTreeMap::new(),
        },
        consumed,
    ))
}

pub fn decode_fxp(bytes: &[u8], policy: &CodecPolicy) -> Result<FxpPreset, CodecError> {
    policy.validate()?;
    if bytes.len() > policy.max_total_bytes {
        return Err(CodecError::TotalSizeLimitExceeded {
            size: bytes.len(),
            limit: policy.max_total_bytes,
        });
    }
    let (preset, consumed) = decode_fxp_at(bytes, policy)?;
    if !policy.allow_trailing_bytes && consumed < bytes.len() {
        return Err(CodecError::TrailingBytesDetected {
            count: bytes.len() - consumed,
        });
    }
    Ok(preset)
}

pub fn encode_fxb(bank: &FxbBank, policy: &CodecPolicy) -> Result<Vec<u8>, CodecError> {
    policy.validate()?;
    if policy.enforce_strict_version && !(1..=2).contains(&bank.format_version) {
        return Err(CodecError::UnsupportedFormatVersion {
            expected_min: 1,
            expected_max: 2,
            actual: bank.format_version,
        });
    }

    let (fx_magic, num_programs_i32, current_program_i32, body_bytes) = match &bank.payload {
        FxbPayload::RegularPrograms(programs) => {
            if programs.is_empty() && !policy.allow_empty_bank {
                return Err(CodecError::BankEmpty);
            }
            if programs.len() > policy.max_program_count {
                return Err(CodecError::InvalidProgramCount {
                    count: programs.len() as i32,
                    limit: policy.max_program_count,
                });
            }
            if !programs.is_empty()
                && (bank.current_program < 0 || (bank.current_program as usize) >= programs.len())
            {
                return Err(CodecError::InvalidCurrentProgram {
                    index: bank.current_program,
                    program_count: programs.len(),
                });
            }
            let mut body = Vec::new();
            for program in programs {
                if program.fx_id != bank.fx_id {
                    return Err(CodecError::PluginIdMismatch {
                        expected: bank.fx_id.as_u32_be(),
                        actual: program.fx_id.as_u32_be(),
                    });
                }
                let encoded_prog = encode_fxp(program, policy)?;
                let next_len = body
                    .len()
                    .checked_add(encoded_prog.len())
                    .ok_or(CodecError::ArithmeticOverflow)?;
                if FXB_HEADER_SIZE.saturating_add(next_len) > policy.max_total_bytes {
                    return Err(CodecError::TotalSizeLimitExceeded {
                        size: FXB_HEADER_SIZE.saturating_add(next_len),
                        limit: policy.max_total_bytes,
                    });
                }
                body.extend_from_slice(&encoded_prog);
            }
            let count_i32 =
                i32::try_from(programs.len()).map_err(|_| CodecError::ArithmeticOverflow)?;
            (MAGIC_FXBK, count_i32, bank.current_program.max(0), body)
        }
        FxbPayload::OpaqueChunk(chunk) => {
            if chunk.len() > policy.max_chunk_bytes {
                return Err(CodecError::InvalidChunkSize {
                    size: i32::try_from(chunk.len()).unwrap_or(i32::MAX),
                    limit: policy.max_chunk_bytes,
                });
            }
            if bank.program_count_hint < 0
                || (bank.program_count_hint as usize) > policy.max_program_count
            {
                return Err(CodecError::InvalidProgramCount {
                    count: bank.program_count_hint,
                    limit: policy.max_program_count,
                });
            }
            let mut body = Vec::with_capacity(chunk.len().saturating_add(4));
            let chunk_len_i32 =
                i32::try_from(chunk.len()).map_err(|_| CodecError::ArithmeticOverflow)?;
            write_be_i32(&mut body, chunk_len_i32);
            body.extend_from_slice(chunk);
            (
                MAGIC_FBCH,
                bank.program_count_hint,
                bank.current_program.max(0),
                body,
            )
        }
    };

    let byte_size = FXB_HEADER_AFTER_SIZE
        .checked_add(body_bytes.len())
        .ok_or(CodecError::ArithmeticOverflow)?;
    let total_size = FXB_HEADER_SIZE
        .checked_add(body_bytes.len())
        .ok_or(CodecError::ArithmeticOverflow)?;
    if total_size > policy.max_total_bytes {
        return Err(CodecError::TotalSizeLimitExceeded {
            size: total_size,
            limit: policy.max_total_bytes,
        });
    }
    let byte_size_i32 = i32::try_from(byte_size).map_err(|_| CodecError::ArithmeticOverflow)?;

    let mut out = Vec::with_capacity(total_size);
    out.extend_from_slice(&MAGIC_CCNK);
    write_be_i32(&mut out, byte_size_i32);
    out.extend_from_slice(&fx_magic);
    write_be_i32(&mut out, bank.format_version);
    out.extend_from_slice(&bank.fx_id.as_bytes());
    write_be_i32(&mut out, bank.fx_version);
    write_be_i32(&mut out, num_programs_i32);
    write_be_i32(&mut out, current_program_i32);
    out.extend_from_slice(&bank.reserved);
    out.extend_from_slice(&body_bytes);
    Ok(out)
}

pub fn decode_fxb(bytes: &[u8], policy: &CodecPolicy) -> Result<FxbBank, CodecError> {
    policy.validate()?;
    if bytes.len() > policy.max_total_bytes {
        return Err(CodecError::TotalSizeLimitExceeded {
            size: bytes.len(),
            limit: policy.max_total_bytes,
        });
    }
    if bytes.len() < FXB_HEADER_SIZE {
        return Err(CodecError::BufferTooShort {
            expected: FXB_HEADER_SIZE,
            actual: bytes.len(),
        });
    }
    let ccnk = FourCc::from_slice(&bytes[0..4])?;
    if ccnk.0 != MAGIC_CCNK {
        return Err(CodecError::InvalidChunkMagic {
            actual: ccnk.as_u32_be(),
        });
    }
    let declared_byte_size_raw = read_be_i32(bytes, 4)?;
    if declared_byte_size_raw < (FXB_HEADER_AFTER_SIZE as i32) {
        return Err(CodecError::DeclaredByteSizeMismatch {
            declared: declared_byte_size_raw.max(0) as usize,
            actual: bytes.len().saturating_sub(8),
        });
    }
    let declared_byte_size = declared_byte_size_raw as usize;

    let kind = FormatContainerKind::from_magic(FourCc::from_slice(&bytes[8..12])?)?;
    if !kind.is_bank() {
        return Err(CodecError::UnsupportedFormatMagic {
            actual: kind.magic().as_u32_be(),
        });
    }
    let format_version = read_be_i32(bytes, 12)?;
    if policy.enforce_strict_version && !(1..=2).contains(&format_version) {
        return Err(CodecError::UnsupportedFormatVersion {
            expected_min: 1,
            expected_max: 2,
            actual: format_version,
        });
    }
    let fx_id = FourCc::from_slice(&bytes[16..20])?;
    let fx_version = read_be_i32(bytes, 20)?;
    let num_programs_raw = read_be_i32(bytes, 24)?;
    if num_programs_raw < 0 || (num_programs_raw as usize) > policy.max_program_count {
        return Err(CodecError::InvalidProgramCount {
            count: num_programs_raw,
            limit: policy.max_program_count,
        });
    }
    let current_program = read_be_i32(bytes, 28)?;
    let mut reserved = [0u8; FXB_RESERVED_LEN];
    reserved.copy_from_slice(&bytes[32..156]);

    let (payload, consumed) = match kind {
        FormatContainerKind::BankParams => {
            let count = num_programs_raw as usize;
            if count == 0 && !policy.allow_empty_bank {
                return Err(CodecError::BankEmpty);
            }
            if count > 0 && (current_program < 0 || (current_program as usize) >= count) {
                return Err(CodecError::InvalidCurrentProgram {
                    index: current_program,
                    program_count: count,
                });
            }
            let mut offset = FXB_BODY_OFFSET;
            let mut programs = Vec::with_capacity(count);
            for _ in 0..count {
                let (prog, prog_consumed) = decode_fxp_at(&bytes[offset..], policy)?;
                if prog.fx_id != fx_id {
                    return Err(CodecError::PluginIdMismatch {
                        expected: fx_id.as_u32_be(),
                        actual: prog.fx_id.as_u32_be(),
                    });
                }
                offset = offset
                    .checked_add(prog_consumed)
                    .ok_or(CodecError::ArithmeticOverflow)?;
                programs.push(prog);
            }
            (FxbPayload::RegularPrograms(programs), offset)
        }
        FormatContainerKind::BankChunk => {
            let chunk_size_raw = read_be_i32(bytes, FXB_BODY_OFFSET)?;
            if chunk_size_raw < 0 || (chunk_size_raw as usize) > policy.max_chunk_bytes {
                return Err(CodecError::InvalidChunkSize {
                    size: chunk_size_raw,
                    limit: policy.max_chunk_bytes,
                });
            }
            let chunk_len = chunk_size_raw as usize;
            let start = FXB_BODY_OFFSET
                .checked_add(4)
                .ok_or(CodecError::ArithmeticOverflow)?;
            let end = start
                .checked_add(chunk_len)
                .ok_or(CodecError::ArithmeticOverflow)?;
            if bytes.len() < end {
                return Err(CodecError::BufferTooShort {
                    expected: end,
                    actual: bytes.len(),
                });
            }
            (FxbPayload::OpaqueChunk(bytes[start..end].to_vec()), end)
        }
        FormatContainerKind::PresetParams | FormatContainerKind::PresetChunk => {
            return Err(CodecError::PayloadKindMismatch);
        }
    };

    let actual_byte_size = consumed.saturating_sub(8);
    if policy.validate_byte_size_field && declared_byte_size != actual_byte_size {
        return Err(CodecError::DeclaredByteSizeMismatch {
            declared: declared_byte_size,
            actual: actual_byte_size,
        });
    }
    if !policy.allow_trailing_bytes && consumed < bytes.len() {
        return Err(CodecError::TrailingBytesDetected {
            count: bytes.len() - consumed,
        });
    }

    Ok(FxbBank {
        format_version,
        fx_id,
        fx_version,
        current_program,
        program_count_hint: num_programs_raw,
        reserved,
        payload,
        metadata: BTreeMap::new(),
    })
}

pub fn encode_document(doc: &DecodedDocument, policy: &CodecPolicy) -> Result<Vec<u8>, CodecError> {
    match doc {
        DecodedDocument::Preset(preset) => encode_fxp(preset, policy),
        DecodedDocument::Bank(bank) => encode_fxb(bank, policy),
    }
}

pub fn decode_document(bytes: &[u8], policy: &CodecPolicy) -> Result<DecodedDocument, CodecError> {
    let kind = sniff_container_kind(bytes)?;
    if kind.is_preset() {
        Ok(DecodedDocument::Preset(decode_fxp(bytes, policy)?))
    } else {
        Ok(DecodedDocument::Bank(decode_fxb(bytes, policy)?))
    }
}

pub fn evaluate_compatibility(
    doc: &DecodedDocument,
    target: &PluginTargetSpec,
) -> CompatibilityReport {
    let mut findings = Vec::new();
    let fx_id_match = doc.fx_id() == target.fx_id;
    if !fx_id_match {
        findings.push(CompatibilityFinding {
            severity: FindingSeverity::Error,
            code: "FX_ID_MISMATCH".to_string(),
            message_zh: format!(
                "插件标识不匹配：文件为 {}，目标插件为 {}",
                doc.fx_id(),
                target.fx_id
            ),
        });
    }

    let doc_ver = doc.fx_version();
    let version_relation = if doc_ver == target.fx_version {
        VersionRelation::ExactMatch
    } else if doc_ver >= target.min_compatible_version && doc_ver < target.fx_version {
        findings.push(CompatibilityFinding {
            severity: FindingSeverity::Info,
            code: "OLDER_VERSION".to_string(),
            message_zh: format!(
                "预设版本 {doc_ver} 低于当前插件版本 {}，但处于兼容下限 {} 之上",
                target.fx_version, target.min_compatible_version
            ),
        });
        VersionRelation::OlderCompatible
    } else if doc_ver > target.fx_version {
        findings.push(CompatibilityFinding {
            severity: FindingSeverity::Warning,
            code: "NEWER_VERSION".to_string(),
            message_zh: format!(
                "预设版本 {doc_ver} 高于当前插件版本 {}，建议复核新增参数",
                target.fx_version
            ),
        });
        VersionRelation::NewerRequiresReview
    } else {
        findings.push(CompatibilityFinding {
            severity: FindingSeverity::Error,
            code: "VERSION_TOO_OLD".to_string(),
            message_zh: format!(
                "预设版本 {doc_ver} 低于目标插件最低兼容版本 {}",
                target.min_compatible_version
            ),
        });
        VersionRelation::Incompatible
    };

    let param_count = match doc {
        DecodedDocument::Preset(preset) => match &preset.payload {
            FxpPayload::Parameters(params) => params.len(),
            FxpPayload::OpaqueChunk(_) => preset.num_params_hint.max(0) as usize,
        },
        DecodedDocument::Bank(bank) => match &bank.payload {
            FxbPayload::RegularPrograms(programs) => programs
                .first()
                .map(|p| match &p.payload {
                    FxpPayload::Parameters(params) => params.len(),
                    FxpPayload::OpaqueChunk(_) => p.num_params_hint.max(0) as usize,
                })
                .unwrap_or(0),
            FxbPayload::OpaqueChunk(_) => target.expected_parameter_count,
        },
    };
    let parameter_count_diff = (param_count as isize) - (target.expected_parameter_count as isize);
    if parameter_count_diff != 0 && !doc.container_kind().is_opaque_chunk() {
        findings.push(CompatibilityFinding {
            severity: FindingSeverity::Warning,
            code: "PARAM_COUNT_DIFF".to_string(),
            message_zh: format!(
                "参数数量存在差异：文件 {param_count} 个，目标插件期望 {} 个",
                target.expected_parameter_count
            ),
        });
    }

    if target.prefers_opaque_chunk && !doc.container_kind().is_opaque_chunk() {
        findings.push(CompatibilityFinding {
            severity: FindingSeverity::Warning,
            code: "CHUNK_EXPECTED".to_string(),
            message_zh: "目标插件偏好不透明数据块格式，当前文件为参数数组格式".to_string(),
        });
    }

    let has_error = findings
        .iter()
        .any(|f| f.severity == FindingSeverity::Error);

    CompatibilityReport {
        is_compatible: !has_error,
        fx_id_match,
        version_relation,
        parameter_count_diff,
        findings,
    }
}

pub fn migrate_preset_parameters(
    preset: &FxpPreset,
    target: &PluginTargetSpec,
    plan: &MigrationPlan,
) -> Result<FxpPreset, CodecError> {
    let source_params = match &preset.payload {
        FxpPayload::Parameters(params) => params,
        FxpPayload::OpaqueChunk(_) => return Err(CodecError::PayloadKindMismatch),
    };
    let mut target_params = vec![plan.fallback_value; target.expected_parameter_count];
    if plan.fill_missing_with_defaults {
        for (idx, val_bps) in &target.default_parameters {
            if let Some(slot) = target_params.get_mut(*idx) {
                *slot = (*val_bps as f32) / 10000.0;
            }
        }
    }
    for rule in &plan.rules {
        if rule.target_index >= target_params.len() {
            return Err(CodecError::MigrationTargetInvalid(format!(
                "目标参数槽位 {} 超出目标插件参数总数 {}",
                rule.target_index,
                target_params.len()
            )));
        }
        let src_val =
            *source_params
                .get(rule.source_index)
                .ok_or(CodecError::MigrationTargetInvalid(format!(
                    "源参数槽位 {} 超出源预设参数总数 {}",
                    rule.source_index,
                    source_params.len()
                )))?;
        target_params[rule.target_index] = rule.apply(src_val)?;
    }

    let mut migrated = FxpPreset::new_params(
        target.fx_id,
        target.fx_version,
        preset.name.clone(),
        target_params,
    )?;
    migrated.metadata = preset.metadata.clone();
    migrated.metadata.insert(
        "migrated_from_fx_id".to_string(),
        preset.fx_id.to_lossy_tag(),
    );
    migrated.metadata.insert(
        "migrated_from_version".to_string(),
        preset.fx_version.to_string(),
    );
    Ok(migrated)
}

pub fn migrate_bank_parameters(
    bank: &FxbBank,
    target: &PluginTargetSpec,
    plan: &MigrationPlan,
) -> Result<FxbBank, CodecError> {
    let programs = match &bank.payload {
        FxbPayload::RegularPrograms(programs) => programs,
        FxbPayload::OpaqueChunk(_) => return Err(CodecError::PayloadKindMismatch),
    };
    let mut migrated_programs = Vec::with_capacity(programs.len());
    for prog in programs {
        migrated_programs.push(migrate_preset_parameters(prog, target, plan)?);
    }
    let mut migrated_bank = FxbBank::new_regular(
        target.fx_id,
        target.fx_version,
        bank.current_program,
        migrated_programs,
    )?;
    migrated_bank.reserved = bank.reserved;
    migrated_bank.metadata = bank.metadata.clone();
    Ok(migrated_bank)
}

pub fn diff_presets(
    before: &FxpPreset,
    after: &FxpPreset,
    epsilon: f32,
) -> Result<PresetDiffReport, CodecError> {
    if !epsilon.is_finite() || epsilon < 0.0 {
        return Err(CodecError::PolicyViolation(
            "参数差异阈值必须是非负有限浮点数".to_string(),
        ));
    }
    let mut parameter_deltas = Vec::new();
    let (
        parameter_count_before,
        parameter_count_after,
        chunk_changed,
        chunk_len_before,
        chunk_len_after,
    ) = match (&before.payload, &after.payload) {
        (FxpPayload::Parameters(a), FxpPayload::Parameters(b)) => {
            let common = a.len().min(b.len());
            for i in 0..common {
                let abs_diff = (a[i] - b[i]).abs();
                if abs_diff > epsilon {
                    parameter_deltas.push(ParameterDelta {
                        index: i,
                        before: a[i],
                        after: b[i],
                        abs_diff,
                    });
                }
            }
            (a.len(), b.len(), false, 0, 0)
        }
        (FxpPayload::OpaqueChunk(a), FxpPayload::OpaqueChunk(b)) => {
            (0, 0, a != b, a.len(), b.len())
        }
        (FxpPayload::Parameters(a), FxpPayload::OpaqueChunk(b)) => (a.len(), 0, true, 0, b.len()),
        (FxpPayload::OpaqueChunk(a), FxpPayload::Parameters(b)) => (0, b.len(), true, a.len(), 0),
    };

    Ok(PresetDiffReport {
        fx_id_changed: before.fx_id != after.fx_id,
        fx_version_changed: before.fx_version != after.fx_version,
        name_changed: before.name != after.name,
        before_name: before.name.clone(),
        after_name: after.name.clone(),
        payload_kind_changed: before.container_kind() != after.container_kind(),
        parameter_count_before,
        parameter_count_after,
        parameter_deltas,
        chunk_changed,
        chunk_len_before,
        chunk_len_after,
    })
}

pub fn diff_banks(
    before: &FxbBank,
    after: &FxbBank,
    epsilon: f32,
) -> Result<BankDiffReport, CodecError> {
    if !epsilon.is_finite() || epsilon < 0.0 {
        return Err(CodecError::PolicyViolation(
            "参数差异阈值必须是非负有限浮点数".to_string(),
        ));
    }
    let mut modified_slots = BTreeMap::new();
    let mut added_slots = BTreeSet::new();
    let mut removed_slots = BTreeSet::new();
    let (program_count_before, program_count_after, chunk_changed) =
        match (&before.payload, &after.payload) {
            (FxbPayload::RegularPrograms(a), FxbPayload::RegularPrograms(b)) => {
                let common = a.len().min(b.len());
                for i in 0..common {
                    let report = diff_presets(&a[i], &b[i], epsilon)?;
                    if !report.is_identical() {
                        modified_slots.insert(i, report);
                    }
                }
                for i in common..b.len() {
                    added_slots.insert(i);
                }
                for i in common..a.len() {
                    removed_slots.insert(i);
                }
                (a.len(), b.len(), false)
            }
            (FxbPayload::OpaqueChunk(a), FxbPayload::OpaqueChunk(b)) => (0, 0, a != b),
            (FxbPayload::RegularPrograms(a), FxbPayload::OpaqueChunk(_)) => (a.len(), 0, true),
            (FxbPayload::OpaqueChunk(_), FxbPayload::RegularPrograms(b)) => (0, b.len(), true),
        };

    Ok(BankDiffReport {
        fx_id_changed: before.fx_id != after.fx_id,
        fx_version_changed: before.fx_version != after.fx_version,
        current_program_changed: before.current_program != after.current_program,
        program_count_before,
        program_count_after,
        modified_slots,
        added_slots,
        removed_slots,
        chunk_changed,
    })
}

pub fn format_preset_summary_zh(preset: &FxpPreset) -> String {
    let payload_desc = match &preset.payload {
        FxpPayload::Parameters(params) => format!("参数 {} 个", params.len()),
        FxpPayload::OpaqueChunk(bytes) => format!("数据块 {} 字节", bytes.len()),
    };
    format!(
        "类型：{} | 插件：{} (v{}) | 名称：{} | 负载：{} | 指纹：0x{:016x}",
        preset.container_kind().label_zh(),
        preset.fx_id,
        preset.fx_version,
        preset.name,
        payload_desc,
        preset.fingerprint()
    )
}

pub fn format_bank_summary_zh(bank: &FxbBank) -> String {
    let payload_desc = match &bank.payload {
        FxbPayload::RegularPrograms(programs) => format!("槽位 {} 个", programs.len()),
        FxbPayload::OpaqueChunk(bytes) => format!("数据块 {} 字节", bytes.len()),
    };
    format!(
        "类型：{} | 插件：{} (v{}) | 当前槽位：{} | 负载：{} | 指纹：0x{:016x}",
        bank.container_kind().label_zh(),
        bank.fx_id,
        bank.fx_version,
        bank.current_program,
        payload_desc,
        bank.fingerprint()
    )
}

pub fn format_compatibility_report_zh(report: &CompatibilityReport) -> String {
    let status = if report.is_compatible {
        "兼容"
    } else {
        "不兼容"
    };
    let mut out = format!(
        "兼容性结论：{} | 版本关系：{} | 参数差值：{}",
        status,
        report.version_relation.label_zh(),
        report.parameter_count_diff
    );
    for finding in &report.findings {
        out.push_str(&format!(
            "\n- [{}] {}：{}",
            finding.severity.label_zh(),
            finding.code,
            finding.message_zh
        ));
    }
    out
}

#[cfg(test)]
mod tests;

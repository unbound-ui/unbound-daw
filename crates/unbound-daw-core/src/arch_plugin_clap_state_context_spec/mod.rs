use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const HEADER_MAGIC: [u8; 4] = *b"CLSC";
const HEADER_LEN: usize = 24;
const SCHEMA_VERSION_V1: u16 = 1;
const SCHEMA_VERSION_V2: u16 = 2;
const FLAG_PORTABLE: u16 = 1 << 0;
const FLAG_PROJECT_RELATIVE_PATHS: u16 = 1 << 1;
const FLAG_EMBEDDED_BLOBS: u16 = 1 << 2;
const FLAG_HOST_FALLBACK_USED: u16 = 1 << 3;
const FLAG_CHECKSUM_PRESENT: u16 = 1 << 4;
const VALID_FLAG_MASK: u16 = FLAG_PORTABLE
    | FLAG_PROJECT_RELATIVE_PATHS
    | FLAG_EMBEDDED_BLOBS
    | FLAG_HOST_FALLBACK_USED
    | FLAG_CHECKSUM_PRESENT;
const BPS_SCALE: u64 = 10_000;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClapStateContextKind {
    Preset,
    Duplicate,
    Project,
}

impl ClapStateContextKind {
    pub fn from_code(code: u8) -> Option<Self> {
        match code {
            1 => Some(Self::Preset),
            2 => Some(Self::Duplicate),
            3 => Some(Self::Project),
            _ => None,
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::Preset => 1,
            Self::Duplicate => 2,
            Self::Project => 3,
        }
    }

    pub fn marker_name(self) -> &'static str {
        match self {
            Self::Preset => "clap.state-context.preset",
            Self::Duplicate => "clap.state-context.duplicate",
            Self::Project => "clap.state-context.project",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Preset => "预设上下文",
            Self::Duplicate => "复制上下文",
            Self::Project => "工程上下文",
        }
    }

    pub fn requires_portable_payload(self) -> bool {
        matches!(self, Self::Preset)
    }

    pub fn allows_project_relative_paths(self) -> bool {
        matches!(self, Self::Duplicate | Self::Project)
    }

    pub fn allows_embedded_blobs(self) -> bool {
        matches!(self, Self::Duplicate | Self::Project)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClapStateExtensionSupport {
    StateOnly,
    StateContextV1,
    StateContextV2,
}

impl ClapStateExtensionSupport {
    pub fn supports_context_api(self) -> bool {
        !matches!(self, Self::StateOnly)
    }

    pub fn supports_checksum_header(self) -> bool {
        matches!(self, Self::StateContextV2)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::StateOnly => "仅基础状态接口",
            Self::StateContextV1 => "状态上下文扩展 V1",
            Self::StateContextV2 => "状态上下文扩展 V2",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StateOperationDirection {
    Save,
    Load,
}

impl StateOperationDirection {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Save => "保存",
            Self::Load => "加载",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FallbackDecisionKind {
    DirectContextApi,
    FallbackToBaseState,
    CrossContextAdapted,
    Rejected,
}

impl FallbackDecisionKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::DirectContextApi => "直连上下文接口",
            Self::FallbackToBaseState => "回退基础状态接口",
            Self::CrossContextAdapted => "跨上下文兼容适配",
            Self::Rejected => "已拒绝",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Error,
}

impl DiagnosticSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Info => "信息",
            Self::Warning => "警告",
            Self::Error => "错误",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ClapStateContextFlags {
    pub portable: bool,
    pub has_project_relative_paths: bool,
    pub has_embedded_blobs: bool,
    pub host_fallback_used: bool,
    pub checksum_present: bool,
}

impl ClapStateContextFlags {
    pub fn preset_default() -> Self {
        Self {
            portable: true,
            has_project_relative_paths: false,
            has_embedded_blobs: false,
            host_fallback_used: false,
            checksum_present: false,
        }
    }

    pub fn project_default() -> Self {
        Self {
            portable: false,
            has_project_relative_paths: true,
            has_embedded_blobs: false,
            host_fallback_used: false,
            checksum_present: false,
        }
    }

    pub fn to_bits(self) -> u16 {
        let mut bits = 0_u16;
        if self.portable {
            bits |= FLAG_PORTABLE;
        }
        if self.has_project_relative_paths {
            bits |= FLAG_PROJECT_RELATIVE_PATHS;
        }
        if self.has_embedded_blobs {
            bits |= FLAG_EMBEDDED_BLOBS;
        }
        if self.host_fallback_used {
            bits |= FLAG_HOST_FALLBACK_USED;
        }
        if self.checksum_present {
            bits |= FLAG_CHECKSUM_PRESENT;
        }
        bits
    }

    pub fn from_bits(bits: u16) -> Result<Self, ClapStateContextError> {
        if (bits & !VALID_FLAG_MASK) != 0 {
            return Err(ClapStateContextError::UnknownHeaderFlags { bits });
        }
        Ok(Self {
            portable: (bits & FLAG_PORTABLE) != 0,
            has_project_relative_paths: (bits & FLAG_PROJECT_RELATIVE_PATHS) != 0,
            has_embedded_blobs: (bits & FLAG_EMBEDDED_BLOBS) != 0,
            host_fallback_used: (bits & FLAG_HOST_FALLBACK_USED) != 0,
            checksum_present: (bits & FLAG_CHECKSUM_PRESENT) != 0,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClapStateSizeLimitSpec {
    pub preset_max_bytes: u64,
    pub duplicate_max_bytes: u64,
    pub project_max_bytes: u64,
    pub min_payload_bytes: u64,
    pub max_header_bytes: u64,
    pub warning_ratio_bps: u16,
}

impl Default for ClapStateSizeLimitSpec {
    fn default() -> Self {
        Self {
            preset_max_bytes: 1_048_576,
            duplicate_max_bytes: 8_388_608,
            project_max_bytes: 67_108_864,
            min_payload_bytes: 1,
            max_header_bytes: HEADER_LEN as u64,
            warning_ratio_bps: 8_000,
        }
    }
}

impl ClapStateSizeLimitSpec {
    pub fn limit_for(&self, context: ClapStateContextKind) -> u64 {
        match context {
            ClapStateContextKind::Preset => self.preset_max_bytes,
            ClapStateContextKind::Duplicate => self.duplicate_max_bytes,
            ClapStateContextKind::Project => self.project_max_bytes,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClapStateFallbackPolicy {
    pub allow_base_fallback_for_preset: bool,
    pub allow_base_fallback_for_duplicate: bool,
    pub allow_base_fallback_for_project: bool,
    pub allow_cross_context_load: bool,
    pub reject_non_portable_preset: bool,
    pub reject_project_paths_in_preset: bool,
    pub reject_embedded_blobs_in_preset: bool,
    pub strict_checksum_verification: bool,
}

impl Default for ClapStateFallbackPolicy {
    fn default() -> Self {
        Self {
            allow_base_fallback_for_preset: true,
            allow_base_fallback_for_duplicate: true,
            allow_base_fallback_for_project: true,
            allow_cross_context_load: true,
            reject_non_portable_preset: true,
            reject_project_paths_in_preset: true,
            reject_embedded_blobs_in_preset: true,
            strict_checksum_verification: true,
        }
    }
}

impl ClapStateFallbackPolicy {
    pub fn strict() -> Self {
        Self {
            allow_base_fallback_for_preset: false,
            allow_base_fallback_for_duplicate: false,
            allow_base_fallback_for_project: false,
            allow_cross_context_load: false,
            reject_non_portable_preset: true,
            reject_project_paths_in_preset: true,
            reject_embedded_blobs_in_preset: true,
            strict_checksum_verification: true,
        }
    }

    pub fn allows_base_fallback(&self, context: ClapStateContextKind) -> bool {
        match context {
            ClapStateContextKind::Preset => self.allow_base_fallback_for_preset,
            ClapStateContextKind::Duplicate => self.allow_base_fallback_for_duplicate,
            ClapStateContextKind::Project => self.allow_base_fallback_for_project,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClapStateContextHeader {
    pub schema_version: u16,
    pub context_kind: ClapStateContextKind,
    pub flags: ClapStateContextFlags,
    pub payload_bytes: u64,
    pub checksum_fnv64: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClapStateContextRequest {
    pub plugin_id: String,
    pub direction: StateOperationDirection,
    pub requested_context: ClapStateContextKind,
    pub source_context: Option<ClapStateContextKind>,
    pub plugin_support: ClapStateExtensionSupport,
    pub schema_version: u16,
    pub declared_payload_bytes: u64,
    pub actual_payload_bytes: u64,
    pub flags: ClapStateContextFlags,
    pub checksum_verified: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClapStateValidationReport {
    pub plugin_id: String,
    pub direction: StateOperationDirection,
    pub effective_context: ClapStateContextKind,
    pub decision: FallbackDecisionKind,
    pub severity: DiagnosticSeverity,
    pub used_fallback: bool,
    pub limit_bytes: u64,
    pub payload_bytes: u64,
    pub remaining_budget_bytes: u64,
    pub utilization_bps: u16,
    pub warnings_zh: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClapPluginStateProfile {
    pub plugin_id: String,
    pub support: ClapStateExtensionSupport,
    pub preferred_context: ClapStateContextKind,
    pub last_payload_bytes: u64,
    pub last_decision: FallbackDecisionKind,
    pub fallback_count: u64,
    pub warning_count: u64,
    pub contexts_seen: BTreeSet<ClapStateContextKind>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClapSessionAuditSummary {
    pub total_plugins: usize,
    pub context_api_plugins: usize,
    pub state_only_plugins: usize,
    pub total_fallback_events: u64,
    pub total_warning_events: u64,
    pub count_by_context: BTreeMap<ClapStateContextKind, usize>,
    pub manifest_fingerprint_fnv64: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClapStateContextRegistry {
    profiles: BTreeMap<String, ClapPluginStateProfile>,
    limits: ClapStateSizeLimitSpec,
    policy: ClapStateFallbackPolicy,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClapStateContextError {
    EmptyPluginId,
    InvalidSizeLimit {
        field_zh: &'static str,
        value: u64,
    },
    LimitOrderingViolation {
        preset_max: u64,
        duplicate_max: u64,
        project_max: u64,
    },
    InvalidWarningRatioBps {
        ratio_bps: u16,
    },
    InvalidHeaderLength {
        expected: usize,
        actual: usize,
    },
    InvalidHeaderMagic {
        found: [u8; 4],
    },
    UnsupportedSchemaVersion {
        version: u16,
    },
    InvalidContextCode {
        code: u8,
    },
    UnknownHeaderFlags {
        bits: u16,
    },
    ChecksumFlagMismatch {
        flag_present: bool,
        value_present: bool,
    },
    HeaderReservedNonZero {
        byte: u8,
    },
    PayloadLengthMismatch {
        declared_bytes: u64,
        actual_bytes: u64,
    },
    PayloadBelowMinimum {
        min_bytes: u64,
        actual_bytes: u64,
    },
    PayloadExceedsLimit {
        context: ClapStateContextKind,
        limit_bytes: u64,
        actual_bytes: u64,
    },
    HeaderExceedsLimit {
        max_header_bytes: u64,
        actual_header_bytes: u64,
    },
    PresetRequiresPortableFlag,
    PresetForbidsProjectRelativePaths,
    PresetForbidsEmbeddedBlobs,
    FallbackNotAllowed {
        context: ClapStateContextKind,
        support: ClapStateExtensionSupport,
    },
    CrossContextIncompatible {
        source: ClapStateContextKind,
        target: ClapStateContextKind,
    },
    ChecksumVerificationFailed {
        context: ClapStateContextKind,
    },
    ChecksumMissingWhenRequired {
        context: ClapStateContextKind,
    },
    DuplicatePluginId {
        plugin_id: String,
    },
    EnvelopeTruncated {
        header_len: usize,
        available_bytes: usize,
    },
}

impl ClapStateContextError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::EmptyPluginId => "CLAP_SC_EMPTY_PLUGIN_ID",
            Self::InvalidSizeLimit { .. } => "CLAP_SC_INVALID_SIZE_LIMIT",
            Self::LimitOrderingViolation { .. } => "CLAP_SC_LIMIT_ORDERING",
            Self::InvalidWarningRatioBps { .. } => "CLAP_SC_INVALID_WARNING_BPS",
            Self::InvalidHeaderLength { .. } => "CLAP_SC_INVALID_HEADER_LEN",
            Self::InvalidHeaderMagic { .. } => "CLAP_SC_INVALID_MAGIC",
            Self::UnsupportedSchemaVersion { .. } => "CLAP_SC_UNSUPPORTED_VERSION",
            Self::InvalidContextCode { .. } => "CLAP_SC_INVALID_CONTEXT_CODE",
            Self::UnknownHeaderFlags { .. } => "CLAP_SC_UNKNOWN_FLAGS",
            Self::ChecksumFlagMismatch { .. } => "CLAP_SC_CHECKSUM_FLAG_MISMATCH",
            Self::HeaderReservedNonZero { .. } => "CLAP_SC_RESERVED_NON_ZERO",
            Self::PayloadLengthMismatch { .. } => "CLAP_SC_PAYLOAD_LEN_MISMATCH",
            Self::PayloadBelowMinimum { .. } => "CLAP_SC_PAYLOAD_BELOW_MIN",
            Self::PayloadExceedsLimit { .. } => "CLAP_SC_PAYLOAD_EXCEEDS_LIMIT",
            Self::HeaderExceedsLimit { .. } => "CLAP_SC_HEADER_EXCEEDS_LIMIT",
            Self::PresetRequiresPortableFlag => "CLAP_SC_PRESET_NOT_PORTABLE",
            Self::PresetForbidsProjectRelativePaths => "CLAP_SC_PRESET_PROJECT_PATH",
            Self::PresetForbidsEmbeddedBlobs => "CLAP_SC_PRESET_EMBEDDED_BLOB",
            Self::FallbackNotAllowed { .. } => "CLAP_SC_FALLBACK_DISALLOWED",
            Self::CrossContextIncompatible { .. } => "CLAP_SC_CROSS_CONTEXT_REJECTED",
            Self::ChecksumVerificationFailed { .. } => "CLAP_SC_CHECKSUM_FAILED",
            Self::ChecksumMissingWhenRequired { .. } => "CLAP_SC_CHECKSUM_MISSING",
            Self::DuplicatePluginId { .. } => "CLAP_SC_DUPLICATE_PLUGIN",
            Self::EnvelopeTruncated { .. } => "CLAP_SC_ENVELOPE_TRUNCATED",
        }
    }

    pub fn message_zh(&self) -> String {
        match self {
            Self::EmptyPluginId => String::from("插件标识不能为空"),
            Self::InvalidSizeLimit { field_zh, value } => {
                format!("大小上限配置无效：{field_zh} 当前值为 {value}")
            }
            Self::LimitOrderingViolation {
                preset_max,
                duplicate_max,
                project_max,
            } => format!(
                "上下文大小上限必须满足 预设 <= 复制 <= 工程，当前为 {preset_max} / {duplicate_max} / {project_max}"
            ),
            Self::InvalidWarningRatioBps { ratio_bps } => {
                format!("告警阈值基点无效：{ratio_bps}，有效范围为 1..=10000")
            }
            Self::InvalidHeaderLength { expected, actual } => {
                format!("上下文标记头长度无效：期望 {expected} 字节，实际 {actual} 字节")
            }
            Self::InvalidHeaderMagic { found } => {
                format!(
                    "上下文标记头魔数无效：收到 [{:02x}, {:02x}, {:02x}, {:02x}]",
                    found[0], found[1], found[2], found[3]
                )
            }
            Self::UnsupportedSchemaVersion { version } => {
                format!("不支持的上下文模式版本号：{version}，仅支持 1 或 2")
            }
            Self::InvalidContextCode { code } => {
                format!("无效的 CLAP 状态上下文编码：{code}，仅支持 1、2、3")
            }
            Self::UnknownHeaderFlags { bits } => {
                format!("上下文标记头包含未知标志位：0x{bits:04x}")
            }
            Self::ChecksumFlagMismatch {
                flag_present,
                value_present,
            } => format!(
                "校验和标志位与字段状态不一致：标志位={flag_present}，字段存在={value_present}"
            ),
            Self::HeaderReservedNonZero { byte } => {
                format!("上下文标记头保留字节必须为 0，实际值为 0x{byte:02x}")
            }
            Self::PayloadLengthMismatch {
                declared_bytes,
                actual_bytes,
            } => format!(
                "载荷字节数不一致：标记头声明 {declared_bytes} 字节，实际 {actual_bytes} 字节"
            ),
            Self::PayloadBelowMinimum {
                min_bytes,
                actual_bytes,
            } => format!("载荷字节数低于最小要求：最小 {min_bytes} 字节，实际 {actual_bytes} 字节"),
            Self::PayloadExceedsLimit {
                context,
                limit_bytes,
                actual_bytes,
            } => format!(
                "{}载荷超出上限：上限 {limit_bytes} 字节，实际 {actual_bytes} 字节",
                context.label_zh()
            ),
            Self::HeaderExceedsLimit {
                max_header_bytes,
                actual_header_bytes,
            } => format!(
                "上下文标记头超出上限：上限 {max_header_bytes} 字节，实际 {actual_header_bytes} 字节"
            ),
            Self::PresetRequiresPortableFlag => {
                String::from("预设上下文必须启用可移植标记以保证跨工程加载安全")
            }
            Self::PresetForbidsProjectRelativePaths => {
                String::from("预设上下文禁止携带工程相对路径引用")
            }
            Self::PresetForbidsEmbeddedBlobs => {
                String::from("预设上下文禁止携带嵌入式二进制大对象")
            }
            Self::FallbackNotAllowed { context, support } => format!(
                "{}不允许从{}回退至基础状态接口",
                context.label_zh(),
                support.label_zh()
            ),
            Self::CrossContextIncompatible { source, target } => format!(
                "跨上下文加载不兼容：无法将{}数据加载到{}",
                source.label_zh(),
                target.label_zh()
            ),
            Self::ChecksumVerificationFailed { context } => {
                format!("{}状态数据校验和验证失败，可能存在损坏", context.label_zh())
            }
            Self::ChecksumMissingWhenRequired { context } => {
                format!("{}在严格校验策略下缺少必需的校验和", context.label_zh())
            }
            Self::DuplicatePluginId { plugin_id } => {
                format!("注册表中已存在相同插件标识：{plugin_id}")
            }
            Self::EnvelopeTruncated {
                header_len,
                available_bytes,
            } => format!(
                "上下文封包已截断：头长度 {header_len} 字节，可用总长度 {available_bytes} 字节"
            ),
        }
    }
}

impl fmt::Display for ClapStateContextError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}] {}", self.code(), self.message_zh())
    }
}

impl Error for ClapStateContextError {}

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

pub fn validate_size_limits(spec: &ClapStateSizeLimitSpec) -> Result<(), ClapStateContextError> {
    if spec.preset_max_bytes == 0 {
        return Err(ClapStateContextError::InvalidSizeLimit {
            field_zh: "预设最大字节数",
            value: spec.preset_max_bytes,
        });
    }
    if spec.duplicate_max_bytes == 0 {
        return Err(ClapStateContextError::InvalidSizeLimit {
            field_zh: "复制最大字节数",
            value: spec.duplicate_max_bytes,
        });
    }
    if spec.project_max_bytes == 0 {
        return Err(ClapStateContextError::InvalidSizeLimit {
            field_zh: "工程最大字节数",
            value: spec.project_max_bytes,
        });
    }
    if spec.max_header_bytes < HEADER_LEN as u64 {
        return Err(ClapStateContextError::InvalidSizeLimit {
            field_zh: "标记头最大字节数",
            value: spec.max_header_bytes,
        });
    }
    if spec.min_payload_bytes > spec.preset_max_bytes {
        return Err(ClapStateContextError::InvalidSizeLimit {
            field_zh: "最小载荷字节数",
            value: spec.min_payload_bytes,
        });
    }
    if !(spec.preset_max_bytes <= spec.duplicate_max_bytes
        && spec.duplicate_max_bytes <= spec.project_max_bytes)
    {
        return Err(ClapStateContextError::LimitOrderingViolation {
            preset_max: spec.preset_max_bytes,
            duplicate_max: spec.duplicate_max_bytes,
            project_max: spec.project_max_bytes,
        });
    }
    if spec.warning_ratio_bps == 0 || spec.warning_ratio_bps > BPS_SCALE as u16 {
        return Err(ClapStateContextError::InvalidWarningRatioBps {
            ratio_bps: spec.warning_ratio_bps,
        });
    }
    Ok(())
}

pub fn encode_context_header(
    header: &ClapStateContextHeader,
) -> Result<[u8; HEADER_LEN], ClapStateContextError> {
    if header.schema_version != SCHEMA_VERSION_V1 && header.schema_version != SCHEMA_VERSION_V2 {
        return Err(ClapStateContextError::UnsupportedSchemaVersion {
            version: header.schema_version,
        });
    }
    let value_present = header.checksum_fnv64.is_some();
    if header.flags.checksum_present != value_present {
        return Err(ClapStateContextError::ChecksumFlagMismatch {
            flag_present: header.flags.checksum_present,
            value_present,
        });
    }

    let mut out = [0_u8; HEADER_LEN];
    out[0..4].copy_from_slice(&HEADER_MAGIC);
    out[4..6].copy_from_slice(&header.schema_version.to_le_bytes());
    out[6] = header.context_kind.code();
    out[7] = 0;
    out[8..10].copy_from_slice(&header.flags.to_bits().to_le_bytes());
    out[10..12].copy_from_slice(&0_u16.to_le_bytes());
    out[12..20].copy_from_slice(&header.payload_bytes.to_le_bytes());
    let checksum = match header.checksum_fnv64 {
        Some(v) => v as u32 ^ (v >> 32) as u32,
        None => 0_u32,
    };
    out[20..24].copy_from_slice(&checksum.to_le_bytes());
    Ok(out)
}

pub fn checksum_tag32(checksum_fnv64: u64) -> u32 {
    (checksum_fnv64 as u32) ^ ((checksum_fnv64 >> 32) as u32)
}

pub fn decode_context_header(
    bytes: &[u8],
) -> Result<(ClapStateContextHeader, Option<u32>), ClapStateContextError> {
    if bytes.len() < HEADER_LEN {
        return Err(ClapStateContextError::InvalidHeaderLength {
            expected: HEADER_LEN,
            actual: bytes.len(),
        });
    }
    let magic = [bytes[0], bytes[1], bytes[2], bytes[3]];
    if magic != HEADER_MAGIC {
        return Err(ClapStateContextError::InvalidHeaderMagic { found: magic });
    }
    let schema_version = u16::from_le_bytes([bytes[4], bytes[5]]);
    if schema_version != SCHEMA_VERSION_V1 && schema_version != SCHEMA_VERSION_V2 {
        return Err(ClapStateContextError::UnsupportedSchemaVersion {
            version: schema_version,
        });
    }
    let context_code = bytes[6];
    let context_kind = ClapStateContextKind::from_code(context_code)
        .ok_or(ClapStateContextError::InvalidContextCode { code: context_code })?;
    if bytes[7] != 0 {
        return Err(ClapStateContextError::HeaderReservedNonZero { byte: bytes[7] });
    }
    let flag_bits = u16::from_le_bytes([bytes[8], bytes[9]]);
    let flags = ClapStateContextFlags::from_bits(flag_bits)?;
    if bytes[10] != 0 {
        return Err(ClapStateContextError::HeaderReservedNonZero { byte: bytes[10] });
    }
    if bytes[11] != 0 {
        return Err(ClapStateContextError::HeaderReservedNonZero { byte: bytes[11] });
    }
    let payload_bytes = u64::from_le_bytes([
        bytes[12], bytes[13], bytes[14], bytes[15], bytes[16], bytes[17], bytes[18], bytes[19],
    ]);
    let tag32 = u32::from_le_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    let checksum_tag = if flags.checksum_present {
        Some(tag32)
    } else {
        None
    };
    let checksum_fnv64 = if flags.checksum_present {
        Some(u64::from(tag32))
    } else {
        None
    };
    Ok((
        ClapStateContextHeader {
            schema_version,
            context_kind,
            flags,
            payload_bytes,
            checksum_fnv64,
        },
        checksum_tag,
    ))
}

pub fn resolve_context_compatibility(
    target: ClapStateContextKind,
    source: ClapStateContextKind,
    allow_cross_context_load: bool,
) -> Result<(ClapStateContextKind, FallbackDecisionKind, Option<String>), ClapStateContextError> {
    if source == target {
        return Ok((target, FallbackDecisionKind::DirectContextApi, None));
    }
    if !allow_cross_context_load {
        return Err(ClapStateContextError::CrossContextIncompatible { source, target });
    }
    match (source, target) {
        (ClapStateContextKind::Preset, ClapStateContextKind::Project)
        | (ClapStateContextKind::Preset, ClapStateContextKind::Duplicate)
        | (ClapStateContextKind::Duplicate, ClapStateContextKind::Project) => Ok((
            target,
            FallbackDecisionKind::CrossContextAdapted,
            Some(format!(
                "已从{}兼容适配加载至{}",
                source.label_zh(),
                target.label_zh()
            )),
        )),
        _ => Err(ClapStateContextError::CrossContextIncompatible { source, target }),
    }
}

pub fn validate_state_operation(
    limits: &ClapStateSizeLimitSpec,
    policy: &ClapStateFallbackPolicy,
    request: &ClapStateContextRequest,
) -> Result<ClapStateValidationReport, ClapStateContextError> {
    validate_size_limits(limits)?;
    if request.plugin_id.trim().is_empty() {
        return Err(ClapStateContextError::EmptyPluginId);
    }
    if request.schema_version != SCHEMA_VERSION_V1 && request.schema_version != SCHEMA_VERSION_V2 {
        return Err(ClapStateContextError::UnsupportedSchemaVersion {
            version: request.schema_version,
        });
    }
    if request.declared_payload_bytes != request.actual_payload_bytes {
        return Err(ClapStateContextError::PayloadLengthMismatch {
            declared_bytes: request.declared_payload_bytes,
            actual_bytes: request.actual_payload_bytes,
        });
    }
    if (HEADER_LEN as u64) > limits.max_header_bytes {
        return Err(ClapStateContextError::HeaderExceedsLimit {
            max_header_bytes: limits.max_header_bytes,
            actual_header_bytes: HEADER_LEN as u64,
        });
    }
    if request.actual_payload_bytes < limits.min_payload_bytes {
        return Err(ClapStateContextError::PayloadBelowMinimum {
            min_bytes: limits.min_payload_bytes,
            actual_bytes: request.actual_payload_bytes,
        });
    }

    let limit_bytes = limits.limit_for(request.requested_context);
    if request.actual_payload_bytes > limit_bytes {
        return Err(ClapStateContextError::PayloadExceedsLimit {
            context: request.requested_context,
            limit_bytes,
            actual_bytes: request.actual_payload_bytes,
        });
    }

    if request.requested_context == ClapStateContextKind::Preset {
        if policy.reject_non_portable_preset && !request.flags.portable {
            return Err(ClapStateContextError::PresetRequiresPortableFlag);
        }
        if policy.reject_project_paths_in_preset && request.flags.has_project_relative_paths {
            return Err(ClapStateContextError::PresetForbidsProjectRelativePaths);
        }
        if policy.reject_embedded_blobs_in_preset && request.flags.has_embedded_blobs {
            return Err(ClapStateContextError::PresetForbidsEmbeddedBlobs);
        }
    }

    if policy.strict_checksum_verification && request.schema_version == SCHEMA_VERSION_V2 {
        match request.checksum_verified {
            Some(true) => {}
            Some(false) => {
                return Err(ClapStateContextError::ChecksumVerificationFailed {
                    context: request.requested_context,
                });
            }
            None => {
                if request.direction == StateOperationDirection::Load {
                    return Err(ClapStateContextError::ChecksumMissingWhenRequired {
                        context: request.requested_context,
                    });
                }
            }
        }
    } else if request.checksum_verified == Some(false) {
        return Err(ClapStateContextError::ChecksumVerificationFailed {
            context: request.requested_context,
        });
    }

    let mut warnings_zh = Vec::new();
    let mut used_fallback = false;
    let mut effective_context = request.requested_context;
    let mut decision = FallbackDecisionKind::DirectContextApi;

    if !request.plugin_support.supports_context_api() {
        if !policy.allows_base_fallback(request.requested_context) {
            return Err(ClapStateContextError::FallbackNotAllowed {
                context: request.requested_context,
                support: request.plugin_support,
            });
        }
        used_fallback = true;
        decision = FallbackDecisionKind::FallbackToBaseState;
        warnings_zh.push(format!(
            "插件仅支持基础状态接口，{}已回退保存或加载",
            request.requested_context.label_zh()
        ));
    }

    if request.direction == StateOperationDirection::Load {
        if let Some(source) = request.source_context {
            let (resolved, compat_decision, compat_warning) = resolve_context_compatibility(
                request.requested_context,
                source,
                policy.allow_cross_context_load,
            )?;
            effective_context = resolved;
            if compat_decision == FallbackDecisionKind::CrossContextAdapted && !used_fallback {
                decision = compat_decision;
            }
            if let Some(msg) = compat_warning {
                warnings_zh.push(msg);
            }
        }
    }

    if request.flags.host_fallback_used && !used_fallback {
        used_fallback = true;
        warnings_zh.push(String::from("状态标记头记录本次数据来自宿主回退序列化"));
    }

    let utilization_raw = u128::from(request.actual_payload_bytes)
        .saturating_mul(u128::from(BPS_SCALE))
        / u128::from(limit_bytes);
    let utilization_bps = if utilization_raw > u128::from(BPS_SCALE) {
        BPS_SCALE as u16
    } else {
        utilization_raw as u16
    };
    let remaining_budget_bytes = limit_bytes.saturating_sub(request.actual_payload_bytes);

    if utilization_bps >= limits.warning_ratio_bps {
        warnings_zh.push(format!(
            "{}载荷占用率达 {}%，接近上限",
            effective_context.label_zh(),
            utilization_bps / 100
        ));
    }

    let severity = if warnings_zh.is_empty() {
        DiagnosticSeverity::Info
    } else {
        DiagnosticSeverity::Warning
    };

    Ok(ClapStateValidationReport {
        plugin_id: request.plugin_id.clone(),
        direction: request.direction,
        effective_context,
        decision,
        severity,
        used_fallback,
        limit_bytes,
        payload_bytes: request.actual_payload_bytes,
        remaining_budget_bytes,
        utilization_bps,
        warnings_zh,
    })
}

pub fn build_context_envelope(
    context_kind: ClapStateContextKind,
    mut flags: ClapStateContextFlags,
    schema_version: u16,
    payload: &[u8],
    with_checksum: bool,
) -> Result<Vec<u8>, ClapStateContextError> {
    let checksum_fnv64 = if with_checksum {
        flags.checksum_present = true;
        Some(fnv1a_64(payload))
    } else {
        flags.checksum_present = false;
        None
    };
    let header = ClapStateContextHeader {
        schema_version,
        context_kind,
        flags,
        payload_bytes: payload.len() as u64,
        checksum_fnv64,
    };
    let encoded_header = encode_context_header(&header)?;
    let mut envelope = Vec::with_capacity(HEADER_LEN.saturating_add(payload.len()));
    envelope.extend_from_slice(&encoded_header);
    envelope.extend_from_slice(payload);
    Ok(envelope)
}

pub fn verify_context_envelope(
    plugin_id: &str,
    envelope: &[u8],
    expected_context: ClapStateContextKind,
    plugin_support: ClapStateExtensionSupport,
    limits: &ClapStateSizeLimitSpec,
    policy: &ClapStateFallbackPolicy,
) -> Result<ClapStateValidationReport, ClapStateContextError> {
    if envelope.len() < HEADER_LEN {
        return Err(ClapStateContextError::EnvelopeTruncated {
            header_len: HEADER_LEN,
            available_bytes: envelope.len(),
        });
    }
    let (header, checksum_tag) = decode_context_header(&envelope[..HEADER_LEN])?;
    let payload = &envelope[HEADER_LEN..];
    let checksum_verified = match checksum_tag {
        Some(expected_tag) => {
            let computed = checksum_tag32(fnv1a_64(payload));
            Some(computed == expected_tag)
        }
        None => None,
    };
    let req = ClapStateContextRequest {
        plugin_id: plugin_id.to_string(),
        direction: StateOperationDirection::Load,
        requested_context: expected_context,
        source_context: Some(header.context_kind),
        plugin_support,
        schema_version: header.schema_version,
        declared_payload_bytes: header.payload_bytes,
        actual_payload_bytes: payload.len() as u64,
        flags: header.flags,
        checksum_verified,
    };
    validate_state_operation(limits, policy, &req)
}

impl ClapStateContextRegistry {
    pub fn new(
        limits: ClapStateSizeLimitSpec,
        policy: ClapStateFallbackPolicy,
    ) -> Result<Self, ClapStateContextError> {
        validate_size_limits(&limits)?;
        Ok(Self {
            profiles: BTreeMap::new(),
            limits,
            policy,
        })
    }

    pub fn register_plugin(
        &mut self,
        plugin_id: &str,
        support: ClapStateExtensionSupport,
        preferred_context: ClapStateContextKind,
    ) -> Result<(), ClapStateContextError> {
        if plugin_id.trim().is_empty() {
            return Err(ClapStateContextError::EmptyPluginId);
        }
        if self.profiles.contains_key(plugin_id) {
            return Err(ClapStateContextError::DuplicatePluginId {
                plugin_id: plugin_id.to_string(),
            });
        }
        let mut contexts_seen = BTreeSet::new();
        contexts_seen.insert(preferred_context);
        self.profiles.insert(
            plugin_id.to_string(),
            ClapPluginStateProfile {
                plugin_id: plugin_id.to_string(),
                support,
                preferred_context,
                last_payload_bytes: 0,
                last_decision: FallbackDecisionKind::DirectContextApi,
                fallback_count: 0,
                warning_count: 0,
                contexts_seen,
            },
        );
        Ok(())
    }

    pub fn record_operation(
        &mut self,
        request: &ClapStateContextRequest,
    ) -> Result<ClapStateValidationReport, ClapStateContextError> {
        let report = validate_state_operation(&self.limits, &self.policy, request)?;
        if let Some(profile) = self.profiles.get_mut(&request.plugin_id) {
            profile.last_payload_bytes = report.payload_bytes;
            profile.last_decision = report.decision;
            profile.contexts_seen.insert(report.effective_context);
            if report.used_fallback {
                profile.fallback_count = profile.fallback_count.saturating_add(1);
            }
            profile.warning_count = profile
                .warning_count
                .saturating_add(report.warnings_zh.len() as u64);
        } else {
            let mut contexts_seen = BTreeSet::new();
            contexts_seen.insert(report.effective_context);
            self.profiles.insert(
                request.plugin_id.clone(),
                ClapPluginStateProfile {
                    plugin_id: request.plugin_id.clone(),
                    support: request.plugin_support,
                    preferred_context: request.requested_context,
                    last_payload_bytes: report.payload_bytes,
                    last_decision: report.decision,
                    fallback_count: u64::from(report.used_fallback),
                    warning_count: report.warnings_zh.len() as u64,
                    contexts_seen,
                },
            );
        }
        Ok(report)
    }

    pub fn get_profile(&self, plugin_id: &str) -> Option<&ClapPluginStateProfile> {
        self.profiles.get(plugin_id)
    }

    pub fn audit_summary(&self) -> ClapSessionAuditSummary {
        let mut context_api_plugins = 0_usize;
        let mut state_only_plugins = 0_usize;
        let mut total_fallback_events = 0_u64;
        let mut total_warning_events = 0_u64;
        let mut count_by_context: BTreeMap<ClapStateContextKind, usize> = BTreeMap::new();
        let mut manifest = String::from("CLAP_STATE_CONTEXT_SPEC_V1\n");

        for (id, profile) in &self.profiles {
            if profile.support.supports_context_api() {
                context_api_plugins = context_api_plugins.saturating_add(1);
            } else {
                state_only_plugins = state_only_plugins.saturating_add(1);
            }
            total_fallback_events = total_fallback_events.saturating_add(profile.fallback_count);
            total_warning_events = total_warning_events.saturating_add(profile.warning_count);
            for ctx in &profile.contexts_seen {
                let entry = count_by_context.entry(*ctx).or_insert(0);
                *entry = entry.saturating_add(1);
            }
            manifest.push_str(&format!(
                "{}|{}|{}|{}|{}\n",
                id,
                profile.support.label_zh(),
                profile.preferred_context.code(),
                profile.last_payload_bytes,
                profile.fallback_count
            ));
        }

        ClapSessionAuditSummary {
            total_plugins: self.profiles.len(),
            context_api_plugins,
            state_only_plugins,
            total_fallback_events,
            total_warning_events,
            count_by_context,
            manifest_fingerprint_fnv64: fnv1a_64(manifest.as_bytes()),
        }
    }
}

#[cfg(test)]
mod tests;

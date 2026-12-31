use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

pub const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
pub const FNV1A_64_PRIME: u64 = 0x0000_0100_0000_01b3;

pub const MAX_MODULE_ID_LEN: usize = 96;
pub const MAX_DISPLAY_NAME_LEN: usize = 128;
pub const MAX_VENDOR_LEN: usize = 128;
pub const MAX_PARAM_ID_LEN: usize = 64;
pub const MAX_PARAMETERS: usize = 256;
pub const MAX_ENUM_LABELS: usize = 64;
pub const MAX_CHANNELS_PER_SIDE: u16 = 64;
pub const MAX_LATENCY_SAMPLES: u32 = 192_000;
pub const MAX_SANDBOX_MEMORY_BYTES: u64 = 64 * 1024 * 1024;
pub const MAX_SANDBOX_CPU_PERCENT: f64 = 25.0;
pub const MAX_BLOCK_TIME_US: u64 = 5_000;
pub const MIN_DECIBEL_FLOOR: f64 = -144.0;
pub const MAX_DECIBEL_CEIL: f64 = 24.0;

pub const SUPPORTED_SAMPLE_RATES_HZ: [u32; 6] = [44_100, 48_000, 88_200, 96_000, 176_400, 192_000];

const FORBIDDEN_FFI_MARKERS: [&str; 12] = [
    ".dll",
    ".so",
    ".dylib",
    "cdylib",
    "dlopen",
    "loadlibrary",
    "libloading",
    "ffi_bridge",
    "dynamic_link",
    "vst3_bin",
    "clap_bin",
    "au_bundle",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SemVer {
    pub major: u16,
    pub minor: u16,
    pub patch: u16,
}

impl SemVer {
    pub const fn new(major: u16, minor: u16, patch: u16) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }

    pub fn is_nonzero(&self) -> bool {
        self.major > 0 || self.minor > 0 || self.patch > 0
    }

    pub fn is_abi_compatible_with(&self, host_version: SemVer) -> bool {
        if self.major == 0 && host_version.major == 0 {
            self.minor == host_version.minor && self.patch <= host_version.patch
        } else {
            self.major == host_version.major && self.minor <= host_version.minor
        }
    }

    pub fn canonical_string(&self) -> String {
        format!("{}.{}.{}", self.major, self.minor, self.patch)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AbiCapabilities(u64);

impl AbiCapabilities {
    pub const NONE: Self = Self(0);
    pub const REALTIME_AUDIO: Self = Self(1 << 0);
    pub const MIDI_EVENT_INPUT: Self = Self(1 << 1);
    pub const MIDI_EVENT_OUTPUT: Self = Self(1 << 2);
    pub const PARAMETER_AUTOMATION: Self = Self(1 << 3);
    pub const SIDECHAIN_INPUT: Self = Self(1 << 4);
    pub const LATENCY_REPORTING: Self = Self(1 << 5);
    pub const STATE_SNAPSHOT: Self = Self(1 << 6);
    pub const OFFLINE_RENDER: Self = Self(1 << 7);

    pub const KNOWN_MASK: u64 = Self::REALTIME_AUDIO.0
        | Self::MIDI_EVENT_INPUT.0
        | Self::MIDI_EVENT_OUTPUT.0
        | Self::PARAMETER_AUTOMATION.0
        | Self::SIDECHAIN_INPUT.0
        | Self::LATENCY_REPORTING.0
        | Self::STATE_SNAPSHOT.0
        | Self::OFFLINE_RENDER.0;

    pub const fn from_bits(bits: u64) -> Self {
        Self(bits)
    }

    pub const fn bits(self) -> u64 {
        self.0
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub const fn has_unknown_bits(self) -> bool {
        (self.0 & !Self::KNOWN_MASK) != 0
    }

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelLayout {
    Mono,
    Stereo,
    MidSide,
    Surround51,
    Surround71,
    Atmos714,
    Custom { inputs: u16, outputs: u16 },
}

impl ChannelLayout {
    pub const fn input_channels(self) -> u16 {
        match self {
            Self::Mono => 1,
            Self::Stereo | Self::MidSide => 2,
            Self::Surround51 => 6,
            Self::Surround71 => 8,
            Self::Atmos714 => 12,
            Self::Custom { inputs, .. } => inputs,
        }
    }

    pub const fn output_channels(self) -> u16 {
        match self {
            Self::Mono => 1,
            Self::Stereo | Self::MidSide => 2,
            Self::Surround51 => 6,
            Self::Surround71 => 8,
            Self::Atmos714 => 12,
            Self::Custom { outputs, .. } => outputs,
        }
    }

    pub fn canonical_label(self) -> String {
        match self {
            Self::Mono => String::from("mono:1x1"),
            Self::Stereo => String::from("stereo:2x2"),
            Self::MidSide => String::from("mid_side:2x2"),
            Self::Surround51 => String::from("surround_5_1:6x6"),
            Self::Surround71 => String::from("surround_7_1:8x8"),
            Self::Atmos714 => String::from("atmos_7_1_4:12x12"),
            Self::Custom { inputs, outputs } => format!("custom:{inputs}x{outputs}"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LatencyReport {
    pub reported_samples: u32,
    pub max_samples: u32,
    pub sample_rate_hz: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LinkageKind {
    StaticWhiteboxRust,
    DynamicLibrary,
    ForeignBinaryBridge,
    UnverifiedScript,
}

impl LinkageKind {
    pub const fn canonical_label(self) -> &'static str {
        match self {
            Self::StaticWhiteboxRust => "static_whitebox_rust",
            Self::DynamicLibrary => "dynamic_library",
            Self::ForeignBinaryBridge => "foreign_binary_bridge",
            Self::UnverifiedScript => "unverified_script",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SandboxBudget {
    pub max_memory_bytes: u64,
    pub max_cpu_percent: f64,
    pub max_audio_thread_alloc_bytes: u64,
    pub max_block_time_us: u64,
    pub allow_network: bool,
    pub allow_filesystem: bool,
    pub allow_subprocess: bool,
    pub allow_dynamic_load: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParameterCurve {
    Linear,
    Logarithmic,
    Decibel,
    Enum { labels: Vec<String> },
}

impl ParameterCurve {
    pub fn canonical_label(&self) -> String {
        match self {
            Self::Linear => String::from("linear"),
            Self::Logarithmic => String::from("logarithmic"),
            Self::Decibel => String::from("decibel"),
            Self::Enum { labels } => format!("enum({})", labels.join("|")),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParameterDescriptor {
    pub id: String,
    pub name: String,
    pub unit: String,
    pub curve: ParameterCurve,
    pub min: f64,
    pub max: f64,
    pub default: f64,
    pub step: Option<f64>,
    pub automatable: bool,
}

impl ParameterDescriptor {
    pub fn stable_id_hash(&self) -> u64 {
        fnv1a_64(self.id.as_bytes())
    }

    pub fn normalize(&self, value: f64) -> Result<f64, ContractError> {
        if !value.is_finite() {
            return Err(ContractError::InvalidParameterRange {
                param_id: self.id.clone(),
                reason: String::from("参数值必须为有限实数"),
            });
        }
        if value < self.min || value > self.max {
            return Err(ContractError::InvalidParameterRange {
                param_id: self.id.clone(),
                reason: String::from("参数值超出最小与最大边界"),
            });
        }
        let span = self.max - self.min;
        if span <= 0.0 {
            return Err(ContractError::InvalidParameterRange {
                param_id: self.id.clone(),
                reason: String::from("参数区间必须严格单调递增"),
            });
        }
        let normalized = match &self.curve {
            ParameterCurve::Linear | ParameterCurve::Decibel => (value - self.min) / span,
            ParameterCurve::Logarithmic => {
                if self.min <= 0.0 || value <= 0.0 {
                    return Err(ContractError::InvalidParameterRange {
                        param_id: self.id.clone(),
                        reason: String::from("对数曲线参数最小值与取值必须大于零"),
                    });
                }
                (value.ln() - self.min.ln()) / (self.max.ln() - self.min.ln())
            }
            ParameterCurve::Enum { labels } => {
                if labels.len() < 2 {
                    return Err(ContractError::InvalidParameterRange {
                        param_id: self.id.clone(),
                        reason: String::from("枚举参数至少需要两个选项"),
                    });
                }
                if (value - value.round()).abs() > f64::EPSILON {
                    return Err(ContractError::InvalidParameterRange {
                        param_id: self.id.clone(),
                        reason: String::from("枚举参数取值必须为整数索引"),
                    });
                }
                (value - self.min) / span
            }
        };
        Ok(normalized.clamp(0.0, 1.0))
    }

    pub fn denormalize(&self, normalized: f64) -> Result<f64, ContractError> {
        if !normalized.is_finite() || !(0.0..=1.0).contains(&normalized) {
            return Err(ContractError::InvalidParameterRange {
                param_id: self.id.clone(),
                reason: String::from("归一化参数值必须位于零到一区间内"),
            });
        }
        let value = match &self.curve {
            ParameterCurve::Linear | ParameterCurve::Decibel => {
                self.min + normalized * (self.max - self.min)
            }
            ParameterCurve::Logarithmic => {
                if self.min <= 0.0 {
                    return Err(ContractError::InvalidParameterRange {
                        param_id: self.id.clone(),
                        reason: String::from("对数曲线参数最小值必须大于零"),
                    });
                }
                let log_min = self.min.ln();
                let log_max = self.max.ln();
                (log_min + normalized * (log_max - log_min)).exp()
            }
            ParameterCurve::Enum { labels } => {
                if labels.len() < 2 {
                    return Err(ContractError::InvalidParameterRange {
                        param_id: self.id.clone(),
                        reason: String::from("枚举参数至少需要两个选项"),
                    });
                }
                (self.min + normalized * (self.max - self.min)).round()
            }
        };
        Ok(value.clamp(self.min, self.max))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct WhiteboxPluginManifest {
    pub id: String,
    pub display_name: String,
    pub vendor: String,
    pub version: SemVer,
    pub capabilities: AbiCapabilities,
    pub channel_layout: ChannelLayout,
    pub latency: LatencyReport,
    pub zero_alloc_realtime: bool,
    pub linkage: LinkageKind,
    pub sandbox: SandboxBudget,
    pub declared_tags: Vec<String>,
    pub parameters: Vec<ParameterDescriptor>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ValidatedPluginContract {
    pub manifest: WhiteboxPluginManifest,
    pub canonical_entries: BTreeMap<String, String>,
    pub parameter_index: BTreeMap<String, ParameterDescriptor>,
    pub total_input_channels: u16,
    pub total_output_channels: u16,
    pub digest_u64: u64,
    pub digest_hex: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContractError {
    InvalidModuleId(String),
    InvalidMetadata { field: String, reason: String },
    InvalidVersion(String),
    InvalidCapabilities(String),
    InvalidChannelLayout(String),
    InvalidLatencyReport(String),
    ZeroAllocationRequired(String),
    ForbiddenLinkage(String),
    ForbiddenFfiMarker { field: String, marker: String },
    SandboxBudgetExceeded(String),
    SandboxPermissionDenied(String),
    TooManyParameters(usize),
    DuplicateParameterId(String),
    InvalidParameterId(String),
    InvalidParameterRange { param_id: String, reason: String },
    DigestMismatch { declared: u64, actual: u64 },
}

impl fmt::Display for ContractError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidModuleId(msg) => write!(f, "模块标识非法：{msg}"),
            Self::InvalidMetadata { field, reason } => {
                write!(f, "清单字段“{field}”非法：{reason}")
            }
            Self::InvalidVersion(msg) => write!(f, "语义版本非法：{msg}"),
            Self::InvalidCapabilities(msg) => write!(f, "ABI 能力位非法：{msg}"),
            Self::InvalidChannelLayout(msg) => write!(f, "声道布局非法：{msg}"),
            Self::InvalidLatencyReport(msg) => write!(f, "延迟报告非法：{msg}"),
            Self::ZeroAllocationRequired(msg) => write!(f, "零分配声明校验失败：{msg}"),
            Self::ForbiddenLinkage(msg) => write!(f, "禁止的模块链接模式：{msg}"),
            Self::ForbiddenFfiMarker { field, marker } => {
                write!(f, "字段“{field}”包含禁止的动态库或外部接口标识：{marker}")
            }
            Self::SandboxBudgetExceeded(msg) => write!(f, "沙箱资源预算超限：{msg}"),
            Self::SandboxPermissionDenied(msg) => write!(f, "沙箱权限越界：{msg}"),
            Self::TooManyParameters(count) => write!(f, "参数数量超出上限：{count}"),
            Self::DuplicateParameterId(id) => write!(f, "存在重复的参数标识：{id}"),
            Self::InvalidParameterId(id) => write!(f, "参数标识非法：{id}"),
            Self::InvalidParameterRange { param_id, reason } => {
                write!(f, "参数“{param_id}”范围校验失败：{reason}")
            }
            Self::DigestMismatch { declared, actual } => write!(
                f,
                "清单摘要不匹配：期望 {declared:016x}，实际 {actual:016x}"
            ),
        }
    }
}

impl std::error::Error for ContractError {}

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}

pub fn format_digest_hex(digest: u64) -> String {
    format!("{digest:016x}")
}

fn is_valid_module_id(id: &str) -> bool {
    if id.is_empty() || id.len() > MAX_MODULE_ID_LEN {
        return false;
    }
    if id.starts_with('.') || id.ends_with('.') || id.contains("..") {
        return false;
    }
    id.bytes().all(|b| {
        b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'-' || b == b'_'
    })
}

fn is_valid_param_id(id: &str) -> bool {
    if id.is_empty() || id.len() > MAX_PARAM_ID_LEN {
        return false;
    }
    let bytes = id.as_bytes();
    if !bytes[0].is_ascii_lowercase() && !bytes[0].is_ascii_digit() {
        return false;
    }
    bytes
        .iter()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'_' || *b == b'-')
}

fn check_forbidden_markers(field: &str, text: &str) -> Result<(), ContractError> {
    let lower = text.to_ascii_lowercase();
    for marker in FORBIDDEN_FFI_MARKERS {
        if lower.contains(marker) {
            return Err(ContractError::ForbiddenFfiMarker {
                field: String::from(field),
                marker: String::from(marker),
            });
        }
    }
    Ok(())
}

fn validate_metadata(manifest: &WhiteboxPluginManifest) -> Result<(), ContractError> {
    if !is_valid_module_id(&manifest.id) {
        return Err(ContractError::InvalidModuleId(String::from(
            "标识须为小写字母、数字、点、短横线或下划线组成的非空字符串，且长度不超过 96 字符",
        )));
    }
    check_forbidden_markers("id", &manifest.id)?;

    let display_trimmed = manifest.display_name.trim();
    if display_trimmed.is_empty() || manifest.display_name.len() > MAX_DISPLAY_NAME_LEN {
        return Err(ContractError::InvalidMetadata {
            field: String::from("display_name"),
            reason: String::from("显示名称不能为空且长度不能超过 128 字节"),
        });
    }
    check_forbidden_markers("display_name", &manifest.display_name)?;

    let vendor_trimmed = manifest.vendor.trim();
    if vendor_trimmed.is_empty() || manifest.vendor.len() > MAX_VENDOR_LEN {
        return Err(ContractError::InvalidMetadata {
            field: String::from("vendor"),
            reason: String::from("厂商名称不能为空且长度不能超过 128 字节"),
        });
    }
    check_forbidden_markers("vendor", &manifest.vendor)?;

    for tag in &manifest.declared_tags {
        if tag.trim().is_empty() {
            return Err(ContractError::InvalidMetadata {
                field: String::from("declared_tags"),
                reason: String::from("声明标签不能为空白字符串"),
            });
        }
        check_forbidden_markers("declared_tags", tag)?;
    }

    if !manifest.version.is_nonzero() {
        return Err(ContractError::InvalidVersion(String::from(
            "语义版本号不能为 0.0.0",
        )));
    }
    Ok(())
}

fn validate_capabilities_and_io(manifest: &WhiteboxPluginManifest) -> Result<(), ContractError> {
    if manifest.capabilities.bits() == 0 {
        return Err(ContractError::InvalidCapabilities(String::from(
            "至少需要声明一项已知 ABI 能力位",
        )));
    }
    if manifest.capabilities.has_unknown_bits() {
        return Err(ContractError::InvalidCapabilities(String::from(
            "包含未定义的保留 ABI 能力位",
        )));
    }
    if manifest
        .capabilities
        .contains(AbiCapabilities::REALTIME_AUDIO)
        && !manifest.zero_alloc_realtime
    {
        return Err(ContractError::ZeroAllocationRequired(String::from(
            "声明实时音频能力的白盒模块必须显式声明零分配保证",
        )));
    }
    if !manifest.parameters.is_empty()
        && !manifest
            .capabilities
            .contains(AbiCapabilities::PARAMETER_AUTOMATION)
    {
        return Err(ContractError::InvalidCapabilities(String::from(
            "包含参数描述符的模块必须声明参数自动化能力位",
        )));
    }

    let inputs = manifest.channel_layout.input_channels();
    let outputs = manifest.channel_layout.output_channels();
    if inputs == 0 && outputs == 0 {
        return Err(ContractError::InvalidChannelLayout(String::from(
            "输入与输出声道数不能同时为零",
        )));
    }
    if inputs > MAX_CHANNELS_PER_SIDE || outputs > MAX_CHANNELS_PER_SIDE {
        return Err(ContractError::InvalidChannelLayout(String::from(
            "单侧声道数不能超过 64",
        )));
    }

    let latency = manifest.latency;
    if !SUPPORTED_SAMPLE_RATES_HZ.contains(&latency.sample_rate_hz) {
        return Err(ContractError::InvalidLatencyReport(String::from(
            "声明的采样率不在标准支持列表中",
        )));
    }
    if latency.reported_samples > latency.max_samples {
        return Err(ContractError::InvalidLatencyReport(String::from(
            "上报延迟样本数不能大于最大延迟上限",
        )));
    }
    if latency.max_samples > MAX_LATENCY_SAMPLES {
        return Err(ContractError::InvalidLatencyReport(String::from(
            "最大延迟样本数不能超过 192000 样本",
        )));
    }
    if latency.reported_samples > 0
        && !manifest
            .capabilities
            .contains(AbiCapabilities::LATENCY_REPORTING)
    {
        return Err(ContractError::InvalidLatencyReport(String::from(
            "存在非零延迟样本时必须声明延迟上报能力位",
        )));
    }
    Ok(())
}

fn validate_sandbox_and_linkage(manifest: &WhiteboxPluginManifest) -> Result<(), ContractError> {
    if manifest.linkage != LinkageKind::StaticWhiteboxRust {
        return Err(ContractError::ForbiddenLinkage(String::from(
            "仅允许静态白盒原生模块，禁止动态库或外部二进制桥接",
        )));
    }

    let budget = &manifest.sandbox;
    if budget.allow_network {
        return Err(ContractError::SandboxPermissionDenied(String::from(
            "严禁沙箱模块申请网络访问权限",
        )));
    }
    if budget.allow_filesystem {
        return Err(ContractError::SandboxPermissionDenied(String::from(
            "严禁沙箱模块申请文件系统读写权限",
        )));
    }
    if budget.allow_subprocess {
        return Err(ContractError::SandboxPermissionDenied(String::from(
            "严禁沙箱模块创建子进程",
        )));
    }
    if budget.allow_dynamic_load {
        return Err(ContractError::SandboxPermissionDenied(String::from(
            "严禁沙箱模块执行动态库加载",
        )));
    }
    if budget.max_memory_bytes == 0 || budget.max_memory_bytes > MAX_SANDBOX_MEMORY_BYTES {
        return Err(ContractError::SandboxBudgetExceeded(String::from(
            "最大内存预算须大于零且不超过 64 MiB",
        )));
    }
    if !budget.max_cpu_percent.is_finite()
        || budget.max_cpu_percent <= 0.0
        || budget.max_cpu_percent > MAX_SANDBOX_CPU_PERCENT
    {
        return Err(ContractError::SandboxBudgetExceeded(String::from(
            "最大 CPU 预算百分比须大于零且不超过 25%",
        )));
    }
    if budget.max_block_time_us == 0 || budget.max_block_time_us > MAX_BLOCK_TIME_US {
        return Err(ContractError::SandboxBudgetExceeded(String::from(
            "单块处理时间预算须大于零且不超过 5000 微秒",
        )));
    }
    if manifest.zero_alloc_realtime && budget.max_audio_thread_alloc_bytes != 0 {
        return Err(ContractError::ZeroAllocationRequired(String::from(
            "已声明零分配实时保证的模块，其音频线程分配预算必须为零",
        )));
    }
    Ok(())
}

fn validate_parameters(
    parameters: &[ParameterDescriptor],
) -> Result<BTreeMap<String, ParameterDescriptor>, ContractError> {
    if parameters.len() > MAX_PARAMETERS {
        return Err(ContractError::TooManyParameters(parameters.len()));
    }

    let mut index = BTreeMap::new();
    let mut stable_hashes = BTreeSet::new();

    for param in parameters {
        if !is_valid_param_id(&param.id) {
            return Err(ContractError::InvalidParameterId(param.id.clone()));
        }
        check_forbidden_markers("parameter.id", &param.id)?;
        check_forbidden_markers("parameter.name", &param.name)?;
        check_forbidden_markers("parameter.unit", &param.unit)?;

        if param.name.trim().is_empty() {
            return Err(ContractError::InvalidParameterRange {
                param_id: param.id.clone(),
                reason: String::from("参数显示名称不能为空"),
            });
        }
        if index.contains_key(&param.id) {
            return Err(ContractError::DuplicateParameterId(param.id.clone()));
        }
        let id_hash = param.stable_id_hash();
        if !stable_hashes.insert(id_hash) {
            return Err(ContractError::DuplicateParameterId(param.id.clone()));
        }
        if !param.min.is_finite() || !param.max.is_finite() || !param.default.is_finite() {
            return Err(ContractError::InvalidParameterRange {
                param_id: param.id.clone(),
                reason: String::from("参数最小值、最大值与默认值必须为有限实数"),
            });
        }
        if !(param.min < param.max) {
            return Err(ContractError::InvalidParameterRange {
                param_id: param.id.clone(),
                reason: String::from("参数最大值必须严格大于最小值"),
            });
        }
        if param.default < param.min || param.default > param.max {
            return Err(ContractError::InvalidParameterRange {
                param_id: param.id.clone(),
                reason: String::from("参数默认值必须落在最小值与最大值之间"),
            });
        }
        if let Some(step) = param.step {
            if !step.is_finite() || step <= 0.0 || step > (param.max - param.min) {
                return Err(ContractError::InvalidParameterRange {
                    param_id: param.id.clone(),
                    reason: String::from("参数步长必须为正数且不超过总区间宽度"),
                });
            }
        }

        match &param.curve {
            ParameterCurve::Linear => {}
            ParameterCurve::Logarithmic => {
                if param.min <= 0.0 {
                    return Err(ContractError::InvalidParameterRange {
                        param_id: param.id.clone(),
                        reason: String::from("对数曲线参数的最小值必须严格大于零"),
                    });
                }
            }
            ParameterCurve::Decibel => {
                if param.min < MIN_DECIBEL_FLOOR || param.max > MAX_DECIBEL_CEIL {
                    return Err(ContractError::InvalidParameterRange {
                        param_id: param.id.clone(),
                        reason: String::from("分贝曲线参数范围必须位于 -144 到 24 dB 之间"),
                    });
                }
            }
            ParameterCurve::Enum { labels } => {
                if labels.len() < 2 || labels.len() > MAX_ENUM_LABELS {
                    return Err(ContractError::InvalidParameterRange {
                        param_id: param.id.clone(),
                        reason: String::from("枚举参数选项数量必须位于 2 到 64 之间"),
                    });
                }
                let mut seen = BTreeSet::new();
                for label in labels {
                    let trimmed = label.trim();
                    if trimmed.is_empty() {
                        return Err(ContractError::InvalidParameterRange {
                            param_id: param.id.clone(),
                            reason: String::from("枚举选项标签不能为空"),
                        });
                    }
                    check_forbidden_markers("parameter.enum_label", label)?;
                    if !seen.insert(trimmed.to_ascii_lowercase()) {
                        return Err(ContractError::InvalidParameterRange {
                            param_id: param.id.clone(),
                            reason: String::from("枚举选项标签不能重复"),
                        });
                    }
                }
                let required_max = (labels.len() - 1) as f64;
                if (param.min - 0.0).abs() > f64::EPSILON
                    || (param.max - required_max).abs() > f64::EPSILON
                {
                    return Err(ContractError::InvalidParameterRange {
                        param_id: param.id.clone(),
                        reason: String::from("枚举参数区间必须从 0 开始并等于选项数减一"),
                    });
                }
                if (param.default - param.default.round()).abs() > f64::EPSILON {
                    return Err(ContractError::InvalidParameterRange {
                        param_id: param.id.clone(),
                        reason: String::from("枚举参数默认值必须为整数索引"),
                    });
                }
            }
        }

        index.insert(param.id.clone(), param.clone());
    }

    Ok(index)
}

pub fn build_canonical_entries(
    manifest: &WhiteboxPluginManifest,
    parameter_index: &BTreeMap<String, ParameterDescriptor>,
) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    map.insert(String::from("manifest.id"), manifest.id.clone());
    map.insert(
        String::from("manifest.display_name"),
        manifest.display_name.clone(),
    );
    map.insert(String::from("manifest.vendor"), manifest.vendor.clone());
    map.insert(
        String::from("manifest.version"),
        manifest.version.canonical_string(),
    );
    map.insert(
        String::from("manifest.capabilities"),
        format!("{:#018x}", manifest.capabilities.bits()),
    );
    map.insert(
        String::from("manifest.channel_layout"),
        manifest.channel_layout.canonical_label(),
    );
    map.insert(
        String::from("manifest.latency.reported_samples"),
        manifest.latency.reported_samples.to_string(),
    );
    map.insert(
        String::from("manifest.latency.max_samples"),
        manifest.latency.max_samples.to_string(),
    );
    map.insert(
        String::from("manifest.latency.sample_rate_hz"),
        manifest.latency.sample_rate_hz.to_string(),
    );
    map.insert(
        String::from("manifest.zero_alloc_realtime"),
        manifest.zero_alloc_realtime.to_string(),
    );
    map.insert(
        String::from("manifest.linkage"),
        String::from(manifest.linkage.canonical_label()),
    );
    map.insert(
        String::from("sandbox.max_memory_bytes"),
        manifest.sandbox.max_memory_bytes.to_string(),
    );
    map.insert(
        String::from("sandbox.max_cpu_percent_bits"),
        format!("{:016x}", manifest.sandbox.max_cpu_percent.to_bits()),
    );
    map.insert(
        String::from("sandbox.max_audio_thread_alloc_bytes"),
        manifest.sandbox.max_audio_thread_alloc_bytes.to_string(),
    );
    map.insert(
        String::from("sandbox.max_block_time_us"),
        manifest.sandbox.max_block_time_us.to_string(),
    );
    map.insert(
        String::from("sandbox.permissions"),
        format!(
            "net={};fs={};proc={};dyn={}",
            manifest.sandbox.allow_network,
            manifest.sandbox.allow_filesystem,
            manifest.sandbox.allow_subprocess,
            manifest.sandbox.allow_dynamic_load
        ),
    );

    let mut sorted_tags: Vec<String> = manifest.declared_tags.clone();
    sorted_tags.sort();
    sorted_tags.dedup();
    map.insert(String::from("manifest.tags"), sorted_tags.join(","));

    for (id, param) in parameter_index {
        let step_bits = match param.step {
            Some(v) => format!("{:016x}", v.to_bits()),
            None => String::from("none"),
        };
        map.insert(
            format!("param.{id}"),
            format!(
                "name={}|unit={}|curve={}|min={:016x}|max={:016x}|def={:016x}|step={}|auto={}|hash={:016x}",
                param.name,
                param.unit,
                param.curve.canonical_label(),
                param.min.to_bits(),
                param.max.to_bits(),
                param.default.to_bits(),
                step_bits,
                param.automatable,
                param.stable_id_hash(),
            ),
        );
    }

    map
}

pub fn compute_entries_digest(entries: &BTreeMap<String, String>) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    for (key, value) in entries {
        for byte in key.as_bytes() {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(FNV1A_64_PRIME);
        }
        hash ^= u64::from(b'=');
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
        for byte in value.as_bytes() {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(FNV1A_64_PRIME);
        }
        hash ^= u64::from(b'\n');
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}

pub fn verify_digest(declared: u64, actual: u64) -> Result<(), ContractError> {
    if declared != actual {
        return Err(ContractError::DigestMismatch { declared, actual });
    }
    Ok(())
}

pub fn validate_contract(
    manifest: &WhiteboxPluginManifest,
) -> Result<ValidatedPluginContract, ContractError> {
    validate_metadata(manifest)?;
    validate_capabilities_and_io(manifest)?;
    validate_sandbox_and_linkage(manifest)?;
    let parameter_index = validate_parameters(&manifest.parameters)?;
    let canonical_entries = build_canonical_entries(manifest, &parameter_index);
    let digest_u64 = compute_entries_digest(&canonical_entries);
    let digest_hex = format_digest_hex(digest_u64);

    Ok(ValidatedPluginContract {
        manifest: manifest.clone(),
        canonical_entries,
        parameter_index,
        total_input_channels: manifest.channel_layout.input_channels(),
        total_output_channels: manifest.channel_layout.output_channels(),
        digest_u64,
        digest_hex,
    })
}

#[cfg(test)]
mod tests;

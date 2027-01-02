use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;
const MAX_BUILD_ID_LEN: usize = 64;
const MIN_BUILD_ID_LEN: usize = 8;
const MAX_MODULES_PER_DUMP: usize = 512;
const MAX_FRAMES_PER_DUMP: usize = 256;
const MAX_SAMPLE_EVENT_IDS: usize = 8;
const MAX_SYMBOL_ENTRIES_PER_PACKAGE: usize = 65536;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_BUFFER_FRAMES: u32 = 16;
const MAX_BUFFER_FRAMES: u32 = 16_384;

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

fn fnv1a_str(hash: &mut u64, value: &str) {
    fnv1a_update(hash, &(value.len() as u64).to_le_bytes());
    fnv1a_update(hash, value.as_bytes());
}

fn fnv1a_u64(hash: &mut u64, value: u64) {
    fnv1a_update(hash, &value.to_le_bytes());
}

fn fnv1a_u32(hash: &mut u64, value: u32) {
    fnv1a_update(hash, &value.to_le_bytes());
}

fn format_hex_u64(value: u64) -> String {
    format!("{value:016x}")
}

fn truncate_chars(value: &str, max_chars: usize) -> String {
    if max_chars == 0 {
        return String::new();
    }
    let mut out = String::new();
    for (idx, ch) in value.chars().enumerate() {
        if idx >= max_chars {
            break;
        }
        out.push(ch);
    }
    out
}

fn is_non_empty_trimmed(value: &str) -> bool {
    !value.trim().is_empty()
}

fn extract_basename(path: &str) -> String {
    let normalized = path.replace('\\', "/");
    match normalized.rsplit('/').next() {
        Some(name) if !name.is_empty() => name.to_string(),
        _ => path.to_string(),
    }
}

fn redact_path(path: &str, strip_absolute: bool, redact_home: bool) -> String {
    if strip_absolute {
        return extract_basename(path);
    }
    if !redact_home {
        return path.to_string();
    }
    let normalized = path.replace('\\', "/");
    for prefix in ["/Users/", "/home/"] {
        if let Some(rest) = normalized.strip_prefix(prefix) {
            if let Some((_, tail)) = rest.split_once('/') {
                return format!("<用户目录>/{tail}");
            }
            return "<用户目录>".to_string();
        }
    }
    let bytes = normalized.as_bytes();
    if bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && bytes[2] == b'/'
        && let Some(rest) = normalized[3..].strip_prefix("Users/")
    {
        if let Some((_, tail)) = rest.split_once('/') {
            return format!("<用户目录>/{tail}");
        }
        return "<用户目录>".to_string();
    }
    normalized
}

fn normalize_symbol_name(raw: &str, max_len: usize) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return "未知符号".to_string();
    }
    let mut stripped = String::with_capacity(trimmed.len());
    let mut angle_depth: usize = 0;
    for ch in trimmed.chars() {
        if ch == '<' {
            angle_depth += 1;
            if angle_depth == 1 {
                stripped.push_str("<泛型>");
            }
            continue;
        }
        if ch == '>' {
            if angle_depth > 0 {
                angle_depth -= 1;
            }
            continue;
        }
        if angle_depth == 0 {
            stripped.push(ch);
        }
    }
    let base = match stripped.split_once("+0x") {
        Some((head, _)) => head.trim(),
        None => stripped.trim(),
    };
    let collapsed = base.split_whitespace().collect::<Vec<&str>>().join(" ");
    let without_hash = if let Some(idx) = collapsed.rfind("::h") {
        let suffix = &collapsed[idx + 3..];
        if suffix.len() == 16 && suffix.bytes().all(|b| b.is_ascii_hexdigit()) {
            &collapsed[..idx]
        } else {
            &collapsed
        }
    } else {
        &collapsed
    };
    truncate_chars(without_hash, max_len)
}

fn is_ignored_runtime_symbol(symbol: &str) -> bool {
    let lower = symbol.to_ascii_lowercase();
    let markers = [
        "signal_handler",
        "sigaction",
        "__libc_start_main",
        "rtluserthreadstart",
        "basethreadinitthunk",
        "kiuserexceptiondispatcher",
        "rust_begin_unwind",
        "core::panicking",
        "std::panicking",
        "__rust_start_panic",
        "crash_reporter",
        "minidump_writer",
        "unhandledexceptionfilter",
        "malloc",
        "free",
        "calloc",
        "realloc",
        "operator new",
        "operator delete",
        "pthread_start",
        "_pthread_start",
    ];
    markers.iter().any(|marker| lower.contains(marker))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SymbolTelemetryError {
    EmptyField { field: String },
    InvalidBuildId { value: String },
    InvalidAddressRange { base: u64, size: u64 },
    InvalidSampleRate { hz: u32 },
    InvalidBufferSize { frames: u32 },
    InvalidTimestamp { ts_ms: u64 },
    InvalidFrameCount { count: usize, limit: usize },
    InvalidPrivacyRule { reason: String },
    ModuleConflict { module_key: String },
    SymbolDuplicate { key: String },
    DuplicateCrashEvent { event_id: String },
    SymbolPackageNotFound { build_id: String },
    EventNotFound { event_id: String },
    ClusterNotFound { fingerprint: String },
    CapacityExceeded { kind: String, limit: usize },
    ChecksumMismatch { expected: String, actual: String },
    TelemetryRejectedByPolicy { reason: String },
}

impl fmt::Display for SymbolTelemetryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyField { field } => write!(f, "必填字段不能为空：{field}"),
            Self::InvalidBuildId { value } => {
                write!(
                    f,
                    "构建标识（BuildId）格式非法，需为 8 至 64 位十六进制字符：{value}"
                )
            }
            Self::InvalidAddressRange { base, size } => {
                write!(f, "模块地址区间非法：基址=0x{base:x}，大小={size}")
            }
            Self::InvalidSampleRate { hz } => {
                write!(
                    f,
                    "采样率超出允许范围（{MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ} Hz）：{hz}"
                )
            }
            Self::InvalidBufferSize { frames } => {
                write!(
                    f,
                    "音频缓冲区大小超出允许范围（{MIN_BUFFER_FRAMES}..={MAX_BUFFER_FRAMES} 帧）：{frames}"
                )
            }
            Self::InvalidTimestamp { ts_ms } => {
                write!(f, "崩溃时间戳非法：{ts_ms}")
            }
            Self::InvalidFrameCount { count, limit } => {
                write!(f, "调用栈帧数超出上限：实际={count}，上限={limit}")
            }
            Self::InvalidPrivacyRule { reason } => {
                write!(f, "隐私脱敏策略无效：{reason}")
            }
            Self::ModuleConflict { module_key } => {
                write!(f, "模块地址区间或标识冲突：{module_key}")
            }
            Self::SymbolDuplicate { key } => {
                write!(f, "符号条目重复注册：{key}")
            }
            Self::DuplicateCrashEvent { event_id } => {
                write!(f, "崩溃事件编号重复：{event_id}")
            }
            Self::SymbolPackageNotFound { build_id } => {
                write!(f, "未找到对应构建标识的符号包：{build_id}")
            }
            Self::EventNotFound { event_id } => {
                write!(f, "未找到指定崩溃事件：{event_id}")
            }
            Self::ClusterNotFound { fingerprint } => {
                write!(f, "未找到指定指纹归因簇：{fingerprint}")
            }
            Self::CapacityExceeded { kind, limit } => {
                write!(f, "{kind}数量超出容量上限：{limit}")
            }
            Self::ChecksumMismatch { expected, actual } => {
                write!(f, "完整性校验和不一致：期望={expected}，实际={actual}")
            }
            Self::TelemetryRejectedByPolicy { reason } => {
                write!(f, "遥测策略拒绝接收该崩溃报告：{reason}")
            }
        }
    }
}

impl Error for SymbolTelemetryError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PluginFormat {
    Vst3,
    Clap,
    AudioUnit,
    Lv2,
    Internal,
}

impl PluginFormat {
    pub fn as_str_zh(self) -> &'static str {
        match self {
            Self::Vst3 => "VST3",
            Self::Clap => "CLAP",
            Self::AudioUnit => "AudioUnit",
            Self::Lv2 => "LV2",
            Self::Internal => "内置插件",
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::Vst3 => 1,
            Self::Clap => 2,
            Self::AudioUnit => 3,
            Self::Lv2 => 4,
            Self::Internal => 5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PlatformArch {
    X86_64,
    Arm64,
    X86,
}

impl PlatformArch {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::X86_64 => "x86_64",
            Self::Arm64 => "arm64",
            Self::X86 => "x86",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PlatformOs {
    Windows,
    MacOs,
    Linux,
}

impl PlatformOs {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Windows => "windows",
            Self::MacOs => "macos",
            Self::Linux => "linux",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CrashSignal {
    AccessViolation,
    IllegalInstruction,
    StackOverflow,
    DivideByZero,
    AbortSignal,
    FloatingPointError,
    BusError,
    HeapCorruption,
    PureVirtualCall,
    WatchdogTimeout,
    UnknownSignal,
}

impl CrashSignal {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AccessViolation => "ACCESS_VIOLATION",
            Self::IllegalInstruction => "ILLEGAL_INSTRUCTION",
            Self::StackOverflow => "STACK_OVERFLOW",
            Self::DivideByZero => "DIVIDE_BY_ZERO",
            Self::AbortSignal => "ABORT",
            Self::FloatingPointError => "FLOATING_POINT_ERROR",
            Self::BusError => "BUS_ERROR",
            Self::HeapCorruption => "HEAP_CORRUPTION",
            Self::PureVirtualCall => "PURE_VIRTUAL_CALL",
            Self::WatchdogTimeout => "WATCHDOG_TIMEOUT",
            Self::UnknownSignal => "UNKNOWN_SIGNAL",
        }
    }

    pub fn severity_weight(self) -> u32 {
        match self {
            Self::HeapCorruption | Self::StackOverflow => 4,
            Self::AccessViolation | Self::BusError | Self::IllegalInstruction => 3,
            Self::PureVirtualCall | Self::AbortSignal | Self::WatchdogTimeout => 2,
            Self::DivideByZero | Self::FloatingPointError | Self::UnknownSignal => 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum IsolationMode {
    InProcess,
    OutOfProcessSandbox,
    WorkerPool,
}

impl IsolationMode {
    pub fn as_str_zh(self) -> &'static str {
        match self {
            Self::InProcess => "进程内直连",
            Self::OutOfProcessSandbox => "独立沙箱进程",
            Self::WorkerPool => "工作进程池",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ThreadRole {
    AudioRealtime,
    MainUi,
    BackgroundWorker,
    MidiIo,
    PluginEditor,
    CrashReporter,
}

impl ThreadRole {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AudioRealtime => "audio_realtime",
            Self::MainUi => "main_ui",
            Self::BackgroundWorker => "background_worker",
            Self::MidiIo => "midi_io",
            Self::PluginEditor => "plugin_editor",
            Self::CrashReporter => "crash_reporter",
        }
    }

    pub fn is_realtime_critical(self) -> bool {
        matches!(self, Self::AudioRealtime | Self::MidiIo)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SymbolTrustLevel {
    OfficialSigned,
    VendorUploaded,
    LocalCache,
    Unverified,
}

impl SymbolTrustLevel {
    pub fn rank(self) -> u8 {
        match self {
            Self::OfficialSigned => 4,
            Self::VendorUploaded => 3,
            Self::LocalCache => 2,
            Self::Unverified => 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SymbolFormat {
    Pdb,
    Dsym,
    ElfDwarf,
    BreakpadSym,
}

impl SymbolFormat {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pdb => "pdb",
            Self::Dsym => "dsym",
            Self::ElfDwarf => "elf_dwarf",
            Self::BreakpadSym => "breakpad_sym",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AttributionConfidence {
    ExactPluginFrame,
    StrongPluginMajority,
    LikelyHostBridge,
    HostKernelFault,
    SystemDriverFault,
    Indeterminate,
}

impl AttributionConfidence {
    pub fn as_str_zh(self) -> &'static str {
        match self {
            Self::ExactPluginFrame => "精确命中插件栈帧",
            Self::StrongPluginMajority => "插件栈帧占主导",
            Self::LikelyHostBridge => "疑似宿主桥接层故障",
            Self::HostKernelFault => "宿主内核故障",
            Self::SystemDriverFault => "系统驱动层故障",
            Self::Indeterminate => "无法确定归因",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ConsentLevel {
    Disabled,
    MinimalFingerprintOnly,
    SymbolizedStack,
    FullDiagnostics,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SeverityBand {
    Low,
    Medium,
    High,
    Critical,
}

impl SeverityBand {
    pub fn as_str_zh(self) -> &'static str {
        match self {
            Self::Low => "低",
            Self::Medium => "中",
            Self::High => "高",
            Self::Critical => "严重",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClusterStatus {
    New,
    Triaging,
    ConfirmedPluginBug,
    ConfirmedHostBug,
    Mitigated,
    Ignored,
}

impl ClusterStatus {
    pub fn as_str_zh(self) -> &'static str {
        match self {
            Self::New => "新建",
            Self::Triaging => "分诊中",
            Self::ConfirmedPluginBug => "已确认插件缺陷",
            Self::ConfirmedHostBug => "已确认宿主缺陷",
            Self::Mitigated => "已缓解",
            Self::Ignored => "已忽略",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct BuildId {
    canonical: String,
}

impl BuildId {
    pub fn new(raw: &str) -> Result<Self, SymbolTelemetryError> {
        let trimmed = raw.trim();
        let len = trimmed.len();
        if !(MIN_BUILD_ID_LEN..=MAX_BUILD_ID_LEN).contains(&len)
            || !trimmed.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Err(SymbolTelemetryError::InvalidBuildId {
                value: raw.to_string(),
            });
        }
        Ok(Self {
            canonical: trimmed.to_ascii_lowercase(),
        })
    }

    pub fn as_str(&self) -> &str {
        &self.canonical
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleDescriptor {
    pub module_id: String,
    pub file_name: String,
    pub plugin_format: Option<PluginFormat>,
    pub vendor: String,
    pub product_name: String,
    pub version: String,
    pub build_id: BuildId,
    pub base_address: u64,
    pub size_bytes: u64,
    pub is_host_module: bool,
    pub is_system_module: bool,
    pub os: PlatformOs,
    pub arch: PlatformArch,
}

impl ModuleDescriptor {
    pub fn validate(&self) -> Result<(), SymbolTelemetryError> {
        if !is_non_empty_trimmed(&self.module_id) {
            return Err(SymbolTelemetryError::EmptyField {
                field: "module_id".to_string(),
            });
        }
        if !is_non_empty_trimmed(&self.file_name) {
            return Err(SymbolTelemetryError::EmptyField {
                field: "file_name".to_string(),
            });
        }
        if self.size_bytes == 0 || self.base_address.checked_add(self.size_bytes).is_none() {
            return Err(SymbolTelemetryError::InvalidAddressRange {
                base: self.base_address,
                size: self.size_bytes,
            });
        }
        if self.is_host_module && self.is_system_module {
            return Err(SymbolTelemetryError::ModuleConflict {
                module_key: self.module_id.clone(),
            });
        }
        if self.plugin_format.is_some() && (self.is_host_module || self.is_system_module) {
            return Err(SymbolTelemetryError::ModuleConflict {
                module_key: self.module_id.clone(),
            });
        }
        Ok(())
    }

    pub fn end_address(&self) -> Option<u64> {
        self.base_address.checked_add(self.size_bytes)
    }

    pub fn contains_address(&self, addr: u64) -> bool {
        match self.end_address() {
            Some(end) => addr >= self.base_address && addr < end,
            None => false,
        }
    }

    pub fn overlaps(&self, other: &Self) -> bool {
        let (Some(a_end), Some(b_end)) = (self.end_address(), other.end_address()) else {
            return false;
        };
        self.base_address < b_end && other.base_address < a_end
    }

    pub fn is_plugin_module(&self) -> bool {
        self.plugin_format.is_some()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SymbolEntry {
    pub relative_addr: u64,
    pub size_bytes: u64,
    pub symbol_name: String,
    pub source_file: Option<String>,
    pub line_number: Option<u32>,
    pub inlined: bool,
}

impl SymbolEntry {
    pub fn validate(&self) -> Result<(), SymbolTelemetryError> {
        if !is_non_empty_trimmed(&self.symbol_name) {
            return Err(SymbolTelemetryError::EmptyField {
                field: "symbol_name".to_string(),
            });
        }
        if self.size_bytes == 0 || self.relative_addr.checked_add(self.size_bytes).is_none() {
            return Err(SymbolTelemetryError::InvalidAddressRange {
                base: self.relative_addr,
                size: self.size_bytes,
            });
        }
        Ok(())
    }

    pub fn contains_rva(&self, rva: u64) -> bool {
        match self.relative_addr.checked_add(self.size_bytes) {
            Some(end) => rva >= self.relative_addr && rva < end,
            None => false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SymbolPackage {
    pub build_id: BuildId,
    pub format: SymbolFormat,
    pub trust_level: SymbolTrustLevel,
    entries: Vec<SymbolEntry>,
    checksum_fnv64: u64,
}

impl SymbolPackage {
    pub fn build(
        build_id: BuildId,
        format: SymbolFormat,
        trust_level: SymbolTrustLevel,
        mut entries: Vec<SymbolEntry>,
    ) -> Result<Self, SymbolTelemetryError> {
        if entries.len() > MAX_SYMBOL_ENTRIES_PER_PACKAGE {
            return Err(SymbolTelemetryError::CapacityExceeded {
                kind: "符号条目".to_string(),
                limit: MAX_SYMBOL_ENTRIES_PER_PACKAGE,
            });
        }
        for entry in &entries {
            entry.validate()?;
        }
        entries.sort_by(|a, b| {
            a.relative_addr
                .cmp(&b.relative_addr)
                .then_with(|| a.size_bytes.cmp(&b.size_bytes))
                .then_with(|| a.inlined.cmp(&b.inlined))
                .then_with(|| a.symbol_name.cmp(&b.symbol_name))
        });
        let mut seen = BTreeSet::new();
        for entry in &entries {
            let key = (
                entry.relative_addr,
                entry.inlined,
                entry.symbol_name.clone(),
            );
            if !seen.insert(key) {
                return Err(SymbolTelemetryError::SymbolDuplicate {
                    key: format!("0x{:x}:{}", entry.relative_addr, entry.symbol_name),
                });
            }
        }
        let checksum_fnv64 = compute_package_checksum(&build_id, format, trust_level, &entries);
        Ok(Self {
            build_id,
            format,
            trust_level,
            entries,
            checksum_fnv64,
        })
    }

    pub fn entries(&self) -> &[SymbolEntry] {
        &self.entries
    }

    pub fn checksum_fnv64(&self) -> u64 {
        self.checksum_fnv64
    }

    pub fn verify_checksum(&self) -> Result<(), SymbolTelemetryError> {
        let actual =
            compute_package_checksum(&self.build_id, self.format, self.trust_level, &self.entries);
        if actual != self.checksum_fnv64 {
            return Err(SymbolTelemetryError::ChecksumMismatch {
                expected: format_hex_u64(self.checksum_fnv64),
                actual: format_hex_u64(actual),
            });
        }
        Ok(())
    }

    pub fn resolve_rva(&self, rva: u64) -> Option<&SymbolEntry> {
        if self.entries.is_empty() {
            return None;
        }
        let mut lo: usize = 0;
        let mut hi: usize = self.entries.len();
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            if self.entries[mid].relative_addr <= rva {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        let mut idx = lo;
        while idx > 0 {
            idx -= 1;
            let candidate = &self.entries[idx];
            if candidate.contains_rva(rva) {
                return Some(candidate);
            }
            if rva.saturating_sub(candidate.relative_addr) > 0x0010_0000 {
                break;
            }
        }
        None
    }
}

fn compute_package_checksum(
    build_id: &BuildId,
    format: SymbolFormat,
    trust_level: SymbolTrustLevel,
    entries: &[SymbolEntry],
) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    fnv1a_str(&mut hash, build_id.as_str());
    fnv1a_str(&mut hash, format.as_str());
    fnv1a_update(&mut hash, &[trust_level.rank()]);
    fnv1a_u64(&mut hash, entries.len() as u64);
    for entry in entries {
        fnv1a_u64(&mut hash, entry.relative_addr);
        fnv1a_u64(&mut hash, entry.size_bytes);
        fnv1a_str(&mut hash, &entry.symbol_name);
        if let Some(src) = &entry.source_file {
            fnv1a_update(&mut hash, &[1]);
            fnv1a_str(&mut hash, src);
        } else {
            fnv1a_update(&mut hash, &[0]);
        }
        if let Some(line) = entry.line_number {
            fnv1a_update(&mut hash, &[1]);
            fnv1a_u32(&mut hash, line);
        } else {
            fnv1a_update(&mut hash, &[0]);
        }
        fnv1a_update(&mut hash, &[u8::from(entry.inlined)]);
    }
    hash
}

#[derive(Debug, Clone, Default)]
pub struct SymbolRepository {
    packages: BTreeMap<String, SymbolPackage>,
}

impl SymbolRepository {
    pub fn new() -> Self {
        Self {
            packages: BTreeMap::new(),
        }
    }

    pub fn register_package(
        &mut self,
        package: SymbolPackage,
    ) -> Result<bool, SymbolTelemetryError> {
        package.verify_checksum()?;
        let key = package.build_id.as_str().to_string();
        if let Some(existing) = self.packages.get(&key)
            && existing.trust_level.rank() > package.trust_level.rank()
        {
            return Ok(false);
        }
        let replaced = self.packages.insert(key, package).is_some();
        Ok(replaced)
    }

    pub fn get_package(&self, build_id: &BuildId) -> Option<&SymbolPackage> {
        self.packages.get(build_id.as_str())
    }

    pub fn remove_package(
        &mut self,
        build_id: &BuildId,
    ) -> Result<SymbolPackage, SymbolTelemetryError> {
        self.packages.remove(build_id.as_str()).ok_or_else(|| {
            SymbolTelemetryError::SymbolPackageNotFound {
                build_id: build_id.as_str().to_string(),
            }
        })
    }

    pub fn package_count(&self) -> usize {
        self.packages.len()
    }

    pub fn resolve_module_rva(&self, build_id: &BuildId, rva: u64) -> Option<&SymbolEntry> {
        self.packages
            .get(build_id.as_str())
            .and_then(|pkg| pkg.resolve_rva(rva))
    }

    pub fn verify_all(&self) -> Result<(), SymbolTelemetryError> {
        for pkg in self.packages.values() {
            pkg.verify_checksum()?;
        }
        Ok(())
    }

    pub fn checksum_fnv64(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        fnv1a_u64(&mut hash, self.packages.len() as u64);
        for (key, pkg) in &self.packages {
            fnv1a_str(&mut hash, key);
            fnv1a_u64(&mut hash, pkg.checksum_fnv64());
        }
        hash
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawStackFrame {
    pub frame_index: u32,
    pub instruction_ptr: u64,
    pub return_addr: Option<u64>,
    pub module_hint: Option<String>,
    pub is_signal_handler: bool,
    pub is_leaf: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MinidumpHeader {
    pub event_id: String,
    pub timestamp_ms: u64,
    pub os: PlatformOs,
    pub arch: PlatformArch,
    pub host_version: String,
    pub signal: CrashSignal,
    pub fault_address: Option<u64>,
    pub thread_role: ThreadRole,
    pub isolation_mode: IsolationMode,
    pub sample_rate_hz: u32,
    pub buffer_size_frames: u32,
    pub plugin_instance_count: u32,
}

impl MinidumpHeader {
    pub fn validate(&self) -> Result<(), SymbolTelemetryError> {
        if !is_non_empty_trimmed(&self.event_id) {
            return Err(SymbolTelemetryError::EmptyField {
                field: "event_id".to_string(),
            });
        }
        if !is_non_empty_trimmed(&self.host_version) {
            return Err(SymbolTelemetryError::EmptyField {
                field: "host_version".to_string(),
            });
        }
        if self.timestamp_ms == 0 {
            return Err(SymbolTelemetryError::InvalidTimestamp { ts_ms: 0 });
        }
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz) {
            return Err(SymbolTelemetryError::InvalidSampleRate {
                hz: self.sample_rate_hz,
            });
        }
        if !(MIN_BUFFER_FRAMES..=MAX_BUFFER_FRAMES).contains(&self.buffer_size_frames) {
            return Err(SymbolTelemetryError::InvalidBufferSize {
                frames: self.buffer_size_frames,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MinidumpSnapshot {
    pub header: MinidumpHeader,
    pub modules: Vec<ModuleDescriptor>,
    pub frames: Vec<RawStackFrame>,
    pub loaded_plugin_ids: BTreeSet<String>,
    pub extra_tags: BTreeMap<String, String>,
}

impl MinidumpSnapshot {
    pub fn validate(&self) -> Result<(), SymbolTelemetryError> {
        self.header.validate()?;
        if self.modules.len() > MAX_MODULES_PER_DUMP {
            return Err(SymbolTelemetryError::CapacityExceeded {
                kind: "模块列表".to_string(),
                limit: MAX_MODULES_PER_DUMP,
            });
        }
        if self.frames.len() > MAX_FRAMES_PER_DUMP {
            return Err(SymbolTelemetryError::InvalidFrameCount {
                count: self.frames.len(),
                limit: MAX_FRAMES_PER_DUMP,
            });
        }
        let mut module_ids = BTreeSet::new();
        for module in &self.modules {
            module.validate()?;
            if !module_ids.insert(module.module_id.clone()) {
                return Err(SymbolTelemetryError::ModuleConflict {
                    module_key: module.module_id.clone(),
                });
            }
        }
        for i in 0..self.modules.len() {
            for j in (i + 1)..self.modules.len() {
                if self.modules[i].overlaps(&self.modules[j]) {
                    return Err(SymbolTelemetryError::ModuleConflict {
                        module_key: format!(
                            "{}<->{}",
                            self.modules[i].module_id, self.modules[j].module_id
                        ),
                    });
                }
            }
        }
        Ok(())
    }

    fn find_module_for_ip(&self, ip: u64) -> Option<&ModuleDescriptor> {
        self.modules.iter().find(|m| m.contains_address(ip))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SymbolicatedFrame {
    pub frame_index: u32,
    pub instruction_ptr: u64,
    pub module_id: Option<String>,
    pub module_file: String,
    pub module_build_id: Option<String>,
    pub relative_offset: u64,
    pub symbol_name: String,
    pub normalized_symbol: String,
    pub source_file: Option<String>,
    pub line_number: Option<u32>,
    pub is_symbolicated: bool,
    pub is_host_module: bool,
    pub is_system_module: bool,
    pub is_plugin_module: bool,
    pub plugin_format: Option<PluginFormat>,
    pub vendor: Option<String>,
    pub product_name: Option<String>,
    pub ignored_for_hash: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrivacyPolicy {
    pub consent: ConsentLevel,
    pub strip_absolute_paths: bool,
    pub redact_user_home: bool,
    pub allowed_tag_keys: BTreeSet<String>,
    pub max_symbol_name_len: usize,
    pub max_frames_uploaded: usize,
}

impl Default for PrivacyPolicy {
    fn default() -> Self {
        let mut allowed_tag_keys = BTreeSet::new();
        allowed_tag_keys.insert("audio_backend".to_string());
        allowed_tag_keys.insert("plugin_sandbox".to_string());
        allowed_tag_keys.insert("session_mode".to_string());
        Self {
            consent: ConsentLevel::SymbolizedStack,
            strip_absolute_paths: true,
            redact_user_home: true,
            allowed_tag_keys,
            max_symbol_name_len: 160,
            max_frames_uploaded: 64,
        }
    }
}

impl PrivacyPolicy {
    pub fn validate(&self) -> Result<(), SymbolTelemetryError> {
        if self.max_symbol_name_len < 16 || self.max_symbol_name_len > 512 {
            return Err(SymbolTelemetryError::InvalidPrivacyRule {
                reason: "符号名最大长度需在 16 至 512 字符之间".to_string(),
            });
        }
        if self.max_frames_uploaded == 0 || self.max_frames_uploaded > MAX_FRAMES_PER_DUMP {
            return Err(SymbolTelemetryError::InvalidPrivacyRule {
                reason: format!("上传栈帧上限需在 1 至 {MAX_FRAMES_PER_DUMP} 之间"),
            });
        }
        Ok(())
    }

    pub fn redact_symbolicated_frame(&self, frame: &SymbolicatedFrame) -> SymbolicatedFrame {
        let mut cloned = frame.clone();
        cloned.module_file = redact_path(
            &cloned.module_file,
            self.strip_absolute_paths,
            self.redact_user_home,
        );
        cloned.symbol_name = truncate_chars(&cloned.symbol_name, self.max_symbol_name_len);
        cloned.normalized_symbol =
            truncate_chars(&cloned.normalized_symbol, self.max_symbol_name_len);
        cloned.source_file = cloned
            .source_file
            .as_deref()
            .map(|src| redact_path(src, self.strip_absolute_paths, self.redact_user_home));
        cloned
    }

    pub fn filter_tags(&self, raw_tags: &BTreeMap<String, String>) -> BTreeMap<String, String> {
        if !matches!(self.consent, ConsentLevel::FullDiagnostics) {
            return BTreeMap::new();
        }
        let mut out = BTreeMap::new();
        for (k, v) in raw_tags {
            if self.allowed_tag_keys.contains(k) {
                let redacted = redact_path(v, self.strip_absolute_paths, self.redact_user_home);
                out.insert(k.clone(), truncate_chars(&redacted, 128));
            }
        }
        out
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FingerprintConfig {
    pub max_hash_frames: usize,
    pub include_signal: bool,
    pub include_arch: bool,
    pub include_thread_role: bool,
    pub include_module_offset_when_unsymbolicated: bool,
    pub ignore_system_frames: bool,
}

impl Default for FingerprintConfig {
    fn default() -> Self {
        Self {
            max_hash_frames: 5,
            include_signal: true,
            include_arch: true,
            include_thread_role: false,
            include_module_offset_when_unsymbolicated: true,
            ignore_system_frames: true,
        }
    }
}

impl FingerprintConfig {
    pub fn validate(&self) -> Result<(), SymbolTelemetryError> {
        if self.max_hash_frames == 0 || self.max_hash_frames > 16 {
            return Err(SymbolTelemetryError::InvalidFrameCount {
                count: self.max_hash_frames,
                limit: 16,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrashFingerprint {
    pub hash_hex: String,
    pub primary_module: String,
    pub primary_symbol: String,
    pub hash_frame_count: usize,
    pub bucket_signature: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttributionResult {
    pub culprit_module: String,
    pub culprit_vendor: Option<String>,
    pub culprit_plugin: Option<String>,
    pub culprit_format: Option<PluginFormat>,
    pub confidence: AttributionConfidence,
    pub score_bps: u32,
    pub evidence: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TelemetryRecord {
    pub event_id: String,
    pub timestamp_ms: u64,
    pub os: PlatformOs,
    pub arch: PlatformArch,
    pub host_version: String,
    pub signal: CrashSignal,
    pub thread_role: ThreadRole,
    pub isolation_mode: IsolationMode,
    pub sample_rate_hz: u32,
    pub buffer_size_frames: u32,
    pub plugin_instance_count: u32,
    pub fingerprint: CrashFingerprint,
    pub attribution: AttributionResult,
    pub frames: Vec<SymbolicatedFrame>,
    pub tags: BTreeMap<String, String>,
    pub symbolicated_frame_count: usize,
    pub total_frame_count: usize,
    pub consent_applied: ConsentLevel,
    pub record_checksum: u64,
}

impl TelemetryRecord {
    pub fn symbolication_rate_bps(&self) -> u32 {
        if self.total_frame_count == 0 {
            return 0;
        }
        ((self.symbolicated_frame_count as u64 * 10_000) / self.total_frame_count as u64) as u32
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrashCluster {
    pub fingerprint: String,
    pub bucket_signature: String,
    pub first_seen_ms: u64,
    pub last_seen_ms: u64,
    pub event_count: u32,
    pub affected_plugins: BTreeSet<String>,
    pub affected_hosts: BTreeSet<String>,
    pub affected_os: BTreeSet<PlatformOs>,
    pub signal_counts: BTreeMap<String, u32>,
    pub thread_role_counts: BTreeMap<String, u32>,
    pub primary_attribution: AttributionResult,
    pub severity: SeverityBand,
    pub status: ClusterStatus,
    pub quarantine_recommended: bool,
    pub sample_event_ids: Vec<String>,
}

pub fn symbolicate_snapshot(
    snapshot: &MinidumpSnapshot,
    repo: &SymbolRepository,
    max_symbol_name_len: usize,
) -> Result<Vec<SymbolicatedFrame>, SymbolTelemetryError> {
    snapshot.validate()?;
    let mut frames = Vec::with_capacity(snapshot.frames.len());
    for raw in &snapshot.frames {
        let matched_module = snapshot.find_module_for_ip(raw.instruction_ptr);
        if let Some(module) = matched_module {
            let rva = raw.instruction_ptr.saturating_sub(module.base_address);
            let sym_entry = repo.resolve_module_rva(&module.build_id, rva);
            let (symbol_name, source_file, line_number, is_symbolicated) = match sym_entry {
                Some(entry) => (
                    entry.symbol_name.clone(),
                    entry.source_file.clone(),
                    entry.line_number,
                    true,
                ),
                None => (format!("sub_0x{rva:x}"), None, None, false),
            };
            let normalized = if is_symbolicated {
                normalize_symbol_name(&symbol_name, max_symbol_name_len)
            } else {
                truncate_chars(&symbol_name, max_symbol_name_len)
            };
            let ignored = raw.is_signal_handler || is_ignored_runtime_symbol(&symbol_name);
            frames.push(SymbolicatedFrame {
                frame_index: raw.frame_index,
                instruction_ptr: raw.instruction_ptr,
                module_id: Some(module.module_id.clone()),
                module_file: extract_basename(&module.file_name),
                module_build_id: Some(module.build_id.as_str().to_string()),
                relative_offset: rva,
                symbol_name: truncate_chars(&symbol_name, max_symbol_name_len),
                normalized_symbol: normalized,
                source_file,
                line_number,
                is_symbolicated,
                is_host_module: module.is_host_module,
                is_system_module: module.is_system_module,
                is_plugin_module: module.is_plugin_module(),
                plugin_format: module.plugin_format,
                vendor: if module.vendor.is_empty() {
                    None
                } else {
                    Some(module.vendor.clone())
                },
                product_name: if module.product_name.is_empty() {
                    None
                } else {
                    Some(module.product_name.clone())
                },
                ignored_for_hash: ignored,
            });
        } else {
            let fallback_module = raw
                .module_hint
                .as_deref()
                .map(extract_basename)
                .unwrap_or_else(|| "未知模块".to_string());
            let fallback_sym = format!("addr_0x{:x}", raw.instruction_ptr);
            frames.push(SymbolicatedFrame {
                frame_index: raw.frame_index,
                instruction_ptr: raw.instruction_ptr,
                module_id: None,
                module_file: fallback_module,
                module_build_id: None,
                relative_offset: 0,
                symbol_name: fallback_sym.clone(),
                normalized_symbol: fallback_sym,
                source_file: None,
                line_number: None,
                is_symbolicated: false,
                is_host_module: false,
                is_system_module: false,
                is_plugin_module: false,
                plugin_format: None,
                vendor: None,
                product_name: None,
                ignored_for_hash: raw.is_signal_handler,
            });
        }
    }
    frames.sort_by_key(|f| f.frame_index);
    Ok(frames)
}

pub fn generate_fingerprint(
    header: &MinidumpHeader,
    frames: &[SymbolicatedFrame],
    config: &FingerprintConfig,
) -> Result<CrashFingerprint, SymbolTelemetryError> {
    config.validate()?;
    let mut hash = FNV_OFFSET_BASIS;
    fnv1a_str(&mut hash, "fp-v1");
    if config.include_signal {
        fnv1a_str(&mut hash, header.signal.as_str());
    }
    if config.include_arch {
        fnv1a_str(&mut hash, header.arch.as_str());
    }
    if config.include_thread_role {
        fnv1a_str(&mut hash, header.thread_role.as_str());
    }
    let mut selected = Vec::new();
    for frame in frames {
        if selected.len() >= config.max_hash_frames {
            break;
        }
        if frame.ignored_for_hash {
            continue;
        }
        if config.ignore_system_frames && frame.is_system_module {
            continue;
        }
        selected.push(frame);
    }
    if selected.is_empty() {
        for frame in frames {
            if selected.len() >= config.max_hash_frames {
                break;
            }
            if !frame.ignored_for_hash {
                selected.push(frame);
            }
        }
    }
    let mut sig_parts = Vec::with_capacity(selected.len());
    for frame in &selected {
        fnv1a_str(&mut hash, &frame.module_file);
        if frame.is_symbolicated {
            fnv1a_str(&mut hash, &frame.normalized_symbol);
            sig_parts.push(format!("{}!{}", frame.module_file, frame.normalized_symbol));
        } else if config.include_module_offset_when_unsymbolicated {
            fnv1a_u64(&mut hash, frame.relative_offset);
            let label = format!("{}!+0x{:x}", frame.module_file, frame.relative_offset);
            sig_parts.push(label);
        } else {
            fnv1a_str(&mut hash, "未符号化帧");
            sig_parts.push(format!("{}!未符号化", frame.module_file));
        }
    }
    let (primary_module, primary_symbol) = match selected.first() {
        Some(top) => (top.module_file.clone(), top.normalized_symbol.clone()),
        None => ("无有效模块".to_string(), "无有效栈帧".to_string()),
    };
    let bucket_signature = if sig_parts.is_empty() {
        format!("{}:无有效栈帧", header.signal.as_str())
    } else {
        format!("{}:{}", header.signal.as_str(), sig_parts.join(" -> "))
    };
    Ok(CrashFingerprint {
        hash_hex: format!("fp-v1-{}", format_hex_u64(hash)),
        primary_module,
        primary_symbol,
        hash_frame_count: selected.len(),
        bucket_signature,
    })
}

pub fn attribute_crash(header: &MinidumpHeader, frames: &[SymbolicatedFrame]) -> AttributionResult {
    let active_frames: Vec<&SymbolicatedFrame> =
        frames.iter().filter(|f| !f.ignored_for_hash).collect();
    if active_frames.is_empty() {
        return AttributionResult {
            culprit_module: "未知模块".to_string(),
            culprit_vendor: None,
            culprit_plugin: None,
            culprit_format: None,
            confidence: AttributionConfidence::Indeterminate,
            score_bps: 0,
            evidence: vec!["调用栈为空或全部为运行时信号处理帧，无法归因".to_string()],
        };
    }
    let top = active_frames[0];
    let plugin_frames: Vec<&&SymbolicatedFrame> = active_frames
        .iter()
        .filter(|f| f.is_plugin_module)
        .collect();
    let host_frames = active_frames.iter().filter(|f| f.is_host_module).count();
    let system_frames = active_frames.iter().filter(|f| f.is_system_module).count();
    let mut evidence = Vec::new();
    if top.is_plugin_module {
        let mut score: u32 = 7_500;
        evidence.push(format!("栈顶非忽略帧直接位于插件模块：{}", top.module_file));
        if top.is_symbolicated {
            score += 1_000;
            evidence.push(format!("栈顶插件帧已符号化：{}", top.normalized_symbol));
        }
        if header.isolation_mode == IsolationMode::OutOfProcessSandbox {
            score += 800;
            evidence.push("崩溃发生于独立沙箱进程内".to_string());
        }
        if header.signal.severity_weight() >= 3 {
            score += 400;
            evidence.push(format!("触发高危硬件异常信号：{}", header.signal.as_str()));
        }
        if header.thread_role.is_realtime_critical() {
            score += 200;
            evidence.push("发生于实时音频或 MIDI 关键线程".to_string());
        }
        return AttributionResult {
            culprit_module: top.module_file.clone(),
            culprit_vendor: top.vendor.clone(),
            culprit_plugin: top.product_name.clone(),
            culprit_format: top.plugin_format,
            confidence: AttributionConfidence::ExactPluginFrame,
            score_bps: score.min(10_000),
            evidence,
        };
    }
    if !plugin_frames.is_empty() {
        let nearest_plugin = *plugin_frames[0];
        let nearest_pos = active_frames
            .iter()
            .position(|f| f.frame_index == nearest_plugin.frame_index)
            .unwrap_or(active_frames.len());
        if top.is_host_module && nearest_pos <= 2 {
            evidence.push(format!(
                "栈顶位于宿主模块 {}，紧邻第 {} 帧为插件 {}",
                top.module_file, nearest_pos, nearest_plugin.module_file
            ));
            let score = 6_200_u32
                .saturating_add(if nearest_plugin.is_symbolicated {
                    600
                } else {
                    0
                })
                .saturating_add(
                    if header.isolation_mode == IsolationMode::OutOfProcessSandbox {
                        500
                    } else {
                        0
                    },
                );
            return AttributionResult {
                culprit_module: nearest_plugin.module_file.clone(),
                culprit_vendor: nearest_plugin.vendor.clone(),
                culprit_plugin: nearest_plugin.product_name.clone(),
                culprit_format: nearest_plugin.plugin_format,
                confidence: AttributionConfidence::LikelyHostBridge,
                score_bps: score.min(10_000),
                evidence,
            };
        }
        let non_sys = active_frames.len().saturating_sub(system_frames).max(1);
        if plugin_frames.len() * 2 >= non_sys {
            evidence.push(format!(
                "插件帧占比达到 {}/{}，主导崩溃调用链",
                plugin_frames.len(),
                non_sys
            ));
            let score = 6_800_u32.saturating_add(if nearest_plugin.is_symbolicated {
                700
            } else {
                0
            });
            return AttributionResult {
                culprit_module: nearest_plugin.module_file.clone(),
                culprit_vendor: nearest_plugin.vendor.clone(),
                culprit_plugin: nearest_plugin.product_name.clone(),
                culprit_format: nearest_plugin.plugin_format,
                confidence: AttributionConfidence::StrongPluginMajority,
                score_bps: score.min(10_000),
                evidence,
            };
        }
    }
    if top.is_host_module || (host_frames > 0 && plugin_frames.is_empty()) {
        evidence.push(format!(
            "崩溃链未检出插件帧，栈顶位于宿主模块 {}",
            top.module_file
        ));
        return AttributionResult {
            culprit_module: top.module_file.clone(),
            culprit_vendor: top.vendor.clone(),
            culprit_plugin: None,
            culprit_format: None,
            confidence: AttributionConfidence::HostKernelFault,
            score_bps: if top.is_symbolicated { 8_200 } else { 6_500 },
            evidence,
        };
    }
    if top.is_system_module {
        evidence.push(format!("栈顶位于系统/驱动模块 {}", top.module_file));
        return AttributionResult {
            culprit_module: top.module_file.clone(),
            culprit_vendor: top.vendor.clone(),
            culprit_plugin: None,
            culprit_format: None,
            confidence: AttributionConfidence::SystemDriverFault,
            score_bps: if top.is_symbolicated { 7_000 } else { 5_200 },
            evidence,
        };
    }
    evidence.push(format!(
        "栈顶模块 {} 类型未知且无明显插件归属证据",
        top.module_file
    ));
    AttributionResult {
        culprit_module: top.module_file.clone(),
        culprit_vendor: top.vendor.clone(),
        culprit_plugin: top.product_name.clone(),
        culprit_format: top.plugin_format,
        confidence: AttributionConfidence::Indeterminate,
        score_bps: 3_000,
        evidence,
    }
}

fn compute_severity(
    signal: CrashSignal,
    thread_role: ThreadRole,
    event_count: u32,
    confidence: AttributionConfidence,
) -> SeverityBand {
    let mut score = signal.severity_weight();
    if thread_role.is_realtime_critical() {
        score += 2;
    }
    if event_count >= 10 {
        score += 2;
    } else if event_count >= 3 {
        score += 1;
    }
    if matches!(confidence, AttributionConfidence::ExactPluginFrame) && score >= 5 {
        score += 1;
    }
    if score >= 7 {
        SeverityBand::Critical
    } else if score >= 5 {
        SeverityBand::High
    } else if score >= 3 {
        SeverityBand::Medium
    } else {
        SeverityBand::Low
    }
}

fn should_recommend_quarantine(
    attribution: &AttributionResult,
    event_count: u32,
    realtime_hits: u32,
) -> bool {
    let is_plugin_blame = matches!(
        attribution.confidence,
        AttributionConfidence::ExactPluginFrame | AttributionConfidence::StrongPluginMajority
    );
    is_plugin_blame && (event_count >= 3 || (realtime_hits >= 2 && attribution.score_bps >= 8_000))
}

fn compute_record_checksum(
    event_id: &str,
    timestamp_ms: u64,
    fingerprint: &CrashFingerprint,
    attribution: &AttributionResult,
    frames: &[SymbolicatedFrame],
) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    fnv1a_str(&mut hash, event_id);
    fnv1a_u64(&mut hash, timestamp_ms);
    fnv1a_str(&mut hash, &fingerprint.hash_hex);
    fnv1a_str(&mut hash, &attribution.culprit_module);
    fnv1a_u32(&mut hash, attribution.score_bps);
    fnv1a_u64(&mut hash, frames.len() as u64);
    for frame in frames {
        fnv1a_u32(&mut hash, frame.frame_index);
        fnv1a_str(&mut hash, &frame.module_file);
        fnv1a_str(&mut hash, &frame.normalized_symbol);
    }
    hash
}

#[derive(Debug, Clone)]
pub struct TelemetryAuditReport {
    pub total_events: usize,
    pub total_clusters: usize,
    pub total_symbol_packages: usize,
    pub average_symbolication_rate_bps: u32,
    pub quarantined_cluster_count: usize,
    pub checksum_mismatch_events: usize,
    pub state_checksum_hex: String,
    pub consistent: bool,
}

#[derive(Debug, Clone)]
pub struct TelemetryRegistry {
    symbols: SymbolRepository,
    privacy: PrivacyPolicy,
    fingerprint_config: FingerprintConfig,
    events: BTreeMap<String, TelemetryRecord>,
    clusters: BTreeMap<String, CrashCluster>,
    max_events: usize,
}

impl TelemetryRegistry {
    pub fn new(
        privacy: PrivacyPolicy,
        fingerprint_config: FingerprintConfig,
        max_events: usize,
    ) -> Result<Self, SymbolTelemetryError> {
        privacy.validate()?;
        fingerprint_config.validate()?;
        if max_events == 0 {
            return Err(SymbolTelemetryError::CapacityExceeded {
                kind: "遥测事件容量".to_string(),
                limit: 0,
            });
        }
        Ok(Self {
            symbols: SymbolRepository::new(),
            privacy,
            fingerprint_config,
            events: BTreeMap::new(),
            clusters: BTreeMap::new(),
            max_events,
        })
    }

    pub fn symbols_mut(&mut self) -> &mut SymbolRepository {
        &mut self.symbols
    }

    pub fn symbols(&self) -> &SymbolRepository {
        &self.symbols
    }

    pub fn privacy(&self) -> &PrivacyPolicy {
        &self.privacy
    }

    pub fn update_privacy(&mut self, privacy: PrivacyPolicy) -> Result<(), SymbolTelemetryError> {
        privacy.validate()?;
        self.privacy = privacy;
        Ok(())
    }

    pub fn ingest_minidump(
        &mut self,
        snapshot: &MinidumpSnapshot,
    ) -> Result<TelemetryRecord, SymbolTelemetryError> {
        if self.privacy.consent == ConsentLevel::Disabled {
            return Err(SymbolTelemetryError::TelemetryRejectedByPolicy {
                reason: "用户已禁用崩溃遥测上报".to_string(),
            });
        }
        snapshot.validate()?;
        if self.events.contains_key(&snapshot.header.event_id) {
            return Err(SymbolTelemetryError::DuplicateCrashEvent {
                event_id: snapshot.header.event_id.clone(),
            });
        }
        if self.events.len() >= self.max_events {
            return Err(SymbolTelemetryError::CapacityExceeded {
                kind: "遥测事件".to_string(),
                limit: self.max_events,
            });
        }
        let symbolicated =
            symbolicate_snapshot(snapshot, &self.symbols, self.privacy.max_symbol_name_len)?;
        let fingerprint =
            generate_fingerprint(&snapshot.header, &symbolicated, &self.fingerprint_config)?;
        let attribution = attribute_crash(&snapshot.header, &symbolicated);
        let total_frame_count = symbolicated.len();
        let symbolicated_frame_count = symbolicated.iter().filter(|f| f.is_symbolicated).count();
        let redacted_frames: Vec<SymbolicatedFrame> = match self.privacy.consent {
            ConsentLevel::Disabled => Vec::new(),
            ConsentLevel::MinimalFingerprintOnly => Vec::new(),
            ConsentLevel::SymbolizedStack | ConsentLevel::FullDiagnostics => symbolicated
                .iter()
                .take(self.privacy.max_frames_uploaded)
                .map(|f| self.privacy.redact_symbolicated_frame(f))
                .collect(),
        };
        let tags = self.privacy.filter_tags(&snapshot.extra_tags);
        let record_checksum = compute_record_checksum(
            &snapshot.header.event_id,
            snapshot.header.timestamp_ms,
            &fingerprint,
            &attribution,
            &redacted_frames,
        );
        let record = TelemetryRecord {
            event_id: snapshot.header.event_id.clone(),
            timestamp_ms: snapshot.header.timestamp_ms,
            os: snapshot.header.os,
            arch: snapshot.header.arch,
            host_version: snapshot.header.host_version.clone(),
            signal: snapshot.header.signal,
            thread_role: snapshot.header.thread_role,
            isolation_mode: snapshot.header.isolation_mode,
            sample_rate_hz: snapshot.header.sample_rate_hz,
            buffer_size_frames: snapshot.header.buffer_size_frames,
            plugin_instance_count: snapshot.header.plugin_instance_count,
            fingerprint: fingerprint.clone(),
            attribution: attribution.clone(),
            frames: redacted_frames,
            tags,
            symbolicated_frame_count,
            total_frame_count,
            consent_applied: self.privacy.consent,
            record_checksum,
        };
        self.events.insert(record.event_id.clone(), record.clone());
        self.update_cluster_with_record(&record);
        Ok(record)
    }

    fn update_cluster_with_record(&mut self, record: &TelemetryRecord) {
        let key = record.fingerprint.hash_hex.clone();
        let signal_key = record.signal.as_str().to_string();
        let role_key = record.thread_role.as_str().to_string();
        let cluster = self
            .clusters
            .entry(key.clone())
            .or_insert_with(|| CrashCluster {
                fingerprint: key,
                bucket_signature: record.fingerprint.bucket_signature.clone(),
                first_seen_ms: record.timestamp_ms,
                last_seen_ms: record.timestamp_ms,
                event_count: 0,
                affected_plugins: BTreeSet::new(),
                affected_hosts: BTreeSet::new(),
                affected_os: BTreeSet::new(),
                signal_counts: BTreeMap::new(),
                thread_role_counts: BTreeMap::new(),
                primary_attribution: record.attribution.clone(),
                severity: SeverityBand::Low,
                status: ClusterStatus::New,
                quarantine_recommended: false,
                sample_event_ids: Vec::new(),
            });
        if record.timestamp_ms < cluster.first_seen_ms {
            cluster.first_seen_ms = record.timestamp_ms;
        }
        if record.timestamp_ms > cluster.last_seen_ms {
            cluster.last_seen_ms = record.timestamp_ms;
        }
        cluster.event_count = cluster.event_count.saturating_add(1);
        if let Some(plugin) = &record.attribution.culprit_plugin {
            cluster.affected_plugins.insert(plugin.clone());
        } else if !record.attribution.culprit_module.is_empty() {
            cluster
                .affected_plugins
                .insert(record.attribution.culprit_module.clone());
        }
        cluster.affected_hosts.insert(record.host_version.clone());
        cluster.affected_os.insert(record.os);
        *cluster.signal_counts.entry(signal_key).or_insert(0) += 1;
        *cluster.thread_role_counts.entry(role_key).or_insert(0) += 1;
        if record.attribution.score_bps > cluster.primary_attribution.score_bps {
            cluster.primary_attribution = record.attribution.clone();
        }
        if cluster.sample_event_ids.len() < MAX_SAMPLE_EVENT_IDS {
            cluster.sample_event_ids.push(record.event_id.clone());
        }
        let realtime_hits = cluster
            .thread_role_counts
            .get(ThreadRole::AudioRealtime.as_str())
            .copied()
            .unwrap_or(0)
            .saturating_add(
                cluster
                    .thread_role_counts
                    .get(ThreadRole::MidiIo.as_str())
                    .copied()
                    .unwrap_or(0),
            );
        cluster.severity = compute_severity(
            record.signal,
            record.thread_role,
            cluster.event_count,
            cluster.primary_attribution.confidence,
        );
        cluster.quarantine_recommended = should_recommend_quarantine(
            &cluster.primary_attribution,
            cluster.event_count,
            realtime_hits,
        );
    }

    pub fn get_event(&self, event_id: &str) -> Result<&TelemetryRecord, SymbolTelemetryError> {
        self.events
            .get(event_id)
            .ok_or_else(|| SymbolTelemetryError::EventNotFound {
                event_id: event_id.to_string(),
            })
    }

    pub fn get_cluster(&self, fingerprint: &str) -> Result<&CrashCluster, SymbolTelemetryError> {
        self.clusters
            .get(fingerprint)
            .ok_or_else(|| SymbolTelemetryError::ClusterNotFound {
                fingerprint: fingerprint.to_string(),
            })
    }

    pub fn list_clusters_by_severity(&self) -> Vec<&CrashCluster> {
        let mut items: Vec<&CrashCluster> = self.clusters.values().collect();
        items.sort_by(|a, b| {
            b.severity
                .cmp(&a.severity)
                .then_with(|| b.event_count.cmp(&a.event_count))
                .then_with(|| a.fingerprint.cmp(&b.fingerprint))
        });
        items
    }

    pub fn set_cluster_status(
        &mut self,
        fingerprint: &str,
        status: ClusterStatus,
    ) -> Result<(), SymbolTelemetryError> {
        let cluster = self.clusters.get_mut(fingerprint).ok_or_else(|| {
            SymbolTelemetryError::ClusterNotFound {
                fingerprint: fingerprint.to_string(),
            }
        })?;
        cluster.status = status;
        Ok(())
    }

    pub fn state_checksum_fnv64(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        fnv1a_u64(&mut hash, self.symbols.checksum_fnv64());
        fnv1a_u64(&mut hash, self.events.len() as u64);
        for (id, rec) in &self.events {
            fnv1a_str(&mut hash, id);
            fnv1a_u64(&mut hash, rec.record_checksum);
        }
        fnv1a_u64(&mut hash, self.clusters.len() as u64);
        for (fp, cluster) in &self.clusters {
            fnv1a_str(&mut hash, fp);
            fnv1a_u32(&mut hash, cluster.event_count);
            fnv1a_str(&mut hash, cluster.status.as_str_zh());
        }
        hash
    }

    pub fn audit(&self) -> TelemetryAuditReport {
        let mut checksum_mismatch_events = 0usize;
        let mut rate_sum = 0u64;
        for rec in self.events.values() {
            let expected = compute_record_checksum(
                &rec.event_id,
                rec.timestamp_ms,
                &rec.fingerprint,
                &rec.attribution,
                &rec.frames,
            );
            if expected != rec.record_checksum {
                checksum_mismatch_events += 1;
            }
            rate_sum += u64::from(rec.symbolication_rate_bps());
        }
        let average_symbolication_rate_bps = if self.events.is_empty() {
            0
        } else {
            (rate_sum / self.events.len() as u64) as u32
        };
        let quarantined_cluster_count = self
            .clusters
            .values()
            .filter(|c| c.quarantine_recommended)
            .count();
        let sym_ok = self.symbols.verify_all().is_ok();
        let consistent = sym_ok && checksum_mismatch_events == 0;
        TelemetryAuditReport {
            total_events: self.events.len(),
            total_clusters: self.clusters.len(),
            total_symbol_packages: self.symbols.package_count(),
            average_symbolication_rate_bps,
            quarantined_cluster_count,
            checksum_mismatch_events,
            state_checksum_hex: format_hex_u64(self.state_checksum_fnv64()),
            consistent,
        }
    }

    pub fn render_summary_zh(&self) -> String {
        let audit = self.audit();
        let mut lines = vec![
            "插件崩溃 Minidump 符号遥测与指纹归因摘要".to_string(),
            format!(
                "事件总数：{}，归因簇数：{}，符号包数：{}",
                audit.total_events, audit.total_clusters, audit.total_symbol_packages
            ),
            format!(
                "平均符号化率：{:.2}%，建议隔离簇数：{}",
                f64::from(audit.average_symbolication_rate_bps) / 100.0,
                audit.quarantined_cluster_count
            ),
            format!(
                "完整性校验：{}，状态指纹：{}",
                if audit.consistent { "通过" } else { "异常" },
                audit.state_checksum_hex
            ),
        ];
        for cluster in self.list_clusters_by_severity() {
            lines.push(format!(
                "- [{}][{}] {}（{} 次，归因={}，置信度={}，隔离={}）",
                cluster.severity.as_str_zh(),
                cluster.status.as_str_zh(),
                cluster.fingerprint,
                cluster.event_count,
                cluster.primary_attribution.culprit_module,
                cluster.primary_attribution.confidence.as_str_zh(),
                if cluster.quarantine_recommended {
                    "是"
                } else {
                    "否"
                }
            ));
        }
        lines.join("\n")
    }
}

#[cfg(test)]
mod tests;

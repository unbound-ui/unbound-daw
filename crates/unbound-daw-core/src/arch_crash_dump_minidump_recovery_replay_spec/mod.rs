use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const FNV_OFFSET_BASIS_64: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME_64: u64 = 0x0000_0100_0000_01b3;
const MAX_IDENTIFIER_LEN: usize = 128;
const MAX_PATH_LEN: usize = 512;
const MAX_THREADS_PER_MANIFEST: usize = 256;
const MAX_FRAMES_PER_THREAD: usize = 512;
const MAX_MODULES_PER_MANIFEST: usize = 1024;
const MAX_ARTIFACTS_PER_MANIFEST: usize = 128;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 768_000;
const MIN_BUFFER_FRAMES: u32 = 16;
const MAX_BUFFER_FRAMES: u32 = 16_384;
const DEFAULT_SAFE_BUFFER_FRAMES: u32 = 512;
const MIN_BPM_MILLI: u32 = 20_000;
const MAX_BPM_MILLI: u32 = 400_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecoverySpecError {
    EmptyField {
        field: String,
    },
    InvalidFormat {
        field: String,
        reason: String,
    },
    OutOfRange {
        field: String,
        value: u64,
        min: u64,
        max: u64,
    },
    DuplicateEntry {
        kind: String,
        id: String,
    },
    NotFound {
        kind: String,
        id: String,
    },
    CapacityExceeded {
        kind: String,
        limit: usize,
        actual: usize,
    },
    ChecksumMismatch {
        target: String,
        expected: u64,
        actual: u64,
    },
    SequenceGap {
        expected: u64,
        actual: u64,
    },
    SequenceRegression {
        previous: u64,
        current: u64,
    },
    CorruptJournalRecord {
        sequence: u64,
        reason: String,
    },
    ReplayAborted {
        sequence: u64,
        reason: String,
    },
    UnsafeModeTransition {
        from: String,
        to: String,
    },
    PluginBlocked {
        plugin_id: String,
        reason: String,
    },
    InvalidSnapshotAnchor {
        checkpoint_id: String,
        reason: String,
    },
    StateInvariantViolated {
        reason: String,
    },
}

impl fmt::Display for RecoverySpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyField { field } => write!(f, "必填字段为空：{field}"),
            Self::InvalidFormat { field, reason } => write!(f, "字段格式非法（{field}）：{reason}"),
            Self::OutOfRange {
                field,
                value,
                min,
                max,
            } => {
                write!(
                    f,
                    "字段数值越界（{field}）：当前 {value}，允许范围 [{min}, {max}]"
                )
            }
            Self::DuplicateEntry { kind, id } => write!(f, "存在重复条目（{kind}）：{id}"),
            Self::NotFound { kind, id } => write!(f, "未找到目标条目（{kind}）：{id}"),
            Self::CapacityExceeded {
                kind,
                limit,
                actual,
            } => {
                write!(f, "条目数量超出上限（{kind}）：当前 {actual}，上限 {limit}")
            }
            Self::ChecksumMismatch {
                target,
                expected,
                actual,
            } => {
                write!(
                    f,
                    "校验和不匹配（{target}）：期望 {expected:#018x}，实际 {actual:#018x}"
                )
            }
            Self::SequenceGap { expected, actual } => {
                write!(f, "操作日志序号断层：期望 {expected}，实际 {actual}")
            }
            Self::SequenceRegression { previous, current } => {
                write!(f, "操作日志序号回退：前序 {previous}，当前 {current}")
            }
            Self::CorruptJournalRecord { sequence, reason } => {
                write!(f, "操作日志记录损坏（序号 {sequence}）：{reason}")
            }
            Self::ReplayAborted { sequence, reason } => {
                write!(f, "操作日志回放中止（序号 {sequence}）：{reason}")
            }
            Self::UnsafeModeTransition { from, to } => {
                write!(f, "非法的安全模式切换：{from} -> {to}")
            }
            Self::PluginBlocked { plugin_id, reason } => {
                write!(f, "插件已被安全模式屏蔽（{plugin_id}）：{reason}")
            }
            Self::InvalidSnapshotAnchor {
                checkpoint_id,
                reason,
            } => {
                write!(f, "断点锚点无效（{checkpoint_id}）：{reason}")
            }
            Self::StateInvariantViolated { reason } => {
                write!(f, "恢复状态不变量校验失败：{reason}")
            }
        }
    }
}

impl Error for RecoverySpecError {}

fn fnv1a_64_extend(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV_PRIME_64);
    }
    hash
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    fnv1a_64_extend(FNV_OFFSET_BASIS_64, bytes)
}

fn hash_u32(hash: u64, value: u32) -> u64 {
    fnv1a_64_extend(hash, &value.to_le_bytes())
}

fn hash_u64(hash: u64, value: u64) -> u64 {
    fnv1a_64_extend(hash, &value.to_le_bytes())
}

fn hash_bool(hash: u64, value: bool) -> u64 {
    fnv1a_64_extend(hash, &[if value { 1u8 } else { 0u8 }])
}

fn hash_str(hash: u64, value: &str) -> u64 {
    fnv1a_64_extend(hash_u64(hash, value.len() as u64), value.as_bytes())
}

fn hash_opt_str(hash: u64, value: &Option<String>) -> u64 {
    match value {
        Some(text) => hash_str(hash_bool(hash, true), text),
        None => hash_bool(hash, false),
    }
}

fn hash_opt_u64(hash: u64, value: Option<u64>) -> u64 {
    match value {
        Some(num) => hash_u64(hash_bool(hash, true), num),
        None => hash_bool(hash, false),
    }
}

fn validate_non_empty(field: &str, value: &str) -> Result<(), RecoverySpecError> {
    if value.trim().is_empty() {
        return Err(RecoverySpecError::EmptyField {
            field: field.to_owned(),
        });
    }
    Ok(())
}

fn validate_identifier(field: &str, value: &str) -> Result<(), RecoverySpecError> {
    validate_non_empty(field, value)?;
    if value.len() > MAX_IDENTIFIER_LEN {
        return Err(RecoverySpecError::OutOfRange {
            field: field.to_owned(),
            value: value.len() as u64,
            min: 1,
            max: MAX_IDENTIFIER_LEN as u64,
        });
    }
    for ch in value.chars() {
        if !(ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' || ch == '.' || ch == ':') {
            return Err(RecoverySpecError::InvalidFormat {
                field: field.to_owned(),
                reason: "标识符仅允许 ASCII 字母、数字及 _ - . :".to_owned(),
            });
        }
    }
    Ok(())
}

fn validate_relative_path(field: &str, path: &str) -> Result<(), RecoverySpecError> {
    validate_non_empty(field, path)?;
    if path.len() > MAX_PATH_LEN {
        return Err(RecoverySpecError::OutOfRange {
            field: field.to_owned(),
            value: path.len() as u64,
            min: 1,
            max: MAX_PATH_LEN as u64,
        });
    }
    if path.starts_with('/') || path.starts_with('\\') || path.contains(':') {
        return Err(RecoverySpecError::InvalidFormat {
            field: field.to_owned(),
            reason: "必须为相对路径且不得包含盘符或绝对前缀".to_owned(),
        });
    }
    if path.contains('\0') {
        return Err(RecoverySpecError::InvalidFormat {
            field: field.to_owned(),
            reason: "路径不得包含空字节".to_owned(),
        });
    }
    for segment in path.split(['/', '\\']) {
        if segment == ".." {
            return Err(RecoverySpecError::InvalidFormat {
                field: field.to_owned(),
                reason: "路径不得包含上级目录跳转符号 ..".to_owned(),
            });
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CrashSignalKind {
    AccessViolation,
    FloatingPointTrap,
    IllegalInstruction,
    StackOverflow,
    AbortSignal,
    AudioWatchdogTimeout,
    PluginHostFault,
    OutOfMemory,
    AssertionFailure,
    Unknown,
}

impl CrashSignalKind {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::AccessViolation => "ACCESS_VIOLATION",
            Self::FloatingPointTrap => "FLOATING_POINT_TRAP",
            Self::IllegalInstruction => "ILLEGAL_INSTRUCTION",
            Self::StackOverflow => "STACK_OVERFLOW",
            Self::AbortSignal => "ABORT_SIGNAL",
            Self::AudioWatchdogTimeout => "AUDIO_WATCHDOG_TIMEOUT",
            Self::PluginHostFault => "PLUGIN_HOST_FAULT",
            Self::OutOfMemory => "OUT_OF_MEMORY",
            Self::AssertionFailure => "ASSERTION_FAILURE",
            Self::Unknown => "UNKNOWN",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AccessViolation => "内存访问违例",
            Self::FloatingPointTrap => "浮点运算异常",
            Self::IllegalInstruction => "非法指令异常",
            Self::StackOverflow => "调用栈溢出",
            Self::AbortSignal => "进程异常终止信号",
            Self::AudioWatchdogTimeout => "音频实时看门狗超时",
            Self::PluginHostFault => "插件宿主沙箱故障",
            Self::OutOfMemory => "内存耗尽",
            Self::AssertionFailure => "内部断言失败",
            Self::Unknown => "未知崩溃信号",
        }
    }

    pub fn severity_rank(self) -> u8 {
        match self {
            Self::OutOfMemory | Self::StackOverflow => 5,
            Self::AccessViolation | Self::IllegalInstruction => 4,
            Self::PluginHostFault | Self::AudioWatchdogTimeout => 4,
            Self::AbortSignal | Self::AssertionFailure => 3,
            Self::FloatingPointTrap => 2,
            Self::Unknown => 1,
        }
    }

    pub fn is_plugin_suspect_default(self) -> bool {
        matches!(
            self,
            Self::PluginHostFault
                | Self::AudioWatchdogTimeout
                | Self::FloatingPointTrap
                | Self::AccessViolation
                | Self::IllegalInstruction
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ThreadRole {
    AudioRealtime,
    PluginSandbox,
    UiMain,
    DiskStreamIo,
    MidiRouter,
    BackgroundWorker,
    WatchdogMonitor,
}

impl ThreadRole {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::AudioRealtime => "AUDIO_RT",
            Self::PluginSandbox => "PLUGIN_SANDBOX",
            Self::UiMain => "UI_MAIN",
            Self::DiskStreamIo => "DISK_IO",
            Self::MidiRouter => "MIDI_ROUTER",
            Self::BackgroundWorker => "BG_WORKER",
            Self::WatchdogMonitor => "WATCHDOG",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AudioRealtime => "音频实时线程",
            Self::PluginSandbox => "插件隔离线程",
            Self::UiMain => "界面主线程",
            Self::DiskStreamIo => "磁盘流读写线程",
            Self::MidiRouter => "MIDI 路由线程",
            Self::BackgroundWorker => "后台工作线程",
            Self::WatchdogMonitor => "看门狗监控线程",
        }
    }

    pub fn is_realtime_critical(self) -> bool {
        matches!(
            self,
            Self::AudioRealtime | Self::PluginSandbox | Self::MidiRouter
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OsPlatform {
    Windows,
    MacOs,
    Linux,
    Other,
}

impl OsPlatform {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::Windows => "WINDOWS",
            Self::MacOs => "MACOS",
            Self::Linux => "LINUX",
            Self::Other => "OTHER",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Windows => "Windows",
            Self::MacOs => "macOS",
            Self::Linux => "Linux",
            Self::Other => "其他系统",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ArtifactKind {
    MinidumpBinary,
    StackFramesJson,
    RegisterSnapshot,
    LoadedModulesList,
    AudioGraphTopology,
    OperationJournalTail,
    PluginCrashMarker,
    EnvironmentSummary,
}

impl ArtifactKind {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::MinidumpBinary => "MINIDUMP_BIN",
            Self::StackFramesJson => "STACK_FRAMES",
            Self::RegisterSnapshot => "REGISTER_SNAP",
            Self::LoadedModulesList => "LOADED_MODULES",
            Self::AudioGraphTopology => "AUDIO_GRAPH",
            Self::OperationJournalTail => "JOURNAL_TAIL",
            Self::PluginCrashMarker => "PLUGIN_MARKER",
            Self::EnvironmentSummary => "ENV_SUMMARY",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MinidumpBinary => "最小转储二进制文件",
            Self::StackFramesJson => "调用栈帧清单",
            Self::RegisterSnapshot => "寄存器快照",
            Self::LoadedModulesList => "已加载模块列表",
            Self::AudioGraphTopology => "音频路由拓扑快照",
            Self::OperationJournalTail => "操作日志尾部摘录",
            Self::PluginCrashMarker => "插件崩溃标记",
            Self::EnvironmentSummary => "运行环境摘要",
        }
    }

    pub fn default_required(self) -> bool {
        matches!(
            self,
            Self::MinidumpBinary | Self::EnvironmentSummary | Self::OperationJournalTail
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtifactEntry {
    pub artifact_id: String,
    pub kind: ArtifactKind,
    pub relative_path: String,
    pub byte_size: u64,
    pub digest: u64,
    pub compressed: bool,
    pub redacted: bool,
    pub required_for_triage: bool,
}

impl ArtifactEntry {
    pub fn validate(&self) -> Result<(), RecoverySpecError> {
        validate_identifier("artifact_id", &self.artifact_id)?;
        validate_relative_path("relative_path", &self.relative_path)?;
        if self.byte_size == 0 {
            return Err(RecoverySpecError::OutOfRange {
                field: "byte_size".to_owned(),
                value: 0,
                min: 1,
                max: u64::MAX,
            });
        }
        Ok(())
    }

    pub fn fold_hash(&self, hash: u64) -> u64 {
        let mut h = hash_str(hash, &self.artifact_id);
        h = hash_str(h, self.kind.as_code());
        h = hash_str(h, &self.relative_path);
        h = hash_u64(h, self.byte_size);
        h = hash_u64(h, self.digest);
        h = hash_bool(h, self.compressed);
        h = hash_bool(h, self.redacted);
        hash_bool(h, self.required_for_triage)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreadFrameSummary {
    pub frame_index: u32,
    pub module_name: String,
    pub symbol_name: Option<String>,
    pub instruction_offset: u64,
    pub plugin_id: Option<String>,
    pub in_audio_callback: bool,
}

impl ThreadFrameSummary {
    pub fn validate(&self) -> Result<(), RecoverySpecError> {
        validate_non_empty("module_name", &self.module_name)?;
        if let Some(plugin_id) = &self.plugin_id {
            validate_identifier("frame.plugin_id", plugin_id)?;
        }
        Ok(())
    }

    pub fn fold_hash(&self, hash: u64) -> u64 {
        let mut h = hash_u32(hash, self.frame_index);
        h = hash_str(h, &self.module_name);
        h = hash_opt_str(h, &self.symbol_name);
        h = hash_u64(h, self.instruction_offset);
        h = hash_opt_str(h, &self.plugin_id);
        hash_bool(h, self.in_audio_callback)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreadSnapshot {
    pub thread_id: u64,
    pub name: String,
    pub role: ThreadRole,
    pub crashed: bool,
    pub frames: Vec<ThreadFrameSummary>,
}

impl ThreadSnapshot {
    pub fn validate(&self) -> Result<(), RecoverySpecError> {
        if self.thread_id == 0 {
            return Err(RecoverySpecError::OutOfRange {
                field: "thread_id".to_owned(),
                value: 0,
                min: 1,
                max: u64::MAX,
            });
        }
        validate_non_empty("thread.name", &self.name)?;
        if self.frames.len() > MAX_FRAMES_PER_THREAD {
            return Err(RecoverySpecError::CapacityExceeded {
                kind: "线程栈帧".to_owned(),
                limit: MAX_FRAMES_PER_THREAD,
                actual: self.frames.len(),
            });
        }
        for frame in &self.frames {
            frame.validate()?;
        }
        Ok(())
    }

    pub fn collect_plugin_ids(&self) -> BTreeSet<String> {
        let mut ids = BTreeSet::new();
        for frame in &self.frames {
            if let Some(pid) = &frame.plugin_id {
                ids.insert(pid.clone());
            }
        }
        ids
    }

    pub fn fold_hash(&self, hash: u64) -> u64 {
        let mut h = hash_u64(hash, self.thread_id);
        h = hash_str(h, &self.name);
        h = hash_str(h, self.role.as_code());
        h = hash_bool(h, self.crashed);
        h = hash_u64(h, self.frames.len() as u64);
        for frame in &self.frames {
            h = frame.fold_hash(h);
        }
        h
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadedModuleRecord {
    pub module_name: String,
    pub version: String,
    pub base_address: u64,
    pub image_size: u64,
    pub is_third_party_plugin: bool,
    pub plugin_id: Option<String>,
    pub signed: bool,
}

impl LoadedModuleRecord {
    pub fn validate(&self) -> Result<(), RecoverySpecError> {
        validate_non_empty("module_name", &self.module_name)?;
        validate_non_empty("module.version", &self.version)?;
        if self.image_size == 0 {
            return Err(RecoverySpecError::OutOfRange {
                field: "module.image_size".to_owned(),
                value: 0,
                min: 1,
                max: u64::MAX,
            });
        }
        if self.is_third_party_plugin && self.plugin_id.is_none() {
            return Err(RecoverySpecError::EmptyField {
                field: "module.plugin_id".to_owned(),
            });
        }
        if let Some(pid) = &self.plugin_id {
            validate_identifier("module.plugin_id", pid)?;
        }
        Ok(())
    }

    pub fn contains_address(&self, addr: u64) -> bool {
        match self.base_address.checked_add(self.image_size) {
            Some(end) => addr >= self.base_address && addr < end,
            None => false,
        }
    }

    pub fn fold_hash(&self, hash: u64) -> u64 {
        let mut h = hash_str(hash, &self.module_name);
        h = hash_str(h, &self.version);
        h = hash_u64(h, self.base_address);
        h = hash_u64(h, self.image_size);
        h = hash_bool(h, self.is_third_party_plugin);
        h = hash_opt_str(h, &self.plugin_id);
        hash_bool(h, self.signed)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostEnvironmentInfo {
    pub app_version: String,
    pub schema_version: u32,
    pub os_platform: OsPlatform,
    pub os_version: String,
    pub cpu_arch: String,
    pub sample_rate_hz: u32,
    pub buffer_size_frames: u32,
    pub audio_backend: String,
    pub active_project_id: String,
    pub active_project_revision: u64,
    pub safe_mode_active: bool,
}

impl HostEnvironmentInfo {
    pub fn validate(&self) -> Result<(), RecoverySpecError> {
        validate_non_empty("app_version", &self.app_version)?;
        validate_non_empty("os_version", &self.os_version)?;
        validate_non_empty("cpu_arch", &self.cpu_arch)?;
        validate_non_empty("audio_backend", &self.audio_backend)?;
        validate_identifier("active_project_id", &self.active_project_id)?;
        if self.schema_version == 0 {
            return Err(RecoverySpecError::OutOfRange {
                field: "schema_version".to_owned(),
                value: 0,
                min: 1,
                max: u32::MAX as u64,
            });
        }
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(RecoverySpecError::OutOfRange {
                field: "sample_rate_hz".to_owned(),
                value: u64::from(self.sample_rate_hz),
                min: u64::from(MIN_SAMPLE_RATE_HZ),
                max: u64::from(MAX_SAMPLE_RATE_HZ),
            });
        }
        if self.buffer_size_frames < MIN_BUFFER_FRAMES
            || self.buffer_size_frames > MAX_BUFFER_FRAMES
        {
            return Err(RecoverySpecError::OutOfRange {
                field: "buffer_size_frames".to_owned(),
                value: u64::from(self.buffer_size_frames),
                min: u64::from(MIN_BUFFER_FRAMES),
                max: u64::from(MAX_BUFFER_FRAMES),
            });
        }
        Ok(())
    }

    pub fn fold_hash(&self, hash: u64) -> u64 {
        let mut h = hash_str(hash, &self.app_version);
        h = hash_u32(h, self.schema_version);
        h = hash_str(h, self.os_platform.as_code());
        h = hash_str(h, &self.os_version);
        h = hash_str(h, &self.cpu_arch);
        h = hash_u32(h, self.sample_rate_hz);
        h = hash_u32(h, self.buffer_size_frames);
        h = hash_str(h, &self.audio_backend);
        h = hash_str(h, &self.active_project_id);
        h = hash_u64(h, self.active_project_revision);
        hash_bool(h, self.safe_mode_active)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TriageSummary {
    pub manifest_id: String,
    pub signal_label_zh: String,
    pub severity_rank: u8,
    pub fault_module: Option<String>,
    pub crashed_thread_count: usize,
    pub suspected_plugin_ids: BTreeSet<String>,
    pub total_artifact_bytes: u64,
    pub missing_required_kinds: BTreeSet<ArtifactKind>,
    pub integrity_verified: bool,
    pub headline_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrashMinidumpManifest {
    pub manifest_id: String,
    pub crash_timestamp_ms: u64,
    pub uptime_ms: u64,
    pub signal_kind: CrashSignalKind,
    pub fault_address: Option<u64>,
    pub fault_module: Option<String>,
    pub suspected_plugin_ids: BTreeSet<String>,
    pub environment: HostEnvironmentInfo,
    pub threads: Vec<ThreadSnapshot>,
    pub modules: BTreeMap<String, LoadedModuleRecord>,
    pub artifacts: BTreeMap<String, ArtifactEntry>,
    pub manifest_checksum: u64,
}

impl CrashMinidumpManifest {
    pub fn new(
        manifest_id: String,
        crash_timestamp_ms: u64,
        uptime_ms: u64,
        signal_kind: CrashSignalKind,
        fault_address: Option<u64>,
        fault_module: Option<String>,
        environment: HostEnvironmentInfo,
    ) -> Result<Self, RecoverySpecError> {
        validate_identifier("manifest_id", &manifest_id)?;
        environment.validate()?;
        if let Some(module) = &fault_module {
            validate_non_empty("fault_module", module)?;
        }
        Ok(Self {
            manifest_id,
            crash_timestamp_ms,
            uptime_ms,
            signal_kind,
            fault_address,
            fault_module,
            suspected_plugin_ids: BTreeSet::new(),
            environment,
            threads: Vec::new(),
            modules: BTreeMap::new(),
            artifacts: BTreeMap::new(),
            manifest_checksum: 0,
        })
    }

    pub fn add_thread(&mut self, snapshot: ThreadSnapshot) -> Result<(), RecoverySpecError> {
        snapshot.validate()?;
        if self.threads.len() >= MAX_THREADS_PER_MANIFEST {
            return Err(RecoverySpecError::CapacityExceeded {
                kind: "崩溃线程快照".to_owned(),
                limit: MAX_THREADS_PER_MANIFEST,
                actual: self.threads.len() + 1,
            });
        }
        if self
            .threads
            .iter()
            .any(|existing| existing.thread_id == snapshot.thread_id)
        {
            return Err(RecoverySpecError::DuplicateEntry {
                kind: "线程快照".to_owned(),
                id: snapshot.thread_id.to_string(),
            });
        }
        self.threads.push(snapshot);
        Ok(())
    }

    pub fn add_module(&mut self, record: LoadedModuleRecord) -> Result<(), RecoverySpecError> {
        record.validate()?;
        if self.modules.len() >= MAX_MODULES_PER_MANIFEST {
            return Err(RecoverySpecError::CapacityExceeded {
                kind: "已加载模块".to_owned(),
                limit: MAX_MODULES_PER_MANIFEST,
                actual: self.modules.len() + 1,
            });
        }
        if self.modules.contains_key(&record.module_name) {
            return Err(RecoverySpecError::DuplicateEntry {
                kind: "已加载模块".to_owned(),
                id: record.module_name,
            });
        }
        self.modules.insert(record.module_name.clone(), record);
        Ok(())
    }

    pub fn add_artifact(&mut self, entry: ArtifactEntry) -> Result<(), RecoverySpecError> {
        entry.validate()?;
        if self.artifacts.len() >= MAX_ARTIFACTS_PER_MANIFEST {
            return Err(RecoverySpecError::CapacityExceeded {
                kind: "转储附件".to_owned(),
                limit: MAX_ARTIFACTS_PER_MANIFEST,
                actual: self.artifacts.len() + 1,
            });
        }
        if self.artifacts.contains_key(&entry.artifact_id) {
            return Err(RecoverySpecError::DuplicateEntry {
                kind: "转储附件".to_owned(),
                id: entry.artifact_id,
            });
        }
        self.artifacts.insert(entry.artifact_id.clone(), entry);
        Ok(())
    }

    pub fn infer_suspected_plugins(&mut self) -> BTreeSet<String> {
        let mut found = BTreeSet::new();
        if let Some(module_name) = &self.fault_module {
            if let Some(module) = self.modules.get(module_name) {
                if module.is_third_party_plugin {
                    if let Some(pid) = &module.plugin_id {
                        found.insert(pid.clone());
                    }
                }
            }
        }
        if let Some(addr) = self.fault_address {
            for module in self.modules.values() {
                if module.is_third_party_plugin && module.contains_address(addr) {
                    if let Some(pid) = &module.plugin_id {
                        found.insert(pid.clone());
                    }
                }
            }
        }
        for thread in &self.threads {
            if thread.crashed || thread.role == ThreadRole::PluginSandbox {
                for pid in thread.collect_plugin_ids() {
                    found.insert(pid);
                }
                for frame in &thread.frames {
                    if let Some(module) = self.modules.get(&frame.module_name) {
                        if module.is_third_party_plugin {
                            if let Some(pid) = &module.plugin_id {
                                found.insert(pid.clone());
                            }
                        }
                    }
                }
            }
        }
        for pid in &found {
            self.suspected_plugin_ids.insert(pid.clone());
        }
        found
    }

    pub fn compute_checksum(&self) -> u64 {
        let mut h = FNV_OFFSET_BASIS_64;
        h = hash_str(h, &self.manifest_id);
        h = hash_u64(h, self.crash_timestamp_ms);
        h = hash_u64(h, self.uptime_ms);
        h = hash_str(h, self.signal_kind.as_code());
        h = hash_opt_u64(h, self.fault_address);
        h = hash_opt_str(h, &self.fault_module);
        h = hash_u64(h, self.suspected_plugin_ids.len() as u64);
        for pid in &self.suspected_plugin_ids {
            h = hash_str(h, pid);
        }
        h = self.environment.fold_hash(h);
        h = hash_u64(h, self.threads.len() as u64);
        for thread in &self.threads {
            h = thread.fold_hash(h);
        }
        h = hash_u64(h, self.modules.len() as u64);
        for module in self.modules.values() {
            h = module.fold_hash(h);
        }
        h = hash_u64(h, self.artifacts.len() as u64);
        for artifact in self.artifacts.values() {
            h = artifact.fold_hash(h);
        }
        h
    }

    pub fn seal(&mut self) -> Result<u64, RecoverySpecError> {
        self.validate_fields()?;
        let checksum = self.compute_checksum();
        self.manifest_checksum = checksum;
        Ok(checksum)
    }

    pub fn validate_fields(&self) -> Result<(), RecoverySpecError> {
        validate_identifier("manifest_id", &self.manifest_id)?;
        self.environment.validate()?;
        if let Some(module) = &self.fault_module {
            validate_non_empty("fault_module", module)?;
        }
        for pid in &self.suspected_plugin_ids {
            validate_identifier("suspected_plugin_id", pid)?;
        }
        for thread in &self.threads {
            thread.validate()?;
        }
        for module in self.modules.values() {
            module.validate()?;
        }
        for artifact in self.artifacts.values() {
            artifact.validate()?;
        }
        Ok(())
    }

    pub fn verify_integrity(&self) -> Result<(), RecoverySpecError> {
        self.validate_fields()?;
        let expected = self.compute_checksum();
        if self.manifest_checksum != expected {
            return Err(RecoverySpecError::ChecksumMismatch {
                target: format!("崩溃转储清单 {}", self.manifest_id),
                expected,
                actual: self.manifest_checksum,
            });
        }
        Ok(())
    }

    pub fn total_artifact_bytes(&self) -> u64 {
        let mut total = 0u64;
        for entry in self.artifacts.values() {
            total = total.saturating_add(entry.byte_size);
        }
        total
    }

    pub fn missing_required_artifacts(&self) -> BTreeSet<ArtifactKind> {
        let mut present = BTreeSet::new();
        for entry in self.artifacts.values() {
            present.insert(entry.kind);
        }
        let mut missing = BTreeSet::new();
        for kind in [
            ArtifactKind::MinidumpBinary,
            ArtifactKind::EnvironmentSummary,
            ArtifactKind::OperationJournalTail,
        ] {
            if !present.contains(&kind) {
                missing.insert(kind);
            }
        }
        missing
    }

    pub fn build_triage_summary(&self) -> TriageSummary {
        let crashed_thread_count = self.threads.iter().filter(|t| t.crashed).count();
        let missing_required_kinds = self.missing_required_artifacts();
        let integrity_verified = self.verify_integrity().is_ok();
        let plugin_note = if self.suspected_plugin_ids.is_empty() {
            "未命中可疑第三方插件".to_owned()
        } else {
            format!("疑似涉及 {} 个第三方插件", self.suspected_plugin_ids.len())
        };
        let headline_zh = format!(
            "{}（严重度 {}）：{plugin_note}，崩溃线程 {crashed_thread_count} 个",
            self.signal_kind.label_zh(),
            self.signal_kind.severity_rank()
        );
        TriageSummary {
            manifest_id: self.manifest_id.clone(),
            signal_label_zh: self.signal_kind.label_zh().to_owned(),
            severity_rank: self.signal_kind.severity_rank(),
            fault_module: self.fault_module.clone(),
            crashed_thread_count,
            suspected_plugin_ids: self.suspected_plugin_ids.clone(),
            total_artifact_bytes: self.total_artifact_bytes(),
            missing_required_kinds,
            integrity_verified,
            headline_zh,
        }
    }

    pub fn export_canonical_text(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!("MANIFEST_ID={}\n", self.manifest_id));
        out.push_str(&format!("TIMESTAMP_MS={}\n", self.crash_timestamp_ms));
        out.push_str(&format!("UPTIME_MS={}\n", self.uptime_ms));
        out.push_str(&format!("SIGNAL={}\n", self.signal_kind.as_code()));
        out.push_str(&format!("APP_VERSION={}\n", self.environment.app_version));
        out.push_str(&format!("OS={}\n", self.environment.os_platform.as_code()));
        out.push_str(&format!(
            "SAMPLE_RATE={}\n",
            self.environment.sample_rate_hz
        ));
        out.push_str(&format!(
            "BUFFER_FRAMES={}\n",
            self.environment.buffer_size_frames
        ));
        out.push_str(&format!(
            "PROJECT_ID={}\n",
            self.environment.active_project_id
        ));
        out.push_str(&format!(
            "PROJECT_REV={}\n",
            self.environment.active_project_revision
        ));
        out.push_str(&format!("THREADS={}\n", self.threads.len()));
        out.push_str(&format!("MODULES={}\n", self.modules.len()));
        out.push_str(&format!("ARTIFACTS={}\n", self.artifacts.len()));
        out.push_str(&format!("CHECKSUM={:#018x}\n", self.manifest_checksum));
        out
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MinidumpRetentionPolicy {
    pub max_dumps: usize,
    pub max_total_bytes: u64,
    pub max_age_ms: u64,
    pub keep_pinned_count: usize,
}

impl MinidumpRetentionPolicy {
    pub fn default_policy() -> Self {
        Self {
            max_dumps: 32,
            max_total_bytes: 256 * 1024 * 1024,
            max_age_ms: 30 * 24 * 60 * 60 * 1000,
            keep_pinned_count: 8,
        }
    }

    pub fn validate(&self) -> Result<(), RecoverySpecError> {
        if self.max_dumps == 0 {
            return Err(RecoverySpecError::OutOfRange {
                field: "max_dumps".to_owned(),
                value: 0,
                min: 1,
                max: 10_000,
            });
        }
        if self.max_total_bytes == 0 {
            return Err(RecoverySpecError::OutOfRange {
                field: "max_total_bytes".to_owned(),
                value: 0,
                min: 1,
                max: u64::MAX,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredDumpMeta {
    pub manifest_id: String,
    pub crash_timestamp_ms: u64,
    pub byte_size: u64,
    pub pinned: bool,
    pub suspected_plugins: BTreeSet<String>,
    pub checksum: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PruneResult {
    pub removed_ids: Vec<String>,
    pub reclaimed_bytes: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MinidumpVaultIndex {
    entries: BTreeMap<String, StoredDumpMeta>,
}

impl MinidumpVaultIndex {
    pub fn new() -> Self {
        Self {
            entries: BTreeMap::new(),
        }
    }

    pub fn register_manifest(
        &mut self,
        manifest: &CrashMinidumpManifest,
    ) -> Result<(), RecoverySpecError> {
        manifest.verify_integrity()?;
        if self.entries.contains_key(&manifest.manifest_id) {
            return Err(RecoverySpecError::DuplicateEntry {
                kind: "转储索引条目".to_owned(),
                id: manifest.manifest_id.clone(),
            });
        }
        self.entries.insert(
            manifest.manifest_id.clone(),
            StoredDumpMeta {
                manifest_id: manifest.manifest_id.clone(),
                crash_timestamp_ms: manifest.crash_timestamp_ms,
                byte_size: manifest.total_artifact_bytes(),
                pinned: false,
                suspected_plugins: manifest.suspected_plugin_ids.clone(),
                checksum: manifest.manifest_checksum,
            },
        );
        Ok(())
    }

    pub fn get(&self, manifest_id: &str) -> Option<&StoredDumpMeta> {
        self.entries.get(manifest_id)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn set_pinned(&mut self, manifest_id: &str, pinned: bool) -> Result<(), RecoverySpecError> {
        match self.entries.get_mut(manifest_id) {
            Some(meta) => {
                meta.pinned = pinned;
                Ok(())
            }
            None => Err(RecoverySpecError::NotFound {
                kind: "转储索引条目".to_owned(),
                id: manifest_id.to_owned(),
            }),
        }
    }

    pub fn total_bytes(&self) -> u64 {
        let mut sum = 0u64;
        for meta in self.entries.values() {
            sum = sum.saturating_add(meta.byte_size);
        }
        sum
    }

    pub fn find_by_plugin(&self, plugin_id: &str) -> Vec<String> {
        let mut matched = Vec::new();
        for (id, meta) in &self.entries {
            if meta.suspected_plugins.contains(plugin_id) {
                matched.push(id.clone());
            }
        }
        matched
    }

    pub fn prune_by_policy(
        &mut self,
        now_ms: u64,
        policy: &MinidumpRetentionPolicy,
    ) -> Result<PruneResult, RecoverySpecError> {
        policy.validate()?;
        let mut removed_ids = Vec::new();
        let mut reclaimed_bytes = 0u64;
        let mut expired = Vec::new();
        for (id, meta) in &self.entries {
            if !meta.pinned && now_ms.saturating_sub(meta.crash_timestamp_ms) > policy.max_age_ms {
                expired.push(id.clone());
            }
        }
        for id in expired {
            if let Some(removed) = self.entries.remove(&id) {
                reclaimed_bytes = reclaimed_bytes.saturating_add(removed.byte_size);
                removed_ids.push(id);
            }
        }
        let mut pinned_order: Vec<(u64, String)> = self
            .entries
            .values()
            .filter(|m| m.pinned)
            .map(|m| (m.crash_timestamp_ms, m.manifest_id.clone()))
            .collect();
        pinned_order.sort();
        let excess_pinned = pinned_order.len().saturating_sub(policy.keep_pinned_count);
        for (_, id) in pinned_order.into_iter().take(excess_pinned) {
            if let Some(meta) = self.entries.get_mut(&id) {
                meta.pinned = false;
            }
        }
        let mut candidates: Vec<(u64, String)> = self
            .entries
            .values()
            .filter(|m| !m.pinned)
            .map(|m| (m.crash_timestamp_ms, m.manifest_id.clone()))
            .collect();
        candidates.sort();
        for (_, id) in candidates {
            if self.entries.len() <= policy.max_dumps
                && self.total_bytes() <= policy.max_total_bytes
            {
                break;
            }
            if let Some(removed) = self.entries.remove(&id) {
                reclaimed_bytes = reclaimed_bytes.saturating_add(removed.byte_size);
                removed_ids.push(id);
            }
        }
        Ok(PruneResult {
            removed_ids,
            reclaimed_bytes,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PluginFormat {
    Vst3,
    Clap,
    AudioUnit,
    InternalBuiltin,
    Other,
}

impl PluginFormat {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::Vst3 => "VST3",
            Self::Clap => "CLAP",
            Self::AudioUnit => "AU",
            Self::InternalBuiltin => "BUILTIN",
            Self::Other => "OTHER",
        }
    }

    pub fn is_third_party(self) -> bool {
        !matches!(self, Self::InternalBuiltin)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PluginRiskLevel {
    Trusted,
    Watchlist,
    Quarantined,
    PermanentlyBlocked,
}

impl PluginRiskLevel {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Trusted => "可信",
            Self::Watchlist => "观察名单",
            Self::Quarantined => "临时隔离",
            Self::PermanentlyBlocked => "永久屏蔽",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BlockReason {
    CrashFaultModule,
    CrashStackTrace,
    WatchdogHang,
    SafeModeAllThirdParty,
    UserManualBlock,
    RepeatedInstability,
    UnsignedBinary,
}

impl BlockReason {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::CrashFaultModule => "崩溃故障模块直接命中",
            Self::CrashStackTrace => "崩溃调用栈命中",
            Self::WatchdogHang => "触发音频看门狗挂起",
            Self::SafeModeAllThirdParty => "安全模式屏蔽全部第三方插件",
            Self::UserManualBlock => "用户手动屏蔽",
            Self::RepeatedInstability => "连续多次触发不稳定崩溃",
            Self::UnsignedBinary => "未签名的第三方二进制模块",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginDescriptor {
    pub plugin_id: String,
    pub display_name: String,
    pub vendor: String,
    pub version: String,
    pub format: PluginFormat,
    pub binary_module_name: String,
    pub signed: bool,
    pub bypass_supported: bool,
}

impl PluginDescriptor {
    pub fn validate(&self) -> Result<(), RecoverySpecError> {
        validate_identifier("plugin_id", &self.plugin_id)?;
        validate_non_empty("display_name", &self.display_name)?;
        validate_non_empty("vendor", &self.vendor)?;
        validate_non_empty("version", &self.version)?;
        validate_non_empty("binary_module_name", &self.binary_module_name)?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginQuarantineEntry {
    pub plugin_id: String,
    pub risk_level: PluginRiskLevel,
    pub crash_count: u32,
    pub last_crash_timestamp_ms: u64,
    pub last_manifest_id: Option<String>,
    pub reasons: BTreeSet<BlockReason>,
    pub quarantine_until_ms: Option<u64>,
    pub bypassed_in_project: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SafeModeProfile {
    Disabled,
    QuarantineSuspectsOnly,
    DisableAllThirdParty,
    MinimalCoreOnly,
    DiagnosticDryRun,
}

impl SafeModeProfile {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Disabled => "正常模式",
            Self::QuarantineSuspectsOnly => "仅隔离可疑插件",
            Self::DisableAllThirdParty => "禁用全部第三方插件",
            Self::MinimalCoreOnly => "仅核心引擎最小模式",
            Self::DiagnosticDryRun => "只读诊断预演模式",
        }
    }

    pub fn blocks_all_third_party(self) -> bool {
        matches!(
            self,
            Self::DisableAllThirdParty | Self::MinimalCoreOnly | Self::DiagnosticDryRun
        )
    }

    pub fn can_transition_to(self, target: Self) -> bool {
        match (self, target) {
            (a, b) if a == b => true,
            (Self::DiagnosticDryRun, Self::Disabled) => false,
            _ => true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SafeModeConfig {
    pub profile: SafeModeProfile,
    pub auto_enter_after_crashes: u32,
    pub crash_window_ms: u64,
    pub max_consecutive_plugin_crashes: u32,
    pub quarantine_duration_ms: u64,
    pub allow_internal_plugins: bool,
    pub preserve_plugin_automation_data: bool,
    pub preserve_plugin_state_blob: bool,
    pub disable_audio_input_monitoring: bool,
    pub disable_background_rendering: bool,
    pub force_safe_buffer_frames: Option<u32>,
}

impl SafeModeConfig {
    pub fn default_config() -> Self {
        Self {
            profile: SafeModeProfile::QuarantineSuspectsOnly,
            auto_enter_after_crashes: 2,
            crash_window_ms: 15 * 60 * 1000,
            max_consecutive_plugin_crashes: 2,
            quarantine_duration_ms: 24 * 60 * 60 * 1000,
            allow_internal_plugins: true,
            preserve_plugin_automation_data: true,
            preserve_plugin_state_blob: true,
            disable_audio_input_monitoring: true,
            disable_background_rendering: true,
            force_safe_buffer_frames: Some(DEFAULT_SAFE_BUFFER_FRAMES),
        }
    }

    pub fn validate(&self) -> Result<(), RecoverySpecError> {
        if self.auto_enter_after_crashes == 0 {
            return Err(RecoverySpecError::OutOfRange {
                field: "auto_enter_after_crashes".to_owned(),
                value: 0,
                min: 1,
                max: 100,
            });
        }
        if self.max_consecutive_plugin_crashes == 0 {
            return Err(RecoverySpecError::OutOfRange {
                field: "max_consecutive_plugin_crashes".to_owned(),
                value: 0,
                min: 1,
                max: 100,
            });
        }
        if let Some(frames) = self.force_safe_buffer_frames {
            if frames < MIN_BUFFER_FRAMES || frames > MAX_BUFFER_FRAMES {
                return Err(RecoverySpecError::OutOfRange {
                    field: "force_safe_buffer_frames".to_owned(),
                    value: u64::from(frames),
                    min: u64::from(MIN_BUFFER_FRAMES),
                    max: u64::from(MAX_BUFFER_FRAMES),
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginInstanceRef {
    pub instance_id: String,
    pub plugin_id: String,
    pub track_id: String,
    pub slot_index: u32,
    pub was_bypassed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SafeModeDecision {
    pub enter_safe_mode: bool,
    pub chosen_profile: SafeModeProfile,
    pub trigger_reason: String,
    pub blocked_plugins: BTreeMap<String, BTreeSet<BlockReason>>,
    pub allowed_plugins: BTreeSet<String>,
    pub bypassed_instances: BTreeMap<String, String>,
    pub effective_buffer_frames: u32,
    pub preserve_state_blobs: bool,
    pub preserve_automation: bool,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SafeModeRegistry {
    descriptors: BTreeMap<String, PluginDescriptor>,
    quarantines: BTreeMap<String, PluginQuarantineEntry>,
    crash_timestamps: Vec<u64>,
    current_profile: Option<SafeModeProfile>,
}

impl SafeModeRegistry {
    pub fn new() -> Self {
        Self {
            descriptors: BTreeMap::new(),
            quarantines: BTreeMap::new(),
            crash_timestamps: Vec::new(),
            current_profile: Some(SafeModeProfile::Disabled),
        }
    }

    pub fn register_plugin(
        &mut self,
        descriptor: PluginDescriptor,
    ) -> Result<(), RecoverySpecError> {
        descriptor.validate()?;
        if self.descriptors.contains_key(&descriptor.plugin_id) {
            return Err(RecoverySpecError::DuplicateEntry {
                kind: "插件描述符".to_owned(),
                id: descriptor.plugin_id,
            });
        }
        self.descriptors
            .insert(descriptor.plugin_id.clone(), descriptor);
        Ok(())
    }

    pub fn transition_profile(&mut self, target: SafeModeProfile) -> Result<(), RecoverySpecError> {
        let from = match self.current_profile {
            Some(p) => p,
            None => SafeModeProfile::Disabled,
        };
        if !from.can_transition_to(target) {
            return Err(RecoverySpecError::UnsafeModeTransition {
                from: from.label_zh().to_owned(),
                to: target.label_zh().to_owned(),
            });
        }
        self.current_profile = Some(target);
        Ok(())
    }

    pub fn current_profile(&self) -> SafeModeProfile {
        match self.current_profile {
            Some(p) => p,
            None => SafeModeProfile::Disabled,
        }
    }

    pub fn record_crash_from_manifest(
        &mut self,
        manifest: &CrashMinidumpManifest,
        config: &SafeModeConfig,
    ) -> Result<BTreeSet<String>, RecoverySpecError> {
        manifest.verify_integrity()?;
        config.validate()?;
        self.crash_timestamps.push(manifest.crash_timestamp_ms);
        self.crash_timestamps.sort();
        let mut impacted = BTreeSet::new();
        let fault_module_plugin = manifest
            .fault_module
            .as_ref()
            .and_then(|mod_name| manifest.modules.get(mod_name))
            .and_then(|m| {
                if m.is_third_party_plugin {
                    m.plugin_id.clone()
                } else {
                    None
                }
            });
        let mut suspects = manifest.suspected_plugin_ids.clone();
        if let Some(pid) = &fault_module_plugin {
            suspects.insert(pid.clone());
        }
        for pid in suspects {
            let entry =
                self.quarantines
                    .entry(pid.clone())
                    .or_insert_with(|| PluginQuarantineEntry {
                        plugin_id: pid.clone(),
                        risk_level: PluginRiskLevel::Trusted,
                        crash_count: 0,
                        last_crash_timestamp_ms: 0,
                        last_manifest_id: None,
                        reasons: BTreeSet::new(),
                        quarantine_until_ms: None,
                        bypassed_in_project: false,
                    });
            entry.crash_count = entry.crash_count.saturating_add(1);
            entry.last_crash_timestamp_ms = manifest.crash_timestamp_ms;
            entry.last_manifest_id = Some(manifest.manifest_id.clone());
            if fault_module_plugin.as_deref() == Some(pid.as_str()) {
                entry.reasons.insert(BlockReason::CrashFaultModule);
            } else {
                entry.reasons.insert(BlockReason::CrashStackTrace);
            }
            if manifest.signal_kind == CrashSignalKind::AudioWatchdogTimeout {
                entry.reasons.insert(BlockReason::WatchdogHang);
            }
            if let Some(desc) = self.descriptors.get(&pid) {
                if !desc.signed && desc.format.is_third_party() {
                    entry.reasons.insert(BlockReason::UnsignedBinary);
                }
            }
            if entry.crash_count >= config.max_consecutive_plugin_crashes {
                entry.reasons.insert(BlockReason::RepeatedInstability);
                entry.risk_level = PluginRiskLevel::Quarantined;
                entry.quarantine_until_ms = Some(
                    manifest
                        .crash_timestamp_ms
                        .saturating_add(config.quarantine_duration_ms),
                );
                entry.bypassed_in_project = true;
            } else if entry.risk_level == PluginRiskLevel::Trusted {
                entry.risk_level = PluginRiskLevel::Watchlist;
            }
            impacted.insert(pid);
        }
        Ok(impacted)
    }

    pub fn manual_block(
        &mut self,
        plugin_id: &str,
        permanent: bool,
        until_ms: Option<u64>,
    ) -> Result<(), RecoverySpecError> {
        validate_identifier("plugin_id", plugin_id)?;
        let entry = self
            .quarantines
            .entry(plugin_id.to_owned())
            .or_insert_with(|| PluginQuarantineEntry {
                plugin_id: plugin_id.to_owned(),
                risk_level: PluginRiskLevel::Trusted,
                crash_count: 0,
                last_crash_timestamp_ms: 0,
                last_manifest_id: None,
                reasons: BTreeSet::new(),
                quarantine_until_ms: None,
                bypassed_in_project: false,
            });
        entry.reasons.insert(BlockReason::UserManualBlock);
        entry.bypassed_in_project = true;
        if permanent {
            entry.risk_level = PluginRiskLevel::PermanentlyBlocked;
            entry.quarantine_until_ms = None;
        } else {
            entry.risk_level = PluginRiskLevel::Quarantined;
            entry.quarantine_until_ms = until_ms;
        }
        Ok(())
    }

    pub fn clear_block(&mut self, plugin_id: &str) -> Result<(), RecoverySpecError> {
        match self.quarantines.get_mut(plugin_id) {
            Some(entry) => {
                entry.risk_level = PluginRiskLevel::Trusted;
                entry.reasons.clear();
                entry.quarantine_until_ms = None;
                entry.bypassed_in_project = false;
                Ok(())
            }
            None => Err(RecoverySpecError::NotFound {
                kind: "插件隔离记录".to_owned(),
                id: plugin_id.to_owned(),
            }),
        }
    }

    pub fn expire_quarantines(&mut self, now_ms: u64) -> Vec<String> {
        let mut expired = Vec::new();
        for (pid, entry) in &mut self.quarantines {
            if entry.risk_level == PluginRiskLevel::Quarantined {
                if let Some(until) = entry.quarantine_until_ms {
                    if now_ms >= until {
                        entry.risk_level = PluginRiskLevel::Watchlist;
                        entry.quarantine_until_ms = None;
                        entry.bypassed_in_project = false;
                        expired.push(pid.clone());
                    }
                }
            }
        }
        expired
    }

    pub fn recent_crash_count(&self, now_ms: u64, window_ms: u64) -> usize {
        self.crash_timestamps
            .iter()
            .filter(|ts| now_ms.saturating_sub(**ts) <= window_ms)
            .count()
    }

    pub fn evaluate_plugin_block(
        &self,
        plugin_id: &str,
        profile: SafeModeProfile,
        allow_internal: bool,
        now_ms: u64,
    ) -> BTreeSet<BlockReason> {
        let mut reasons = BTreeSet::new();
        let is_internal = match self.descriptors.get(plugin_id) {
            Some(desc) => !desc.format.is_third_party(),
            None => false,
        };
        if is_internal && allow_internal && profile != SafeModeProfile::MinimalCoreOnly {
            return reasons;
        }
        if profile.blocks_all_third_party() && !is_internal {
            reasons.insert(BlockReason::SafeModeAllThirdParty);
        }
        if profile == SafeModeProfile::MinimalCoreOnly && is_internal {
            reasons.insert(BlockReason::SafeModeAllThirdParty);
        }
        if let Some(entry) = self.quarantines.get(plugin_id) {
            match entry.risk_level {
                PluginRiskLevel::PermanentlyBlocked => {
                    for r in &entry.reasons {
                        reasons.insert(*r);
                    }
                    if reasons.is_empty() {
                        reasons.insert(BlockReason::UserManualBlock);
                    }
                }
                PluginRiskLevel::Quarantined => {
                    let still_active = match entry.quarantine_until_ms {
                        Some(until) => now_ms < until,
                        None => true,
                    };
                    if still_active {
                        for r in &entry.reasons {
                            reasons.insert(*r);
                        }
                    }
                }
                PluginRiskLevel::Watchlist => {
                    if profile != SafeModeProfile::Disabled {
                        for r in &entry.reasons {
                            reasons.insert(*r);
                        }
                    }
                }
                PluginRiskLevel::Trusted => {}
            }
        }
        reasons
    }

    pub fn plan_reopen(
        &mut self,
        config: &SafeModeConfig,
        base_buffer_frames: u32,
        instances: &[PluginInstanceRef],
        now_ms: u64,
    ) -> Result<SafeModeDecision, RecoverySpecError> {
        config.validate()?;
        if base_buffer_frames < MIN_BUFFER_FRAMES || base_buffer_frames > MAX_BUFFER_FRAMES {
            return Err(RecoverySpecError::OutOfRange {
                field: "base_buffer_frames".to_owned(),
                value: u64::from(base_buffer_frames),
                min: u64::from(MIN_BUFFER_FRAMES),
                max: u64::from(MAX_BUFFER_FRAMES),
            });
        }
        let recent_crashes = self.recent_crash_count(now_ms, config.crash_window_ms);
        let has_quarantined = self.quarantines.values().any(|q| {
            matches!(
                q.risk_level,
                PluginRiskLevel::Quarantined | PluginRiskLevel::PermanentlyBlocked
            )
        });
        let (enter_safe_mode, chosen_profile, trigger_reason) =
            if config.profile == SafeModeProfile::DiagnosticDryRun {
                (
                    true,
                    SafeModeProfile::DiagnosticDryRun,
                    "用户显式请求只读诊断预演模式".to_owned(),
                )
            } else if recent_crashes >= config.auto_enter_after_crashes as usize {
                (
                    true,
                    SafeModeProfile::DisableAllThirdParty,
                    format!(
                        "时间窗内连续崩溃 {recent_crashes} 次，达到自动安全模式阈值 {}",
                        config.auto_enter_after_crashes
                    ),
                )
            } else if has_quarantined {
                (
                    true,
                    if config.profile == SafeModeProfile::Disabled {
                        SafeModeProfile::QuarantineSuspectsOnly
                    } else {
                        config.profile
                    },
                    "检测到处于隔离或永久屏蔽状态的插件".to_owned(),
                )
            } else if config.profile != SafeModeProfile::Disabled && recent_crashes > 0 {
                (
                    true,
                    config.profile,
                    format!("最近检测到 {recent_crashes} 次异常崩溃，按配置启用安全模式"),
                )
            } else {
                (
                    false,
                    SafeModeProfile::Disabled,
                    "未检测到近期异常或隔离插件，允许正常重开".to_owned(),
                )
            };

        let mut blocked_plugins = BTreeMap::new();
        let mut allowed_plugins = BTreeSet::new();
        let mut bypassed_instances = BTreeMap::new();
        let mut notes = Vec::new();
        let mut seen_plugins = BTreeSet::new();
        for inst in instances {
            seen_plugins.insert(inst.plugin_id.clone());
        }
        for pid in self.descriptors.keys() {
            seen_plugins.insert(pid.clone());
        }
        for pid in self.quarantines.keys() {
            seen_plugins.insert(pid.clone());
        }
        for pid in seen_plugins {
            let reasons = self.evaluate_plugin_block(
                &pid,
                chosen_profile,
                config.allow_internal_plugins,
                now_ms,
            );
            if reasons.is_empty() {
                allowed_plugins.insert(pid);
            } else {
                blocked_plugins.insert(pid, reasons);
            }
        }
        for inst in instances {
            if let Some(reasons) = blocked_plugins.get(&inst.plugin_id) {
                let first_reason = match reasons.iter().next() {
                    Some(r) => r.label_zh().to_owned(),
                    None => "安全策略屏蔽".to_owned(),
                };
                bypassed_instances.insert(inst.instance_id.clone(), first_reason);
            }
        }
        let effective_buffer_frames = if enter_safe_mode {
            match config.force_safe_buffer_frames {
                Some(forced) if forced > base_buffer_frames => forced,
                _ => base_buffer_frames,
            }
        } else {
            base_buffer_frames
        };
        if enter_safe_mode {
            notes.push(format!("已启用：{}", chosen_profile.label_zh()));
            if config.preserve_plugin_state_blob {
                notes.push("已保留所有被屏蔽插件的参数状态块以便后续恢复".to_owned());
            }
            if config.preserve_plugin_automation_data {
                notes.push("已保留所有被屏蔽插件的自动化曲线数据".to_owned());
            }
            if config.disable_audio_input_monitoring {
                notes.push("安全模式下已暂时关闭音频输入监听".to_owned());
            }
            if config.disable_background_rendering {
                notes.push("安全模式下已暂时关闭后台离线渲染".to_owned());
            }
        }
        Ok(SafeModeDecision {
            enter_safe_mode,
            chosen_profile,
            trigger_reason,
            blocked_plugins,
            allowed_plugins,
            bypassed_instances,
            effective_buffer_frames,
            preserve_state_blobs: config.preserve_plugin_state_blob,
            preserve_automation: config.preserve_plugin_automation_data,
            notes,
        })
    }

    pub fn list_quarantined(&self) -> Vec<PluginQuarantineEntry> {
        self.quarantines
            .values()
            .filter(|q| {
                matches!(
                    q.risk_level,
                    PluginRiskLevel::Quarantined | PluginRiskLevel::PermanentlyBlocked
                )
            })
            .cloned()
            .collect()
    }

    pub fn quarantine_entry(&self, plugin_id: &str) -> Option<&PluginQuarantineEntry> {
        self.quarantines.get(plugin_id)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum JournalOpKind {
    TrackCreate,
    TrackDelete,
    TrackRename,
    ClipInsert,
    ClipMove,
    ClipTrim,
    ClipDelete,
    PluginInsert,
    PluginRemove,
    PluginBypass,
    PluginParameterSet,
    AutomationPointAdd,
    MixerVolumeSet,
    MixerPanSet,
    TempoChange,
    MarkerSet,
    CheckpointCommit,
    ProjectMetadataUpdate,
}

impl JournalOpKind {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::TrackCreate => "TRACK_CREATE",
            Self::TrackDelete => "TRACK_DELETE",
            Self::TrackRename => "TRACK_RENAME",
            Self::ClipInsert => "CLIP_INSERT",
            Self::ClipMove => "CLIP_MOVE",
            Self::ClipTrim => "CLIP_TRIM",
            Self::ClipDelete => "CLIP_DELETE",
            Self::PluginInsert => "PLUGIN_INSERT",
            Self::PluginRemove => "PLUGIN_REMOVE",
            Self::PluginBypass => "PLUGIN_BYPASS",
            Self::PluginParameterSet => "PLUGIN_PARAM_SET",
            Self::AutomationPointAdd => "AUTOMATION_ADD",
            Self::MixerVolumeSet => "MIXER_VOL_SET",
            Self::MixerPanSet => "MIXER_PAN_SET",
            Self::TempoChange => "TEMPO_CHANGE",
            Self::MarkerSet => "MARKER_SET",
            Self::CheckpointCommit => "CHECKPOINT_COMMIT",
            Self::ProjectMetadataUpdate => "PROJECT_META_UPDATE",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::TrackCreate => "创建轨道",
            Self::TrackDelete => "删除轨道",
            Self::TrackRename => "重命名轨道",
            Self::ClipInsert => "插入片段",
            Self::ClipMove => "移动片段",
            Self::ClipTrim => "裁剪片段",
            Self::ClipDelete => "删除片段",
            Self::PluginInsert => "挂载插件",
            Self::PluginRemove => "移除插件",
            Self::PluginBypass => "旁路插件",
            Self::PluginParameterSet => "修改插件参数",
            Self::AutomationPointAdd => "添加自动化节点",
            Self::MixerVolumeSet => "调整混音音量",
            Self::MixerPanSet => "调整混音声像",
            Self::TempoChange => "修改工程速度",
            Self::MarkerSet => "设置时间标记",
            Self::CheckpointCommit => "提交断点快照",
            Self::ProjectMetadataUpdate => "更新工程元数据",
        }
    }

    pub fn is_plugin_op(self) -> bool {
        matches!(
            self,
            Self::PluginInsert | Self::PluginRemove | Self::PluginBypass | Self::PluginParameterSet
        )
    }

    pub fn is_idempotent(self) -> bool {
        matches!(
            self,
            Self::TrackRename
                | Self::PluginBypass
                | Self::PluginParameterSet
                | Self::MixerVolumeSet
                | Self::MixerPanSet
                | Self::TempoChange
                | Self::MarkerSet
                | Self::ProjectMetadataUpdate
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JournalRecord {
    pub sequence: u64,
    pub timestamp_ms: u64,
    pub checkpoint_epoch: u64,
    pub op_kind: JournalOpKind,
    pub target_id: String,
    pub payload: String,
    pub prev_chain_hash: u64,
    pub record_checksum: u64,
    pub affected_plugin_id: Option<String>,
}

impl JournalRecord {
    pub fn compute_checksum(&self) -> u64 {
        let mut h = FNV_OFFSET_BASIS_64;
        h = hash_u64(h, self.sequence);
        h = hash_u64(h, self.timestamp_ms);
        h = hash_u64(h, self.checkpoint_epoch);
        h = hash_str(h, self.op_kind.as_code());
        h = hash_str(h, &self.target_id);
        h = hash_str(h, &self.payload);
        h = hash_u64(h, self.prev_chain_hash);
        hash_opt_str(h, &self.affected_plugin_id)
    }

    pub fn new_sealed(
        sequence: u64,
        timestamp_ms: u64,
        checkpoint_epoch: u64,
        op_kind: JournalOpKind,
        target_id: String,
        payload: String,
        prev_chain_hash: u64,
        affected_plugin_id: Option<String>,
    ) -> Self {
        let mut rec = Self {
            sequence,
            timestamp_ms,
            checkpoint_epoch,
            op_kind,
            target_id,
            payload,
            prev_chain_hash,
            record_checksum: 0,
            affected_plugin_id,
        };
        rec.record_checksum = rec.compute_checksum();
        rec
    }

    pub fn verify_checksum(&self) -> bool {
        self.record_checksum == self.compute_checksum()
    }

    pub fn verify_chain(&self, expected_prev_hash: u64) -> bool {
        self.prev_chain_hash == expected_prev_hash
    }

    pub fn estimate_byte_size(&self) -> usize {
        64 + self.target_id.len()
            + self.payload.len()
            + self.affected_plugin_id.as_ref().map_or(0, String::len)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckpointAnchor {
    pub checkpoint_id: String,
    pub epoch: u64,
    pub last_sequence: u64,
    pub chain_hash: u64,
    pub timestamp_ms: u64,
    pub project_revision: u64,
    pub state_digest: u64,
    pub verified: bool,
}

impl CheckpointAnchor {
    pub fn validate(&self) -> Result<(), RecoverySpecError> {
        validate_identifier("checkpoint_id", &self.checkpoint_id)?;
        if !self.verified {
            return Err(RecoverySpecError::InvalidSnapshotAnchor {
                checkpoint_id: self.checkpoint_id.clone(),
                reason: "断点锚点尚未通过完整性校验".to_owned(),
            });
        }
        if self.chain_hash == 0 {
            return Err(RecoverySpecError::InvalidSnapshotAnchor {
                checkpoint_id: self.checkpoint_id.clone(),
                reason: "断点链式哈希不得为零".to_owned(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CorruptReason {
    ChecksumMismatch,
    ChainHashBroken,
    SequenceGap,
    SequenceRegression,
    InvalidTimestamp,
    EmptyTarget,
    InvalidPayload,
    EpochMismatch,
    BlockedPluginOperation,
}

impl CorruptReason {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ChecksumMismatch => "记录校验和不匹配",
            Self::ChainHashBroken => "哈希链断裂",
            Self::SequenceGap => "日志序号存在断层",
            Self::SequenceRegression => "日志序号出现回退",
            Self::InvalidTimestamp => "时间戳非单调递增或非法",
            Self::EmptyTarget => "操作目标标识为空",
            Self::InvalidPayload => "操作载荷格式非法",
            Self::EpochMismatch => "断点纪元不匹配",
            Self::BlockedPluginOperation => "涉及已屏蔽插件操作",
        }
    }

    pub fn is_data_corruption(self) -> bool {
        !matches!(self, Self::BlockedPluginOperation)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadRecordSkipPolicy {
    StrictAbort,
    SkipCorruptContinue,
    SkipCorruptWithBudget {
        max_skipped: usize,
        max_consecutive_skipped: usize,
    },
    TruncateAtFirstBad,
    SkipBlockedPluginOpsOnly,
    SkipCorruptAndBlocked {
        max_skipped: usize,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReplaySkipDecision {
    Apply,
    Skip { reason: CorruptReason },
    Truncate { reason: CorruptReason },
    Abort { reason: CorruptReason },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkippedRecordReport {
    pub sequence: u64,
    pub epoch: u64,
    pub reason: CorruptReason,
    pub detail: String,
    pub raw_checksum: u64,
    pub expected_checksum: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplayValidationConfig {
    pub skip_policy: BadRecordSkipPolicy,
    pub verify_chain_hash: bool,
    pub allow_sequence_gaps: bool,
    pub max_sequence_gap: u64,
    pub enforce_monotonic_timestamp: bool,
    pub skip_blocked_plugin_ops: bool,
    pub max_replay_records: usize,
    pub stop_at_sequence: Option<u64>,
    pub dry_run_only: bool,
}

impl ReplayValidationConfig {
    pub fn default_config() -> Self {
        Self {
            skip_policy: BadRecordSkipPolicy::SkipCorruptWithBudget {
                max_skipped: 16,
                max_consecutive_skipped: 4,
            },
            verify_chain_hash: true,
            allow_sequence_gaps: false,
            max_sequence_gap: 0,
            enforce_monotonic_timestamp: true,
            skip_blocked_plugin_ops: true,
            max_replay_records: 100_000,
            stop_at_sequence: None,
            dry_run_only: false,
        }
    }

    pub fn validate(&self) -> Result<(), RecoverySpecError> {
        if self.max_replay_records == 0 {
            return Err(RecoverySpecError::OutOfRange {
                field: "max_replay_records".to_owned(),
                value: 0,
                min: 1,
                max: 10_000_000,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplayStateModel {
    pub tracks: BTreeMap<String, String>,
    pub clips: BTreeMap<String, String>,
    pub plugins: BTreeMap<String, String>,
    pub bypassed_plugins: BTreeSet<String>,
    pub plugin_params: BTreeMap<String, String>,
    pub mixer_volumes: BTreeMap<String, i32>,
    pub mixer_pans: BTreeMap<String, i32>,
    pub automation_points: BTreeMap<String, usize>,
    pub markers: BTreeMap<String, u64>,
    pub tempo_bpm_milli: u32,
    pub metadata: BTreeMap<String, String>,
}

impl Default for ReplayStateModel {
    fn default() -> Self {
        Self::new()
    }
}

impl ReplayStateModel {
    pub fn new() -> Self {
        Self {
            tracks: BTreeMap::new(),
            clips: BTreeMap::new(),
            plugins: BTreeMap::new(),
            bypassed_plugins: BTreeSet::new(),
            plugin_params: BTreeMap::new(),
            mixer_volumes: BTreeMap::new(),
            mixer_pans: BTreeMap::new(),
            automation_points: BTreeMap::new(),
            markers: BTreeMap::new(),
            tempo_bpm_milli: 120_000,
            metadata: BTreeMap::new(),
        }
    }

    pub fn apply_record(&mut self, record: &JournalRecord) -> Result<(), RecoverySpecError> {
        if record.target_id.trim().is_empty() {
            return Err(RecoverySpecError::CorruptJournalRecord {
                sequence: record.sequence,
                reason: "操作目标标识为空".to_owned(),
            });
        }
        match record.op_kind {
            JournalOpKind::TrackCreate | JournalOpKind::TrackRename => {
                self.tracks
                    .insert(record.target_id.clone(), record.payload.clone());
            }
            JournalOpKind::TrackDelete => {
                self.tracks.remove(&record.target_id);
                self.mixer_volumes.remove(&record.target_id);
                self.mixer_pans.remove(&record.target_id);
            }
            JournalOpKind::ClipInsert | JournalOpKind::ClipMove | JournalOpKind::ClipTrim => {
                self.clips
                    .insert(record.target_id.clone(), record.payload.clone());
            }
            JournalOpKind::ClipDelete => {
                self.clips.remove(&record.target_id);
            }
            JournalOpKind::PluginInsert => {
                let plugin_id = match &record.affected_plugin_id {
                    Some(pid) => pid.clone(),
                    None => record.payload.clone(),
                };
                self.plugins.insert(record.target_id.clone(), plugin_id);
            }
            JournalOpKind::PluginRemove => {
                self.plugins.remove(&record.target_id);
                self.bypassed_plugins.remove(&record.target_id);
            }
            JournalOpKind::PluginBypass => {
                if record.payload == "true" || record.payload == "1" {
                    self.bypassed_plugins.insert(record.target_id.clone());
                } else {
                    self.bypassed_plugins.remove(&record.target_id);
                }
            }
            JournalOpKind::PluginParameterSet => {
                self.plugin_params
                    .insert(record.target_id.clone(), record.payload.clone());
            }
            JournalOpKind::AutomationPointAdd => {
                let count = self
                    .automation_points
                    .entry(record.target_id.clone())
                    .or_insert(0);
                *count = count.saturating_add(1);
            }
            JournalOpKind::MixerVolumeSet => {
                let parsed = match record.payload.parse::<i32>() {
                    Ok(v) => v,
                    Err(_) => {
                        return Err(RecoverySpecError::CorruptJournalRecord {
                            sequence: record.sequence,
                            reason: "混音音量数值无法解析为整数".to_owned(),
                        });
                    }
                };
                self.mixer_volumes.insert(record.target_id.clone(), parsed);
            }
            JournalOpKind::MixerPanSet => {
                let parsed = match record.payload.parse::<i32>() {
                    Ok(v) => v,
                    Err(_) => {
                        return Err(RecoverySpecError::CorruptJournalRecord {
                            sequence: record.sequence,
                            reason: "混音声像数值无法解析为整数".to_owned(),
                        });
                    }
                };
                self.mixer_pans.insert(record.target_id.clone(), parsed);
            }
            JournalOpKind::TempoChange => {
                let bpm_milli = match record.payload.parse::<u32>() {
                    Ok(v) => v,
                    Err(_) => {
                        return Err(RecoverySpecError::CorruptJournalRecord {
                            sequence: record.sequence,
                            reason: "工程速度数值无法解析为无符号整数".to_owned(),
                        });
                    }
                };
                if bpm_milli < MIN_BPM_MILLI || bpm_milli > MAX_BPM_MILLI {
                    return Err(RecoverySpecError::OutOfRange {
                        field: "tempo_bpm_milli".to_owned(),
                        value: u64::from(bpm_milli),
                        min: u64::from(MIN_BPM_MILLI),
                        max: u64::from(MAX_BPM_MILLI),
                    });
                }
                self.tempo_bpm_milli = bpm_milli;
            }
            JournalOpKind::MarkerSet => {
                let pos = match record.payload.parse::<u64>() {
                    Ok(v) => v,
                    Err(_) => {
                        return Err(RecoverySpecError::CorruptJournalRecord {
                            sequence: record.sequence,
                            reason: "标记位置无法解析为无符号整数".to_owned(),
                        });
                    }
                };
                self.markers.insert(record.target_id.clone(), pos);
            }
            JournalOpKind::CheckpointCommit => {}
            JournalOpKind::ProjectMetadataUpdate => {
                self.metadata
                    .insert(record.target_id.clone(), record.payload.clone());
            }
        }
        Ok(())
    }

    pub fn state_digest(&self) -> u64 {
        let mut h = FNV_OFFSET_BASIS_64;
        h = hash_u32(h, self.tempo_bpm_milli);
        for (k, v) in &self.tracks {
            h = hash_str(hash_str(h, k), v);
        }
        for (k, v) in &self.clips {
            h = hash_str(hash_str(h, k), v);
        }
        for (k, v) in &self.plugins {
            h = hash_str(hash_str(h, k), v);
        }
        for id in &self.bypassed_plugins {
            h = hash_str(h, id);
        }
        for (k, v) in &self.plugin_params {
            h = hash_str(hash_str(h, k), v);
        }
        for (k, v) in &self.mixer_volumes {
            h = hash_u32(hash_str(h, k), *v as u32);
        }
        for (k, v) in &self.mixer_pans {
            h = hash_u32(hash_str(h, k), *v as u32);
        }
        for (k, v) in &self.automation_points {
            h = hash_u64(hash_str(h, k), *v as u64);
        }
        for (k, v) in &self.markers {
            h = hash_u64(hash_str(h, k), *v);
        }
        for (k, v) in &self.metadata {
            h = hash_str(hash_str(h, k), v);
        }
        h
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplayReport {
    pub checkpoint_id: String,
    pub starting_sequence: u64,
    pub ending_sequence: u64,
    pub total_inspected: usize,
    pub applied_count: usize,
    pub skipped_count: usize,
    pub truncated_at_sequence: Option<u64>,
    pub aborted_at_sequence: Option<u64>,
    pub chain_integrity_ok: bool,
    pub final_chain_hash: u64,
    pub final_state_digest: u64,
    pub skipped_records: Vec<SkippedRecordReport>,
    pub warnings: Vec<String>,
    pub dry_run: bool,
}

#[derive(Debug, Clone, Default)]
pub struct JournalReplayEngine;

impl JournalReplayEngine {
    pub fn new() -> Self {
        Self
    }

    pub fn validate_record_payload(record: &JournalRecord) -> bool {
        if record.target_id.trim().is_empty() {
            return false;
        }
        match record.op_kind {
            JournalOpKind::MixerVolumeSet | JournalOpKind::MixerPanSet => {
                record.payload.parse::<i32>().is_ok()
            }
            JournalOpKind::TempoChange => match record.payload.parse::<u32>() {
                Ok(v) => (MIN_BPM_MILLI..=MAX_BPM_MILLI).contains(&v),
                Err(_) => false,
            },
            JournalOpKind::MarkerSet => record.payload.parse::<u64>().is_ok(),
            _ => true,
        }
    }

    pub fn detect_issue(
        record: &JournalRecord,
        expected_epoch: u64,
        last_sequence: u64,
        last_timestamp_ms: u64,
        expected_prev_hash: u64,
        config: &ReplayValidationConfig,
        blocked_plugins: &BTreeSet<String>,
    ) -> Option<CorruptReason> {
        if record.sequence <= last_sequence {
            return Some(CorruptReason::SequenceRegression);
        }
        let expected_seq = last_sequence.saturating_add(1);
        if record.sequence > expected_seq {
            let gap = record.sequence.saturating_sub(expected_seq);
            if !config.allow_sequence_gaps || gap > config.max_sequence_gap {
                return Some(CorruptReason::SequenceGap);
            }
        }
        if record.checkpoint_epoch != expected_epoch {
            return Some(CorruptReason::EpochMismatch);
        }
        if !record.verify_checksum() {
            return Some(CorruptReason::ChecksumMismatch);
        }
        if config.verify_chain_hash && !record.verify_chain(expected_prev_hash) {
            return Some(CorruptReason::ChainHashBroken);
        }
        if config.enforce_monotonic_timestamp && record.timestamp_ms < last_timestamp_ms {
            return Some(CorruptReason::InvalidTimestamp);
        }
        if record.target_id.trim().is_empty() {
            return Some(CorruptReason::EmptyTarget);
        }
        if !Self::validate_record_payload(record) {
            return Some(CorruptReason::InvalidPayload);
        }
        if config.skip_blocked_plugin_ops && record.op_kind.is_plugin_op() {
            if let Some(pid) = &record.affected_plugin_id {
                if blocked_plugins.contains(pid) {
                    return Some(CorruptReason::BlockedPluginOperation);
                }
            }
        }
        None
    }

    pub fn classify_decision(
        reason: Option<CorruptReason>,
        policy: BadRecordSkipPolicy,
        total_skipped: usize,
        consecutive_skipped: usize,
    ) -> ReplaySkipDecision {
        let err_reason = match reason {
            Some(r) => r,
            None => return ReplaySkipDecision::Apply,
        };
        match policy {
            BadRecordSkipPolicy::StrictAbort => ReplaySkipDecision::Abort { reason: err_reason },
            BadRecordSkipPolicy::SkipCorruptContinue => {
                ReplaySkipDecision::Skip { reason: err_reason }
            }
            BadRecordSkipPolicy::SkipCorruptWithBudget {
                max_skipped,
                max_consecutive_skipped,
            } => {
                if total_skipped < max_skipped && consecutive_skipped < max_consecutive_skipped {
                    ReplaySkipDecision::Skip { reason: err_reason }
                } else {
                    ReplaySkipDecision::Abort { reason: err_reason }
                }
            }
            BadRecordSkipPolicy::TruncateAtFirstBad => {
                ReplaySkipDecision::Truncate { reason: err_reason }
            }
            BadRecordSkipPolicy::SkipBlockedPluginOpsOnly => {
                if err_reason == CorruptReason::BlockedPluginOperation {
                    ReplaySkipDecision::Skip { reason: err_reason }
                } else {
                    ReplaySkipDecision::Abort { reason: err_reason }
                }
            }
            BadRecordSkipPolicy::SkipCorruptAndBlocked { max_skipped } => {
                if total_skipped < max_skipped {
                    ReplaySkipDecision::Skip { reason: err_reason }
                } else {
                    ReplaySkipDecision::Truncate { reason: err_reason }
                }
            }
        }
    }

    pub fn replay_from_checkpoint(
        &self,
        anchor: &CheckpointAnchor,
        records: &[JournalRecord],
        config: &ReplayValidationConfig,
        blocked_plugins: &BTreeSet<String>,
        initial_state: ReplayStateModel,
    ) -> Result<(ReplayStateModel, ReplayReport), RecoverySpecError> {
        anchor.validate()?;
        config.validate()?;
        if records.len() > config.max_replay_records {
            return Err(RecoverySpecError::CapacityExceeded {
                kind: "操作日志回放条目".to_owned(),
                limit: config.max_replay_records,
                actual: records.len(),
            });
        }
        let mut state = initial_state;
        let mut last_seq = anchor.last_sequence;
        let mut last_ts = anchor.timestamp_ms;
        let mut current_chain_hash = anchor.chain_hash;
        let mut total_inspected = 0usize;
        let mut applied_count = 0usize;
        let mut skipped_records = Vec::new();
        let mut consecutive_skipped = 0usize;
        let mut truncated_at_sequence = None;
        let mut chain_integrity_ok = true;
        let mut warnings = Vec::new();

        for record in records {
            if let Some(stop_seq) = config.stop_at_sequence {
                if record.sequence > stop_seq {
                    break;
                }
            }
            if record.sequence <= anchor.last_sequence {
                continue;
            }
            total_inspected = total_inspected.saturating_add(1);
            let issue = Self::detect_issue(
                record,
                anchor.epoch,
                last_seq,
                last_ts,
                current_chain_hash,
                config,
                blocked_plugins,
            );
            let decision = Self::classify_decision(
                issue,
                config.skip_policy,
                skipped_records.len(),
                consecutive_skipped,
            );
            match decision {
                ReplaySkipDecision::Apply => {
                    if !config.dry_run_only {
                        state.apply_record(record)?;
                    }
                    applied_count = applied_count.saturating_add(1);
                    consecutive_skipped = 0;
                    last_seq = record.sequence;
                    last_ts = record.timestamp_ms;
                    current_chain_hash = record.record_checksum;
                }
                ReplaySkipDecision::Skip { reason } => {
                    if reason.is_data_corruption() {
                        chain_integrity_ok = false;
                    }
                    skipped_records.push(SkippedRecordReport {
                        sequence: record.sequence,
                        epoch: record.checkpoint_epoch,
                        reason,
                        detail: reason.label_zh().to_owned(),
                        raw_checksum: record.record_checksum,
                        expected_checksum: record.compute_checksum(),
                    });
                    warnings.push(format!(
                        "已跳过操作日志序号 {}：{}",
                        record.sequence,
                        reason.label_zh()
                    ));
                    consecutive_skipped = consecutive_skipped.saturating_add(1);
                    if record.sequence > last_seq {
                        last_seq = record.sequence;
                    }
                    if record.timestamp_ms > last_ts {
                        last_ts = record.timestamp_ms;
                    }
                    if reason == CorruptReason::BlockedPluginOperation {
                        current_chain_hash = record.record_checksum;
                    }
                }
                ReplaySkipDecision::Truncate { reason } => {
                    if reason.is_data_corruption() {
                        chain_integrity_ok = false;
                    }
                    truncated_at_sequence = Some(record.sequence);
                    warnings.push(format!(
                        "已在序号 {} 处截断回放：{}",
                        record.sequence,
                        reason.label_zh()
                    ));
                    break;
                }
                ReplaySkipDecision::Abort { reason } => {
                    return Err(RecoverySpecError::ReplayAborted {
                        sequence: record.sequence,
                        reason: reason.label_zh().to_owned(),
                    });
                }
            }
        }
        let final_state_digest = state.state_digest();
        let report = ReplayReport {
            checkpoint_id: anchor.checkpoint_id.clone(),
            starting_sequence: anchor.last_sequence,
            ending_sequence: last_seq,
            total_inspected,
            applied_count,
            skipped_count: skipped_records.len(),
            truncated_at_sequence,
            aborted_at_sequence: None,
            chain_integrity_ok,
            final_chain_hash: current_chain_hash,
            final_state_digest,
            skipped_records,
            warnings,
            dry_run: config.dry_run_only,
        };
        Ok((state, report))
    }

    pub fn build_recovery_journal_tail(records: &[JournalRecord], max_items: usize) -> Vec<String> {
        let start = records.len().saturating_sub(max_items);
        let mut out = Vec::new();
        for rec in &records[start..] {
            let status = if rec.verify_checksum() {
                "有效"
            } else {
                "损坏"
            };
            out.push(format!(
                "#{} [{}] {} target={} checksum={:#018x}",
                rec.sequence,
                status,
                rec.op_kind.label_zh(),
                rec.target_id,
                rec.record_checksum
            ));
        }
        out
    }

    pub fn compact_to_checkpoint(
        &self,
        new_checkpoint_id: String,
        new_epoch: u64,
        timestamp_ms: u64,
        project_revision: u64,
        state: &ReplayStateModel,
        report: &ReplayReport,
    ) -> Result<CheckpointAnchor, RecoverySpecError> {
        validate_identifier("new_checkpoint_id", &new_checkpoint_id)?;
        let chain_hash = if report.final_chain_hash == 0 {
            FNV_OFFSET_BASIS_64
        } else {
            report.final_chain_hash
        };
        Ok(CheckpointAnchor {
            checkpoint_id: new_checkpoint_id,
            epoch: new_epoch,
            last_sequence: report.ending_sequence,
            chain_hash,
            timestamp_ms,
            project_revision,
            state_digest: state.state_digest(),
            verified: true,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecoveryStatus {
    Clean,
    RecoveredWithSafeMode,
    RecoveredPartialSkipped,
    RecoveredCleanFromCheckpoint,
    RequiresManualIntervention,
}

impl RecoveryStatus {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Clean => "正常启动，无需恢复",
            Self::RecoveredWithSafeMode => "已通过安全模式屏蔽可疑插件并完成恢复",
            Self::RecoveredPartialSkipped => "已跳过损坏或受阻日志记录并完成部分恢复",
            Self::RecoveredCleanFromCheckpoint => "已从断点快照完整无损回放恢复",
            Self::RequiresManualIntervention => "需要人工介入检查崩溃与日志",
        }
    }
}

#[derive(Debug, Clone)]
pub struct RecoveryPlanRequest {
    pub manifest: CrashMinidumpManifest,
    pub safe_mode_config: SafeModeConfig,
    pub replay_config: ReplayValidationConfig,
    pub anchor: CheckpointAnchor,
    pub journal_records: Vec<JournalRecord>,
    pub plugin_instances: Vec<PluginInstanceRef>,
    pub initial_state: ReplayStateModel,
    pub now_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryExecutionPlan {
    pub status: RecoveryStatus,
    pub triage_summary: TriageSummary,
    pub safe_mode_decision: SafeModeDecision,
    pub replay_report: ReplayReport,
    pub recovered_state_digest: u64,
    pub user_advisories: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct CrashRecoveryCoordinator {
    pub vault: MinidumpVaultIndex,
    pub safe_mode: SafeModeRegistry,
    pub replay_engine: JournalReplayEngine,
}

impl CrashRecoveryCoordinator {
    pub fn new() -> Self {
        Self {
            vault: MinidumpVaultIndex::new(),
            safe_mode: SafeModeRegistry::new(),
            replay_engine: JournalReplayEngine::new(),
        }
    }

    pub fn execute_recovery_plan(
        &mut self,
        request: RecoveryPlanRequest,
    ) -> Result<RecoveryExecutionPlan, RecoverySpecError> {
        let manifest = request.manifest;
        manifest.verify_integrity()?;
        if self.vault.get(&manifest.manifest_id).is_none() {
            self.vault.register_manifest(&manifest)?;
        }
        let triage_summary = manifest.build_triage_summary();
        let _impacted = self
            .safe_mode
            .record_crash_from_manifest(&manifest, &request.safe_mode_config)?;
        let safe_mode_decision = self.safe_mode.plan_reopen(
            &request.safe_mode_config,
            manifest.environment.buffer_size_frames,
            &request.plugin_instances,
            request.now_ms,
        )?;
        let blocked_set: BTreeSet<String> =
            safe_mode_decision.blocked_plugins.keys().cloned().collect();
        let (recovered_state, replay_report) = self.replay_engine.replay_from_checkpoint(
            &request.anchor,
            &request.journal_records,
            &request.replay_config,
            &blocked_set,
            request.initial_state,
        )?;
        let mut user_advisories = Vec::new();
        user_advisories.push(triage_summary.headline_zh.clone());
        if safe_mode_decision.enter_safe_mode {
            user_advisories.push(format!(
                "重开策略：{}（缓冲 {} 帧）",
                safe_mode_decision.chosen_profile.label_zh(),
                safe_mode_decision.effective_buffer_frames
            ));
        }
        if replay_report.skipped_count > 0 {
            user_advisories.push(format!(
                "回放过程中已跳过 {} 条异常或受阻日志记录",
                replay_report.skipped_count
            ));
        }
        if let Some(trunc_seq) = replay_report.truncated_at_sequence {
            user_advisories.push(format!(
                "操作日志已在序号 {trunc_seq} 处安全截断，后续记录未应用"
            ));
        }
        let status =
            if replay_report.truncated_at_sequence.is_some() && !replay_report.chain_integrity_ok {
                RecoveryStatus::RequiresManualIntervention
            } else if replay_report.skipped_count > 0 {
                RecoveryStatus::RecoveredPartialSkipped
            } else if safe_mode_decision.enter_safe_mode {
                RecoveryStatus::RecoveredWithSafeMode
            } else if replay_report.applied_count > 0 {
                RecoveryStatus::RecoveredCleanFromCheckpoint
            } else {
                RecoveryStatus::Clean
            };
        Ok(RecoveryExecutionPlan {
            status,
            triage_summary,
            safe_mode_decision,
            replay_report,
            recovered_state_digest: recovered_state.state_digest(),
            user_advisories,
        })
    }
}

#[cfg(test)]
mod tests;

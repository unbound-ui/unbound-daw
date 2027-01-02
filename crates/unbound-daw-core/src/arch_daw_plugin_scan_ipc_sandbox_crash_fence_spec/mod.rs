use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const CHECKPOINT_SCHEMA_VERSION: u32 = 1;
const MAX_IPC_PAYLOAD_BYTES: u32 = 262_144;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum PluginFormat {
    Vst3,
    Clap,
    AudioUnit,
    Lv2,
    InternalBuiltIn,
}

impl PluginFormat {
    pub fn tag_u8(self) -> u8 {
        match self {
            Self::Vst3 => 1,
            Self::Clap => 2,
            Self::AudioUnit => 3,
            Self::Lv2 => 4,
            Self::InternalBuiltIn => 5,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Vst3 => "VST3",
            Self::Clap => "CLAP",
            Self::AudioUnit => "AudioUnit",
            Self::Lv2 => "LV2",
            Self::InternalBuiltIn => "内置插件",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum PluginArch {
    X86_64,
    Arm64,
    Universal,
}

impl PluginArch {
    pub fn tag_u8(self) -> u8 {
        match self {
            Self::X86_64 => 1,
            Self::Arm64 => 2,
            Self::Universal => 3,
        }
    }
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct PluginFingerprint {
    pub path_canonical: String,
    pub format: PluginFormat,
    pub arch: PluginArch,
    pub file_size_bytes: u64,
    pub mtime_epoch_ms: u64,
    pub content_hash_fnv64: u64,
}

impl PluginFingerprint {
    pub fn validate(&self) -> Result<(), ScanFenceError> {
        if self.path_canonical.trim().is_empty() {
            return Err(ScanFenceError::InvalidCandidate {
                plugin_id: String::new(),
                reason_zh: "插件规范路径不能为空".to_string(),
            });
        }
        if self.file_size_bytes == 0 && self.format != PluginFormat::InternalBuiltIn {
            return Err(ScanFenceError::InvalidCandidate {
                plugin_id: self.path_canonical.clone(),
                reason_zh: "外部插件二进制文件大小不能为零字节".to_string(),
            });
        }
        Ok(())
    }

    pub fn binary_changed_since(&self, previous: &Self) -> bool {
        self.path_canonical != previous.path_canonical
            || self.format != previous.format
            || self.arch != previous.arch
            || self.file_size_bytes != previous.file_size_bytes
            || self.mtime_epoch_ms != previous.mtime_epoch_ms
            || self.content_hash_fnv64 != previous.content_hash_fnv64
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PluginScanCandidate {
    pub plugin_id: String,
    pub display_name: String,
    pub fingerprint: PluginFingerprint,
    pub priority: u16,
    pub estimated_cost_ms: u64,
    pub tags: BTreeSet<String>,
}

impl PluginScanCandidate {
    pub fn validate(&self) -> Result<(), ScanFenceError> {
        if self.plugin_id.trim().is_empty() {
            return Err(ScanFenceError::InvalidCandidate {
                plugin_id: String::new(),
                reason_zh: "插件标识不能为空".to_string(),
            });
        }
        if self.display_name.trim().is_empty() {
            return Err(ScanFenceError::InvalidCandidate {
                plugin_id: self.plugin_id.clone(),
                reason_zh: "插件显示名称不能为空".to_string(),
            });
        }
        self.fingerprint.validate()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum SandboxIsolationLevel {
    StandardSubprocess,
    RestrictedToken,
    StrictNoNetworkNoWrite,
    SinglePluginDedicated,
}

impl SandboxIsolationLevel {
    pub fn tag_u8(self) -> u8 {
        match self {
            Self::StandardSubprocess => 1,
            Self::RestrictedToken => 2,
            Self::StrictNoNetworkNoWrite => 3,
            Self::SinglePluginDedicated => 4,
        }
    }

    pub fn forces_single_item_batch(self) -> bool {
        matches!(self, Self::SinglePluginDedicated)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SandboxResourceLimit {
    pub max_memory_mb: u32,
    pub max_cpu_time_ms: u64,
    pub wall_timeout_ms: u64,
    pub heartbeat_interval_ms: u64,
    pub max_missed_heartbeats: u8,
    pub max_open_fds: u32,
}

impl SandboxResourceLimit {
    pub fn validate(&self) -> Result<(), ScanFenceError> {
        if self.max_memory_mb < 64 || self.max_memory_mb > 32_768 {
            return Err(ScanFenceError::InvalidPolicy {
                reason_zh: format!(
                    "沙箱内存上限 {} MB 超出合法范围（64..=32768 MB）",
                    self.max_memory_mb
                ),
            });
        }
        if self.max_cpu_time_ms < 500 {
            return Err(ScanFenceError::InvalidPolicy {
                reason_zh: format!(
                    "沙箱 CPU 时间上限 {} ms 过小（至少 500 ms）",
                    self.max_cpu_time_ms
                ),
            });
        }
        if self.wall_timeout_ms < self.max_cpu_time_ms {
            return Err(ScanFenceError::InvalidPolicy {
                reason_zh: format!(
                    "墙钟超时 {} ms 不能小于 CPU 时间上限 {} ms",
                    self.wall_timeout_ms, self.max_cpu_time_ms
                ),
            });
        }
        if self.heartbeat_interval_ms < 100 || self.heartbeat_interval_ms > self.wall_timeout_ms {
            return Err(ScanFenceError::InvalidPolicy {
                reason_zh: format!(
                    "心跳周期 {} ms 必须介于 100 ms 与墙钟超时 {} ms 之间",
                    self.heartbeat_interval_ms, self.wall_timeout_ms
                ),
            });
        }
        if self.max_missed_heartbeats == 0 || self.max_missed_heartbeats > 20 {
            return Err(ScanFenceError::InvalidPolicy {
                reason_zh: format!(
                    "允许丢失心跳次数 {} 必须介于 1..=20 之间",
                    self.max_missed_heartbeats
                ),
            });
        }
        if self.max_open_fds < 32 {
            return Err(ScanFenceError::InvalidPolicy {
                reason_zh: format!("最大打开文件句柄数 {} 过小（至少 32）", self.max_open_fds),
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum PolicyPreset {
    BalancedDesktop,
    StrictStudioAudit,
    FastIncrementalRescan,
    LowMemorySafeMode,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ScanFencePolicy {
    pub max_concurrent_workers: u16,
    pub max_plugins_per_worker_batch: u16,
    pub max_plugins_before_recycle: u32,
    pub max_retries_per_plugin: u8,
    pub consecutive_crash_trip_threshold: u8,
    pub stable_probes_to_recover_batch: u16,
    pub quarantine_ttl_ms: u64,
    pub checkpoint_flush_interval_items: u32,
    pub checkpoint_flush_interval_ms: u64,
    pub default_isolation: SandboxIsolationLevel,
    pub retry_isolation: SandboxIsolationLevel,
    pub resource_limit: SandboxResourceLimit,
    pub enable_binary_change_reprobe: bool,
}

impl ScanFencePolicy {
    pub fn from_preset(preset: PolicyPreset) -> Self {
        match preset {
            PolicyPreset::BalancedDesktop => Self {
                max_concurrent_workers: 4,
                max_plugins_per_worker_batch: 8,
                max_plugins_before_recycle: 64,
                max_retries_per_plugin: 2,
                consecutive_crash_trip_threshold: 3,
                stable_probes_to_recover_batch: 6,
                quarantine_ttl_ms: 86_400_000 * 7,
                checkpoint_flush_interval_items: 10,
                checkpoint_flush_interval_ms: 5_000,
                default_isolation: SandboxIsolationLevel::RestrictedToken,
                retry_isolation: SandboxIsolationLevel::SinglePluginDedicated,
                resource_limit: SandboxResourceLimit {
                    max_memory_mb: 1_024,
                    max_cpu_time_ms: 10_000,
                    wall_timeout_ms: 20_000,
                    heartbeat_interval_ms: 1_000,
                    max_missed_heartbeats: 3,
                    max_open_fds: 256,
                },
                enable_binary_change_reprobe: true,
            },
            PolicyPreset::StrictStudioAudit => Self {
                max_concurrent_workers: 2,
                max_plugins_per_worker_batch: 1,
                max_plugins_before_recycle: 16,
                max_retries_per_plugin: 1,
                consecutive_crash_trip_threshold: 1,
                stable_probes_to_recover_batch: 12,
                quarantine_ttl_ms: 86_400_000 * 30,
                checkpoint_flush_interval_items: 1,
                checkpoint_flush_interval_ms: 1_000,
                default_isolation: SandboxIsolationLevel::StrictNoNetworkNoWrite,
                retry_isolation: SandboxIsolationLevel::SinglePluginDedicated,
                resource_limit: SandboxResourceLimit {
                    max_memory_mb: 768,
                    max_cpu_time_ms: 8_000,
                    wall_timeout_ms: 15_000,
                    heartbeat_interval_ms: 500,
                    max_missed_heartbeats: 3,
                    max_open_fds: 128,
                },
                enable_binary_change_reprobe: true,
            },
            PolicyPreset::FastIncrementalRescan => Self {
                max_concurrent_workers: 8,
                max_plugins_per_worker_batch: 16,
                max_plugins_before_recycle: 128,
                max_retries_per_plugin: 1,
                consecutive_crash_trip_threshold: 2,
                stable_probes_to_recover_batch: 8,
                quarantine_ttl_ms: 86_400_000 * 3,
                checkpoint_flush_interval_items: 25,
                checkpoint_flush_interval_ms: 10_000,
                default_isolation: SandboxIsolationLevel::StandardSubprocess,
                retry_isolation: SandboxIsolationLevel::SinglePluginDedicated,
                resource_limit: SandboxResourceLimit {
                    max_memory_mb: 1_536,
                    max_cpu_time_ms: 12_000,
                    wall_timeout_ms: 25_000,
                    heartbeat_interval_ms: 1_000,
                    max_missed_heartbeats: 4,
                    max_open_fds: 512,
                },
                enable_binary_change_reprobe: true,
            },
            PolicyPreset::LowMemorySafeMode => Self {
                max_concurrent_workers: 1,
                max_plugins_per_worker_batch: 2,
                max_plugins_before_recycle: 12,
                max_retries_per_plugin: 2,
                consecutive_crash_trip_threshold: 2,
                stable_probes_to_recover_batch: 4,
                quarantine_ttl_ms: 86_400_000 * 14,
                checkpoint_flush_interval_items: 4,
                checkpoint_flush_interval_ms: 3_000,
                default_isolation: SandboxIsolationLevel::RestrictedToken,
                retry_isolation: SandboxIsolationLevel::SinglePluginDedicated,
                resource_limit: SandboxResourceLimit {
                    max_memory_mb: 384,
                    max_cpu_time_ms: 8_000,
                    wall_timeout_ms: 18_000,
                    heartbeat_interval_ms: 1_000,
                    max_missed_heartbeats: 3,
                    max_open_fds: 128,
                },
                enable_binary_change_reprobe: true,
            },
        }
    }

    pub fn validate(&self) -> Result<(), ScanFenceError> {
        if self.max_concurrent_workers == 0 || self.max_concurrent_workers > 64 {
            return Err(ScanFenceError::InvalidPolicy {
                reason_zh: format!(
                    "并发沙箱工作进程数 {} 必须介于 1..=64 之间",
                    self.max_concurrent_workers
                ),
            });
        }
        if self.max_plugins_per_worker_batch == 0 || self.max_plugins_per_worker_batch > 128 {
            return Err(ScanFenceError::InvalidPolicy {
                reason_zh: format!(
                    "单批插件数量 {} 必须介于 1..=128 之间",
                    self.max_plugins_per_worker_batch
                ),
            });
        }
        if self.max_plugins_before_recycle == 0 {
            return Err(ScanFenceError::InvalidPolicy {
                reason_zh: "沙箱回收阈值不能为零".to_string(),
            });
        }
        if self.max_retries_per_plugin > 5 {
            return Err(ScanFenceError::InvalidPolicy {
                reason_zh: format!(
                    "单插件最大重试次数 {} 超出上限（最多 5 次）",
                    self.max_retries_per_plugin
                ),
            });
        }
        if self.consecutive_crash_trip_threshold == 0 {
            return Err(ScanFenceError::InvalidPolicy {
                reason_zh: "连续崩溃降级熔断阈值不能为零".to_string(),
            });
        }
        if self.stable_probes_to_recover_batch == 0 {
            return Err(ScanFenceError::InvalidPolicy {
                reason_zh: "恢复批量扫描所需的连续稳定探测次数不能为零".to_string(),
            });
        }
        if self.checkpoint_flush_interval_items == 0 || self.checkpoint_flush_interval_ms == 0 {
            return Err(ScanFenceError::InvalidPolicy {
                reason_zh: "断点刷盘条目间隔与时间间隔均不能为零".to_string(),
            });
        }
        self.resource_limit.validate()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum CrashSignal {
    Segfault,
    Abort,
    IllegalInstruction,
    FloatingPointException,
    BusError,
    StackOverflow,
    WatchdogTimeout,
    OutOfMemory,
    UnexpectedExitCode(i32),
    IpcChannelBroken,
    HeartbeatLost,
}

impl CrashSignal {
    pub fn severity(self) -> CrashSeverity {
        match self {
            Self::Segfault
            | Self::IllegalInstruction
            | Self::BusError
            | Self::StackOverflow
            | Self::FloatingPointException => CrashSeverity::Deterministic,
            Self::OutOfMemory => CrashSeverity::FatalEnvironment,
            Self::Abort
            | Self::WatchdogTimeout
            | Self::UnexpectedExitCode(_)
            | Self::IpcChannelBroken
            | Self::HeartbeatLost => CrashSeverity::Transient,
        }
    }

    pub fn tag_u8(self) -> u8 {
        match self {
            Self::Segfault => 1,
            Self::Abort => 2,
            Self::IllegalInstruction => 3,
            Self::FloatingPointException => 4,
            Self::BusError => 5,
            Self::StackOverflow => 6,
            Self::WatchdogTimeout => 7,
            Self::OutOfMemory => 8,
            Self::UnexpectedExitCode(_) => 9,
            Self::IpcChannelBroken => 10,
            Self::HeartbeatLost => 11,
        }
    }

    pub fn label_zh(self) -> String {
        match self {
            Self::Segfault => "非法内存访问崩溃（SIGSEGV）".to_string(),
            Self::Abort => "异常中止（SIGABRT）".to_string(),
            Self::IllegalInstruction => "非法指令崩溃（SIGILL）".to_string(),
            Self::FloatingPointException => "浮点运算异常（SIGFPE）".to_string(),
            Self::BusError => "总线对齐错误（SIGBUS）".to_string(),
            Self::StackOverflow => "栈溢出崩溃".to_string(),
            Self::WatchdogTimeout => "看门狗墙钟超时挂起".to_string(),
            Self::OutOfMemory => "沙箱内存超限（OOM）".to_string(),
            Self::UnexpectedExitCode(code) => format!("非预期退出码（{}）", code),
            Self::IpcChannelBroken => "IPC 管道意外断开".to_string(),
            Self::HeartbeatLost => "沙箱心跳连续丢失".to_string(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum CrashSeverity {
    Transient,
    Deterministic,
    FatalEnvironment,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum CrashDisposition {
    RetryInDedicatedSandbox,
    QuarantineImmediately,
    QuarantineAfterExhaustedRetries,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct FenceToken {
    pub session_id: u64,
    pub worker_id: u32,
    pub epoch: u64,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum IpcFrameKind {
    WorkerHello,
    ProbeBegin,
    ProbeHeartbeat,
    ProbeMetadataOk,
    ProbeSoftError,
    WorkerShuttingDown,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PluginMetadataSummary {
    pub plugin_id: String,
    pub vendor: String,
    pub version: String,
    pub audio_inputs: u16,
    pub audio_outputs: u16,
    pub has_midi_in: bool,
    pub has_gui: bool,
    pub latency_samples: u32,
    pub probe_duration_ms: u64,
}

impl PluginMetadataSummary {
    pub fn validate(&self) -> Result<(), ScanFenceError> {
        if self.plugin_id.trim().is_empty() {
            return Err(ScanFenceError::MalformedIpcFrame {
                reason_zh: "插件元数据中的插件标识不能为空".to_string(),
            });
        }
        if self.vendor.trim().is_empty() {
            return Err(ScanFenceError::MalformedIpcFrame {
                reason_zh: format!("插件 {} 的元数据缺少厂商名称", self.plugin_id),
            });
        }
        if self.version.trim().is_empty() {
            return Err(ScanFenceError::MalformedIpcFrame {
                reason_zh: format!("插件 {} 的元数据缺少版本号", self.plugin_id),
            });
        }
        Ok(())
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct IpcEnvelope {
    pub fence: FenceToken,
    pub seq_no: u64,
    pub timestamp_ms: u64,
    pub plugin_id: Option<String>,
    pub payload_bytes: u32,
    pub kind: IpcFrameKind,
    pub metadata: Option<PluginMetadataSummary>,
    pub detail_zh: String,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum PluginScanStatus {
    Pending,
    InFlight {
        worker_id: u32,
        epoch: u64,
        attempt: u8,
        started_ms: u64,
    },
    Verified,
    SoftFailed,
    Quarantined,
    SkippedCached,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ScanAttemptRecord {
    pub attempt: u8,
    pub worker_id: u32,
    pub epoch: u64,
    pub isolation: SandboxIsolationLevel,
    pub started_ms: u64,
    pub ended_ms: u64,
    pub outcome_crash: Option<CrashSignal>,
    pub note_zh: String,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct QuarantineEntry {
    pub plugin_id: String,
    pub fingerprint: PluginFingerprint,
    pub reason_signal: CrashSignal,
    pub crash_count: u8,
    pub quarantined_at_ms: u64,
    pub expires_at_ms: Option<u64>,
    pub manual_override_allowed: bool,
    pub diagnostic_summary_zh: String,
}

impl QuarantineEntry {
    pub fn is_expired(&self, now_ms: u64) -> bool {
        match self.expires_at_ms {
            Some(exp) => now_ms >= exp,
            None => false,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum SandboxWorkerState {
    Idle,
    Probing {
        active_plugin_id: String,
        remaining_batch: Vec<String>,
        started_ms: u64,
        last_heartbeat_ms: u64,
        missed_heartbeats: u8,
    },
    Recycling,
    Crashed {
        signal: CrashSignal,
        failed_plugin_id: Option<String>,
    },
    Terminated,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SandboxWorkerSlot {
    pub worker_id: u32,
    pub epoch: u64,
    pub isolation: SandboxIsolationLevel,
    pub state: SandboxWorkerState,
    pub processed_in_lifecycle: u32,
    pub last_seq_no: u64,
    pub spawned_at_ms: u64,
}

impl SandboxWorkerSlot {
    pub fn fence_token(&self, session_id: u64) -> FenceToken {
        FenceToken {
            session_id,
            worker_id: self.worker_id,
            epoch: self.epoch,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum IpcProcessOutcome {
    HelloAccepted {
        worker_id: u32,
    },
    ProbeMarkedActive {
        worker_id: u32,
        plugin_id: String,
    },
    HeartbeatRecorded {
        worker_id: u32,
        plugin_id: String,
    },
    PluginVerified {
        plugin_id: String,
        next_in_batch: Option<String>,
        worker_needs_recycle: bool,
    },
    PluginSoftFailed {
        plugin_id: String,
        next_in_batch: Option<String>,
        worker_needs_recycle: bool,
    },
    WorkerGracefullyClosed {
        worker_id: u32,
    },
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CrashFenceOutcome {
    pub worker_id: u32,
    pub fenced_epoch: u64,
    pub signal: CrashSignal,
    pub attributed_plugin_id: Option<String>,
    pub disposition: Option<CrashDisposition>,
    pub requeued_innocent_plugins: Vec<String>,
    pub degraded_single_mode_active: bool,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct WatchdogTripEvent {
    pub worker_id: u32,
    pub signal: CrashSignal,
    pub outcome: CrashFenceOutcome,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CheckpointRecord {
    pub schema_version: u32,
    pub session_id: u64,
    pub checkpoint_seq: u64,
    pub created_at_ms: u64,
    pub degraded_single_mode: bool,
    pub completed_verified: BTreeMap<String, PluginMetadataSummary>,
    pub verified_fingerprints: BTreeMap<String, PluginFingerprint>,
    pub quarantined: BTreeMap<String, QuarantineEntry>,
    pub soft_failed: BTreeMap<String, String>,
    pub retry_counts: BTreeMap<String, u8>,
    pub pending_ids: BTreeSet<String>,
    pub checksum_fnv64: u64,
}

impl CheckpointRecord {
    pub fn compute_checksum(&self) -> u64 {
        let mut h = FNV1A_OFFSET_BASIS;
        fnv_u32(&mut h, self.schema_version);
        fnv_u64(&mut h, self.session_id);
        fnv_u64(&mut h, self.checkpoint_seq);
        fnv_u64(&mut h, self.created_at_ms);
        fnv_u8(&mut h, if self.degraded_single_mode { 1 } else { 0 });

        fnv_u64(&mut h, self.completed_verified.len() as u64);
        for (k, v) in &self.completed_verified {
            fnv_str(&mut h, k);
            fnv_str(&mut h, &v.plugin_id);
            fnv_str(&mut h, &v.vendor);
            fnv_str(&mut h, &v.version);
            fnv_u16(&mut h, v.audio_inputs);
            fnv_u16(&mut h, v.audio_outputs);
            fnv_u8(&mut h, if v.has_midi_in { 1 } else { 0 });
            fnv_u8(&mut h, if v.has_gui { 1 } else { 0 });
            fnv_u32(&mut h, v.latency_samples);
            fnv_u64(&mut h, v.probe_duration_ms);
        }

        fnv_u64(&mut h, self.verified_fingerprints.len() as u64);
        for (k, fp) in &self.verified_fingerprints {
            fnv_str(&mut h, k);
            fnv_fingerprint(&mut h, fp);
        }

        fnv_u64(&mut h, self.quarantined.len() as u64);
        for (k, q) in &self.quarantined {
            fnv_str(&mut h, k);
            fnv_str(&mut h, &q.plugin_id);
            fnv_fingerprint(&mut h, &q.fingerprint);
            fnv_u8(&mut h, q.reason_signal.tag_u8());
            if let CrashSignal::UnexpectedExitCode(code) = q.reason_signal {
                fnv_u32(&mut h, code as u32);
            }
            fnv_u8(&mut h, q.crash_count);
            fnv_u64(&mut h, q.quarantined_at_ms);
            match q.expires_at_ms {
                Some(ts) => {
                    fnv_u8(&mut h, 1);
                    fnv_u64(&mut h, ts);
                }
                None => fnv_u8(&mut h, 0),
            }
            fnv_u8(&mut h, if q.manual_override_allowed { 1 } else { 0 });
            fnv_str(&mut h, &q.diagnostic_summary_zh);
        }

        fnv_u64(&mut h, self.soft_failed.len() as u64);
        for (k, msg) in &self.soft_failed {
            fnv_str(&mut h, k);
            fnv_str(&mut h, msg);
        }

        fnv_u64(&mut h, self.retry_counts.len() as u64);
        for (k, cnt) in &self.retry_counts {
            fnv_str(&mut h, k);
            fnv_u8(&mut h, *cnt);
        }

        fnv_u64(&mut h, self.pending_ids.len() as u64);
        for id in &self.pending_ids {
            fnv_str(&mut h, id);
        }

        h
    }

    pub fn verify_integrity(&self) -> Result<(), ScanFenceError> {
        if self.schema_version != CHECKPOINT_SCHEMA_VERSION {
            return Err(ScanFenceError::CheckpointSchemaMismatch {
                found: self.schema_version,
                required: CHECKPOINT_SCHEMA_VERSION,
            });
        }
        let calculated = self.compute_checksum();
        if calculated != self.checksum_fnv64 {
            return Err(ScanFenceError::CheckpointChecksumMismatch {
                stored: self.checksum_fnv64,
                calculated,
            });
        }
        Ok(())
    }

    pub fn plan_resume(
        &self,
        current_candidates: &[PluginScanCandidate],
        now_ms: u64,
        policy: &ScanFencePolicy,
    ) -> Result<ResumePlan, ScanFenceError> {
        self.verify_integrity()?;
        policy.validate()?;

        let mut seen_ids = BTreeSet::new();
        let mut reuse_verified = BTreeSet::new();
        let mut reprobe_changed = BTreeSet::new();
        let mut respect_quarantine = BTreeSet::new();
        let mut reprobe_expired_quarantine = BTreeSet::new();
        let mut resume_pending = BTreeSet::new();
        let mut newly_discovered = BTreeSet::new();

        for cand in current_candidates {
            cand.validate()?;
            if !seen_ids.insert(cand.plugin_id.clone()) {
                return Err(ScanFenceError::DuplicateCandidate {
                    plugin_id: cand.plugin_id.clone(),
                });
            }

            if let Some(q_entry) = self.quarantined.get(&cand.plugin_id) {
                if policy.enable_binary_change_reprobe
                    && cand.fingerprint.binary_changed_since(&q_entry.fingerprint)
                {
                    reprobe_changed.insert(cand.plugin_id.clone());
                } else if q_entry.is_expired(now_ms) {
                    reprobe_expired_quarantine.insert(cand.plugin_id.clone());
                } else {
                    respect_quarantine.insert(cand.plugin_id.clone());
                }
                continue;
            }

            if self.completed_verified.contains_key(&cand.plugin_id) {
                let changed = match self.verified_fingerprints.get(&cand.plugin_id) {
                    Some(prev_fp) => cand.fingerprint.binary_changed_since(prev_fp),
                    None => true,
                };
                if changed {
                    reprobe_changed.insert(cand.plugin_id.clone());
                } else {
                    reuse_verified.insert(cand.plugin_id.clone());
                }
                continue;
            }

            if self.pending_ids.contains(&cand.plugin_id)
                || self.soft_failed.contains_key(&cand.plugin_id)
            {
                resume_pending.insert(cand.plugin_id.clone());
            } else {
                newly_discovered.insert(cand.plugin_id.clone());
            }
        }

        let mut removed_from_disk = BTreeSet::new();
        for id in self.completed_verified.keys() {
            if !seen_ids.contains(id) {
                removed_from_disk.insert(id.clone());
            }
        }
        for id in self.quarantined.keys() {
            if !seen_ids.contains(id) {
                removed_from_disk.insert(id.clone());
            }
        }
        for id in &self.pending_ids {
            if !seen_ids.contains(id) {
                removed_from_disk.insert(id.clone());
            }
        }

        Ok(ResumePlan {
            checkpoint_seq: self.checkpoint_seq,
            reuse_verified,
            reprobe_changed,
            respect_quarantine,
            reprobe_expired_quarantine,
            resume_pending,
            newly_discovered,
            removed_from_disk,
        })
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ResumePlan {
    pub checkpoint_seq: u64,
    pub reuse_verified: BTreeSet<String>,
    pub reprobe_changed: BTreeSet<String>,
    pub respect_quarantine: BTreeSet<String>,
    pub reprobe_expired_quarantine: BTreeSet<String>,
    pub resume_pending: BTreeSet<String>,
    pub newly_discovered: BTreeSet<String>,
    pub removed_from_disk: BTreeSet<String>,
}

impl ResumePlan {
    pub fn total_to_scan(&self) -> usize {
        self.reprobe_changed.len()
            + self.reprobe_expired_quarantine.len()
            + self.resume_pending.len()
            + self.newly_discovered.len()
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ScanSessionAuditReport {
    pub session_id: u64,
    pub total_candidates: usize,
    pub verified_count: usize,
    pub skipped_cached_count: usize,
    pub pending_count: usize,
    pub in_flight_count: usize,
    pub soft_failed_count: usize,
    pub quarantined_count: usize,
    pub active_workers: usize,
    pub total_crash_events: u64,
    pub innocent_requeued_total: u64,
    pub watchdog_trip_total: u64,
    pub stale_fence_rejected_total: u64,
    pub degraded_single_mode: bool,
    pub checkpoint_seq: u64,
    pub health_score_bps: u16,
    pub summary_zh: String,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ScanFenceError {
    InvalidPolicy {
        reason_zh: String,
    },
    InvalidCandidate {
        plugin_id: String,
        reason_zh: String,
    },
    DuplicateCandidate {
        plugin_id: String,
    },
    WorkerLimitReached {
        max_workers: u16,
    },
    WorkerNotFound {
        worker_id: u32,
    },
    InvalidWorkerState {
        worker_id: u32,
        reason_zh: String,
    },
    PluginNotFound {
        plugin_id: String,
    },
    StaleFenceToken {
        worker_id: u32,
        received_epoch: u64,
        active_epoch: u64,
    },
    SessionMismatch {
        received_session: u64,
        active_session: u64,
    },
    IpcSequenceRegression {
        worker_id: u32,
        received_seq: u64,
        last_seq: u64,
    },
    MalformedIpcFrame {
        reason_zh: String,
    },
    QuarantineOverrideDenied {
        plugin_id: String,
        reason_zh: String,
    },
    CheckpointSchemaMismatch {
        found: u32,
        required: u32,
    },
    CheckpointChecksumMismatch {
        stored: u64,
        calculated: u64,
    },
}

impl ScanFenceError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidPolicy { reason_zh } => format!("沙箱扫描策略配置无效：{}", reason_zh),
            Self::InvalidCandidate {
                plugin_id,
                reason_zh,
            } => {
                if plugin_id.is_empty() {
                    format!("插件候选描述无效：{}", reason_zh)
                } else {
                    format!("插件 {} 候选描述无效：{}", plugin_id, reason_zh)
                }
            }
            Self::DuplicateCandidate { plugin_id } => {
                format!("检测到重复的插件扫描候选标识：{}", plugin_id)
            }
            Self::WorkerLimitReached { max_workers } => {
                format!("并发沙箱工作进程数已达上限（{}）", max_workers)
            }
            Self::WorkerNotFound { worker_id } => {
                format!("未找到编号为 {} 的沙箱工作进程", worker_id)
            }
            Self::InvalidWorkerState {
                worker_id,
                reason_zh,
            } => format!("沙箱工作进程 {} 状态非法：{}", worker_id, reason_zh),
            Self::PluginNotFound { plugin_id } => format!("未找到插件记录：{}", plugin_id),
            Self::StaleFenceToken {
                worker_id,
                received_epoch,
                active_epoch,
            } => format!(
                "拦截到工作进程 {} 的过期围栏令牌（收到代际 {}，当前有效代际 {}）",
                worker_id, received_epoch, active_epoch
            ),
            Self::SessionMismatch {
                received_session,
                active_session,
            } => format!(
                "IPC 会话编号不匹配（收到 {}，当前会话 {}）",
                received_session, active_session
            ),
            Self::IpcSequenceRegression {
                worker_id,
                received_seq,
                last_seq,
            } => format!(
                "工作进程 {} 的 IPC 帧序号回退或重复（收到 {}，上次 {}）",
                worker_id, received_seq, last_seq
            ),
            Self::MalformedIpcFrame { reason_zh } => format!("IPC 协议帧格式非法：{}", reason_zh),
            Self::QuarantineOverrideDenied {
                plugin_id,
                reason_zh,
            } => format!("拒绝解除插件 {} 的隔离状态：{}", plugin_id, reason_zh),
            Self::CheckpointSchemaMismatch { found, required } => format!(
                "断点续扫记录版本不兼容（读取版本 {}，要求版本 {}）",
                found, required
            ),
            Self::CheckpointChecksumMismatch { stored, calculated } => format!(
                "断点续扫校验和不匹配，记录可能已损坏或被篡改（存储值 {:#018x}，计算值 {:#018x}）",
                stored, calculated
            ),
        }
    }
}

impl fmt::Display for ScanFenceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for ScanFenceError {}

#[derive(Clone, Debug)]
pub struct PluginScanFenceCoordinator {
    session_id: u64,
    policy: ScanFencePolicy,
    candidates: BTreeMap<String, PluginScanCandidate>,
    statuses: BTreeMap<String, PluginScanStatus>,
    verified_metadata: BTreeMap<String, PluginMetadataSummary>,
    soft_failures: BTreeMap<String, String>,
    quarantined: BTreeMap<String, QuarantineEntry>,
    retry_counts: BTreeMap<String, u8>,
    dedicated_only_plugins: BTreeSet<String>,
    attempt_history: BTreeMap<String, Vec<ScanAttemptRecord>>,
    workers: BTreeMap<u32, SandboxWorkerSlot>,
    next_worker_id: u32,
    next_epoch: u64,
    consecutive_crashes: u8,
    stable_probes_since_degrade: u16,
    degraded_single_mode: bool,
    total_crash_events: u64,
    innocent_requeued_total: u64,
    watchdog_trip_total: u64,
    stale_fence_rejected_total: u64,
    checkpoint_seq: u64,
    items_since_checkpoint: u32,
    last_checkpoint_ms: u64,
}

impl PluginScanFenceCoordinator {
    pub fn new(
        session_id: u64,
        policy: ScanFencePolicy,
        now_ms: u64,
    ) -> Result<Self, ScanFenceError> {
        policy.validate()?;
        Ok(Self {
            session_id,
            policy,
            candidates: BTreeMap::new(),
            statuses: BTreeMap::new(),
            verified_metadata: BTreeMap::new(),
            soft_failures: BTreeMap::new(),
            quarantined: BTreeMap::new(),
            retry_counts: BTreeMap::new(),
            dedicated_only_plugins: BTreeSet::new(),
            attempt_history: BTreeMap::new(),
            workers: BTreeMap::new(),
            next_worker_id: 1,
            next_epoch: 1,
            consecutive_crashes: 0,
            stable_probes_since_degrade: 0,
            degraded_single_mode: false,
            total_crash_events: 0,
            innocent_requeued_total: 0,
            watchdog_trip_total: 0,
            stale_fence_rejected_total: 0,
            checkpoint_seq: 0,
            items_since_checkpoint: 0,
            last_checkpoint_ms: now_ms,
        })
    }

    pub fn policy(&self) -> &ScanFencePolicy {
        &self.policy
    }

    pub fn session_id(&self) -> u64 {
        self.session_id
    }

    pub fn is_degraded_single_mode(&self) -> bool {
        self.degraded_single_mode
    }

    pub fn plugin_status(&self, plugin_id: &str) -> Option<&PluginScanStatus> {
        self.statuses.get(plugin_id)
    }

    pub fn quarantine_entry(&self, plugin_id: &str) -> Option<&QuarantineEntry> {
        self.quarantined.get(plugin_id)
    }

    pub fn verified_metadata(&self, plugin_id: &str) -> Option<&PluginMetadataSummary> {
        self.verified_metadata.get(plugin_id)
    }

    pub fn attempt_history(&self, plugin_id: &str) -> &[ScanAttemptRecord] {
        match self.attempt_history.get(plugin_id) {
            Some(list) => list.as_slice(),
            None => &[],
        }
    }

    pub fn worker_slot(&self, worker_id: u32) -> Option<&SandboxWorkerSlot> {
        self.workers.get(&worker_id)
    }

    pub fn should_flush_checkpoint(&self, now_ms: u64) -> bool {
        if self.items_since_checkpoint >= self.policy.checkpoint_flush_interval_items {
            return true;
        }
        if self.items_since_checkpoint > 0
            && now_ms.saturating_sub(self.last_checkpoint_ms)
                >= self.policy.checkpoint_flush_interval_ms
        {
            return true;
        }
        false
    }

    pub fn register_candidates(
        &mut self,
        candidates: Vec<PluginScanCandidate>,
    ) -> Result<usize, ScanFenceError> {
        let mut batch_ids = BTreeSet::new();
        for cand in &candidates {
            cand.validate()?;
            if self.candidates.contains_key(&cand.plugin_id)
                || !batch_ids.insert(cand.plugin_id.clone())
            {
                return Err(ScanFenceError::DuplicateCandidate {
                    plugin_id: cand.plugin_id.clone(),
                });
            }
        }
        let count = candidates.len();
        for cand in candidates {
            let id = cand.plugin_id.clone();
            self.candidates.insert(id.clone(), cand);
            self.statuses.insert(id, PluginScanStatus::Pending);
        }
        Ok(count)
    }

    pub fn resume_from_checkpoint(
        &mut self,
        checkpoint: &CheckpointRecord,
        current_candidates: Vec<PluginScanCandidate>,
        now_ms: u64,
    ) -> Result<ResumePlan, ScanFenceError> {
        let plan = checkpoint.plan_resume(&current_candidates, now_ms, &self.policy)?;

        self.candidates.clear();
        self.statuses.clear();
        self.verified_metadata.clear();
        self.soft_failures.clear();
        self.quarantined.clear();
        self.retry_counts.clear();
        self.dedicated_only_plugins.clear();
        self.degraded_single_mode = checkpoint.degraded_single_mode;
        self.checkpoint_seq = checkpoint.checkpoint_seq;
        self.last_checkpoint_ms = now_ms;
        self.items_since_checkpoint = 0;

        for cand in current_candidates {
            let id = cand.plugin_id.clone();
            self.candidates.insert(id.clone(), cand);

            if plan.reuse_verified.contains(&id) {
                if let Some(meta) = checkpoint.completed_verified.get(&id) {
                    self.verified_metadata.insert(id.clone(), meta.clone());
                }
                self.statuses.insert(id, PluginScanStatus::SkippedCached);
            } else if plan.respect_quarantine.contains(&id) {
                if let Some(q) = checkpoint.quarantined.get(&id) {
                    self.quarantined.insert(id.clone(), q.clone());
                }
                self.statuses.insert(id, PluginScanStatus::Quarantined);
            } else if plan.reprobe_expired_quarantine.contains(&id) {
                self.dedicated_only_plugins.insert(id.clone());
                self.statuses.insert(id, PluginScanStatus::Pending);
            } else if plan.reprobe_changed.contains(&id) {
                self.statuses.insert(id, PluginScanStatus::Pending);
            } else if plan.resume_pending.contains(&id) {
                if let Some(&cnt) = checkpoint.retry_counts.get(&id) {
                    self.retry_counts.insert(id.clone(), cnt);
                    if cnt > 0 {
                        self.dedicated_only_plugins.insert(id.clone());
                    }
                }
                self.statuses.insert(id, PluginScanStatus::Pending);
            } else {
                self.statuses.insert(id, PluginScanStatus::Pending);
            }
        }

        Ok(plan)
    }

    pub fn spawn_worker(
        &mut self,
        isolation: Option<SandboxIsolationLevel>,
        now_ms: u64,
    ) -> Result<FenceToken, ScanFenceError> {
        let active_count = self
            .workers
            .values()
            .filter(|w| {
                matches!(
                    w.state,
                    SandboxWorkerState::Idle | SandboxWorkerState::Probing { .. }
                )
            })
            .count();
        if active_count >= self.policy.max_concurrent_workers as usize {
            return Err(ScanFenceError::WorkerLimitReached {
                max_workers: self.policy.max_concurrent_workers,
            });
        }

        let worker_id = self.next_worker_id;
        self.next_worker_id = self.next_worker_id.saturating_add(1);
        let epoch = self.next_epoch;
        self.next_epoch = self.next_epoch.saturating_add(1);
        let chosen_iso = match isolation {
            Some(iso) => iso,
            None => {
                if self.degraded_single_mode {
                    self.policy.retry_isolation
                } else {
                    self.policy.default_isolation
                }
            }
        };

        let slot = SandboxWorkerSlot {
            worker_id,
            epoch,
            isolation: chosen_iso,
            state: SandboxWorkerState::Idle,
            processed_in_lifecycle: 0,
            last_seq_no: 0,
            spawned_at_ms: now_ms,
        };
        let token = slot.fence_token(self.session_id);
        self.workers.insert(worker_id, slot);
        Ok(token)
    }

    pub fn recycle_worker(
        &mut self,
        worker_id: u32,
        new_isolation: Option<SandboxIsolationLevel>,
        now_ms: u64,
    ) -> Result<FenceToken, ScanFenceError> {
        let slot = self
            .workers
            .get_mut(&worker_id)
            .ok_or(ScanFenceError::WorkerNotFound { worker_id })?;
        match slot.state {
            SandboxWorkerState::Idle
            | SandboxWorkerState::Recycling
            | SandboxWorkerState::Crashed { .. } => {}
            SandboxWorkerState::Probing { .. } => {
                return Err(ScanFenceError::InvalidWorkerState {
                    worker_id,
                    reason_zh: "工作进程仍在探测插件，必须先完成或崩溃围栏隔离后才能回收"
                        .to_string(),
                });
            }
            SandboxWorkerState::Terminated => {
                return Err(ScanFenceError::InvalidWorkerState {
                    worker_id,
                    reason_zh: "已永久终止的工作进程无法回收复用".to_string(),
                });
            }
        }
        let epoch = self.next_epoch;
        self.next_epoch = self.next_epoch.saturating_add(1);
        slot.epoch = epoch;
        if let Some(iso) = new_isolation {
            slot.isolation = iso;
        }
        slot.state = SandboxWorkerState::Idle;
        slot.processed_in_lifecycle = 0;
        slot.last_seq_no = 0;
        slot.spawned_at_ms = now_ms;
        Ok(slot.fence_token(self.session_id))
    }

    pub fn dispatch_next_batch(
        &mut self,
        worker_id: u32,
        now_ms: u64,
    ) -> Result<Vec<String>, ScanFenceError> {
        let (worker_iso, worker_epoch, processed) = {
            let slot = self
                .workers
                .get(&worker_id)
                .ok_or(ScanFenceError::WorkerNotFound { worker_id })?;
            if slot.state != SandboxWorkerState::Idle {
                return Err(ScanFenceError::InvalidWorkerState {
                    worker_id,
                    reason_zh: "只有空闲状态的工作进程才能分派新批次".to_string(),
                });
            }
            (slot.isolation, slot.epoch, slot.processed_in_lifecycle)
        };

        if processed >= self.policy.max_plugins_before_recycle {
            if let Some(slot) = self.workers.get_mut(&worker_id) {
                slot.state = SandboxWorkerState::Recycling;
            }
            return Err(ScanFenceError::InvalidWorkerState {
                worker_id,
                reason_zh: "工作进程已达到生命周期扫描上限，需要先回收重启".to_string(),
            });
        }

        let mut pending_ordered: Vec<(u16, String)> = Vec::new();
        for (id, st) in &self.statuses {
            if *st == PluginScanStatus::Pending {
                let prio = match self.candidates.get(id) {
                    Some(c) => c.priority,
                    None => u16::MAX,
                };
                pending_ordered.push((prio, id.clone()));
            }
        }
        pending_ordered.sort();

        if pending_ordered.is_empty() {
            return Ok(Vec::new());
        }

        let first_dedicated = pending_ordered
            .iter()
            .find(|(_, id)| self.dedicated_only_plugins.contains(id))
            .map(|(_, id)| id.clone());

        let batch: Vec<String> = if worker_iso.forces_single_item_batch() {
            if let Some(ded_id) = first_dedicated {
                vec![ded_id]
            } else {
                vec![pending_ordered[0].1.clone()]
            }
        } else if self.degraded_single_mode {
            let normal_first = pending_ordered
                .iter()
                .find(|(_, id)| !self.dedicated_only_plugins.contains(id))
                .map(|(_, id)| id.clone());
            match normal_first {
                Some(id) => vec![id],
                None => return Ok(Vec::new()),
            }
        } else {
            let remaining_budget = self
                .policy
                .max_plugins_before_recycle
                .saturating_sub(processed) as usize;
            let limit = (self.policy.max_plugins_per_worker_batch as usize).min(remaining_budget);
            pending_ordered
                .into_iter()
                .filter(|(_, id)| !self.dedicated_only_plugins.contains(id))
                .take(limit)
                .map(|(_, id)| id)
                .collect()
        };

        if batch.is_empty() {
            return Ok(Vec::new());
        }

        let active_plugin_id = batch[0].clone();
        let remaining_batch = batch[1..].to_vec();

        for id in &batch {
            let attempt = self
                .retry_counts
                .get(id)
                .copied()
                .map_or(0, |v| v)
                .saturating_add(1);
            self.statuses.insert(
                id.clone(),
                PluginScanStatus::InFlight {
                    worker_id,
                    epoch: worker_epoch,
                    attempt,
                    started_ms: now_ms,
                },
            );
        }

        if let Some(slot) = self.workers.get_mut(&worker_id) {
            slot.state = SandboxWorkerState::Probing {
                active_plugin_id,
                remaining_batch,
                started_ms: now_ms,
                last_heartbeat_ms: now_ms,
                missed_heartbeats: 0,
            };
        }

        Ok(batch)
    }

    pub fn ingest_ipc_envelope(
        &mut self,
        envelope: IpcEnvelope,
    ) -> Result<IpcProcessOutcome, ScanFenceError> {
        if envelope.fence.session_id != self.session_id {
            return Err(ScanFenceError::SessionMismatch {
                received_session: envelope.fence.session_id,
                active_session: self.session_id,
            });
        }
        if envelope.payload_bytes > MAX_IPC_PAYLOAD_BYTES {
            return Err(ScanFenceError::MalformedIpcFrame {
                reason_zh: format!(
                    "IPC 载荷大小 {} 字节超出上限 {} 字节",
                    envelope.payload_bytes, MAX_IPC_PAYLOAD_BYTES
                ),
            });
        }

        let worker_id = envelope.fence.worker_id;
        let (active_epoch, last_seq) = {
            let slot = self
                .workers
                .get(&worker_id)
                .ok_or(ScanFenceError::WorkerNotFound { worker_id })?;
            (slot.epoch, slot.last_seq_no)
        };

        if envelope.fence.epoch != active_epoch {
            self.stale_fence_rejected_total = self.stale_fence_rejected_total.saturating_add(1);
            return Err(ScanFenceError::StaleFenceToken {
                worker_id,
                received_epoch: envelope.fence.epoch,
                active_epoch,
            });
        }
        if envelope.seq_no <= last_seq {
            return Err(ScanFenceError::IpcSequenceRegression {
                worker_id,
                received_seq: envelope.seq_no,
                last_seq,
            });
        }

        if let Some(slot) = self.workers.get_mut(&worker_id) {
            slot.last_seq_no = envelope.seq_no;
        }

        match envelope.kind {
            IpcFrameKind::WorkerHello => Ok(IpcProcessOutcome::HelloAccepted { worker_id }),
            IpcFrameKind::ProbeBegin => {
                let plugin_id =
                    envelope
                        .plugin_id
                        .ok_or_else(|| ScanFenceError::MalformedIpcFrame {
                            reason_zh: "开始探测帧缺少插件标识".to_string(),
                        })?;
                let slot = self
                    .workers
                    .get_mut(&worker_id)
                    .ok_or(ScanFenceError::WorkerNotFound { worker_id })?;
                match &mut slot.state {
                    SandboxWorkerState::Probing {
                        active_plugin_id,
                        started_ms,
                        last_heartbeat_ms,
                        missed_heartbeats,
                        ..
                    } => {
                        if *active_plugin_id != plugin_id {
                            return Err(ScanFenceError::MalformedIpcFrame {
                                reason_zh: format!(
                                    "工作进程 {} 上报的开始探测插件 {} 与当前分派插件 {} 不一致",
                                    worker_id, plugin_id, active_plugin_id
                                ),
                            });
                        }
                        *started_ms = envelope.timestamp_ms;
                        *last_heartbeat_ms = envelope.timestamp_ms;
                        *missed_heartbeats = 0;
                    }
                    _ => {
                        return Err(ScanFenceError::InvalidWorkerState {
                            worker_id,
                            reason_zh: "工作进程当前未处于探测状态，无法处理开始探测帧".to_string(),
                        });
                    }
                }
                Ok(IpcProcessOutcome::ProbeMarkedActive {
                    worker_id,
                    plugin_id,
                })
            }
            IpcFrameKind::ProbeHeartbeat => {
                let slot = self
                    .workers
                    .get_mut(&worker_id)
                    .ok_or(ScanFenceError::WorkerNotFound { worker_id })?;
                match &mut slot.state {
                    SandboxWorkerState::Probing {
                        active_plugin_id,
                        last_heartbeat_ms,
                        missed_heartbeats,
                        ..
                    } => {
                        *last_heartbeat_ms = envelope.timestamp_ms;
                        *missed_heartbeats = 0;
                        Ok(IpcProcessOutcome::HeartbeatRecorded {
                            worker_id,
                            plugin_id: active_plugin_id.clone(),
                        })
                    }
                    _ => Err(ScanFenceError::InvalidWorkerState {
                        worker_id,
                        reason_zh: "工作进程当前未处于探测状态，无法接收探测心跳".to_string(),
                    }),
                }
            }
            IpcFrameKind::ProbeMetadataOk => {
                let meta = envelope
                    .metadata
                    .ok_or_else(|| ScanFenceError::MalformedIpcFrame {
                        reason_zh: "探测成功帧缺少插件元数据负载".to_string(),
                    })?;
                meta.validate()?;
                let plugin_id = meta.plugin_id.clone();

                let (worker_iso, worker_epoch, started_ms, next_in_batch, worker_needs_recycle) =
                    self.complete_active_probe_on_worker(
                        worker_id,
                        &plugin_id,
                        envelope.timestamp_ms,
                    )?;

                let attempt = self
                    .retry_counts
                    .get(&plugin_id)
                    .copied()
                    .map_or(0, |v| v)
                    .saturating_add(1);
                self.record_attempt(
                    &plugin_id,
                    ScanAttemptRecord {
                        attempt,
                        worker_id,
                        epoch: worker_epoch,
                        isolation: worker_iso,
                        started_ms,
                        ended_ms: envelope.timestamp_ms,
                        outcome_crash: None,
                        note_zh: "探测通过并提取元数据".to_string(),
                    },
                );

                self.verified_metadata.insert(plugin_id.clone(), meta);
                self.statuses
                    .insert(plugin_id.clone(), PluginScanStatus::Verified);
                self.dedicated_only_plugins.remove(&plugin_id);
                self.items_since_checkpoint = self.items_since_checkpoint.saturating_add(1);

                self.consecutive_crashes = 0;
                if self.degraded_single_mode {
                    self.stable_probes_since_degrade =
                        self.stable_probes_since_degrade.saturating_add(1);
                    if self.stable_probes_since_degrade
                        >= self.policy.stable_probes_to_recover_batch
                    {
                        self.degraded_single_mode = false;
                        self.stable_probes_since_degrade = 0;
                    }
                }

                Ok(IpcProcessOutcome::PluginVerified {
                    plugin_id,
                    next_in_batch,
                    worker_needs_recycle,
                })
            }
            IpcFrameKind::ProbeSoftError => {
                let plugin_id =
                    envelope
                        .plugin_id
                        .ok_or_else(|| ScanFenceError::MalformedIpcFrame {
                            reason_zh: "软错误帧缺少插件标识".to_string(),
                        })?;
                let reason = if envelope.detail_zh.trim().is_empty() {
                    "插件返回非崩溃类加载失败".to_string()
                } else {
                    envelope.detail_zh
                };

                let (worker_iso, worker_epoch, started_ms, next_in_batch, worker_needs_recycle) =
                    self.complete_active_probe_on_worker(
                        worker_id,
                        &plugin_id,
                        envelope.timestamp_ms,
                    )?;

                let attempt = self
                    .retry_counts
                    .get(&plugin_id)
                    .copied()
                    .map_or(0, |v| v)
                    .saturating_add(1);
                self.record_attempt(
                    &plugin_id,
                    ScanAttemptRecord {
                        attempt,
                        worker_id,
                        epoch: worker_epoch,
                        isolation: worker_iso,
                        started_ms,
                        ended_ms: envelope.timestamp_ms,
                        outcome_crash: None,
                        note_zh: reason.clone(),
                    },
                );

                self.soft_failures.insert(plugin_id.clone(), reason);
                self.statuses
                    .insert(plugin_id.clone(), PluginScanStatus::SoftFailed);
                self.dedicated_only_plugins.remove(&plugin_id);
                self.items_since_checkpoint = self.items_since_checkpoint.saturating_add(1);

                Ok(IpcProcessOutcome::PluginSoftFailed {
                    plugin_id,
                    next_in_batch,
                    worker_needs_recycle,
                })
            }
            IpcFrameKind::WorkerShuttingDown => {
                let slot = self
                    .workers
                    .get_mut(&worker_id)
                    .ok_or(ScanFenceError::WorkerNotFound { worker_id })?;
                slot.state = SandboxWorkerState::Terminated;
                Ok(IpcProcessOutcome::WorkerGracefullyClosed { worker_id })
            }
        }
    }

    pub fn report_worker_crash(
        &mut self,
        worker_id: u32,
        signal: CrashSignal,
        now_ms: u64,
    ) -> Result<CrashFenceOutcome, ScanFenceError> {
        let (fenced_epoch, worker_iso, active_opt, remaining_batch, started_ms) = {
            let slot = self
                .workers
                .get_mut(&worker_id)
                .ok_or(ScanFenceError::WorkerNotFound { worker_id })?;
            let fenced_epoch = slot.epoch;
            let worker_iso = slot.isolation;
            let (active_opt, remaining_batch, started_ms) = match &slot.state {
                SandboxWorkerState::Probing {
                    active_plugin_id,
                    remaining_batch,
                    started_ms,
                    ..
                } => (
                    Some(active_plugin_id.clone()),
                    remaining_batch.clone(),
                    *started_ms,
                ),
                SandboxWorkerState::Idle | SandboxWorkerState::Recycling => {
                    (None, Vec::new(), now_ms)
                }
                SandboxWorkerState::Crashed { .. } | SandboxWorkerState::Terminated => {
                    return Err(ScanFenceError::InvalidWorkerState {
                        worker_id,
                        reason_zh: "工作进程已经处于崩溃或终止状态，不能重复上报崩溃".to_string(),
                    });
                }
            };
            slot.state = SandboxWorkerState::Crashed {
                signal,
                failed_plugin_id: active_opt.clone(),
            };
            slot.epoch = self.next_epoch;
            self.next_epoch = self.next_epoch.saturating_add(1);
            (
                fenced_epoch,
                worker_iso,
                active_opt,
                remaining_batch,
                started_ms,
            )
        };

        self.total_crash_events = self.total_crash_events.saturating_add(1);
        self.consecutive_crashes = self.consecutive_crashes.saturating_add(1);
        self.stable_probes_since_degrade = 0;
        if self.consecutive_crashes >= self.policy.consecutive_crash_trip_threshold {
            self.degraded_single_mode = true;
        }

        let mut requeued_innocent_plugins = Vec::new();
        for innocent_id in remaining_batch {
            self.statuses
                .insert(innocent_id.clone(), PluginScanStatus::Pending);
            requeued_innocent_plugins.push(innocent_id);
            self.innocent_requeued_total = self.innocent_requeued_total.saturating_add(1);
        }

        let disposition = if let Some(ref plugin_id) = active_opt {
            let prev_retries = self.retry_counts.get(plugin_id).copied().map_or(0, |v| v);
            let new_crash_count = prev_retries.saturating_add(1);
            self.retry_counts.insert(plugin_id.clone(), new_crash_count);

            self.record_attempt(
                plugin_id,
                ScanAttemptRecord {
                    attempt: new_crash_count,
                    worker_id,
                    epoch: fenced_epoch,
                    isolation: worker_iso,
                    started_ms,
                    ended_ms: now_ms,
                    outcome_crash: Some(signal),
                    note_zh: signal.label_zh(),
                },
            );

            let disp = match signal.severity() {
                CrashSeverity::Deterministic => {
                    if worker_iso.forces_single_item_batch()
                        || new_crash_count > self.policy.max_retries_per_plugin
                    {
                        CrashDisposition::QuarantineImmediately
                    } else {
                        CrashDisposition::RetryInDedicatedSandbox
                    }
                }
                CrashSeverity::FatalEnvironment | CrashSeverity::Transient => {
                    if new_crash_count > self.policy.max_retries_per_plugin {
                        CrashDisposition::QuarantineAfterExhaustedRetries
                    } else {
                        CrashDisposition::RetryInDedicatedSandbox
                    }
                }
            };

            match disp {
                CrashDisposition::RetryInDedicatedSandbox => {
                    self.dedicated_only_plugins.insert(plugin_id.clone());
                    self.statuses
                        .insert(plugin_id.clone(), PluginScanStatus::Pending);
                }
                CrashDisposition::QuarantineImmediately
                | CrashDisposition::QuarantineAfterExhaustedRetries => {
                    let fp = match self.candidates.get(plugin_id) {
                        Some(c) => c.fingerprint.clone(),
                        None => PluginFingerprint {
                            path_canonical: plugin_id.clone(),
                            format: PluginFormat::Vst3,
                            arch: PluginArch::X86_64,
                            file_size_bytes: 1,
                            mtime_epoch_ms: 0,
                            content_hash_fnv64: 0,
                        },
                    };
                    let expires_at_ms = if self.policy.quarantine_ttl_ms > 0 {
                        Some(now_ms.saturating_add(self.policy.quarantine_ttl_ms))
                    } else {
                        None
                    };
                    let entry = QuarantineEntry {
                        plugin_id: plugin_id.clone(),
                        fingerprint: fp,
                        reason_signal: signal,
                        crash_count: new_crash_count,
                        quarantined_at_ms: now_ms,
                        expires_at_ms,
                        manual_override_allowed: true,
                        diagnostic_summary_zh: format!(
                            "沙箱隔离触发：{}（累计崩溃 {} 次）",
                            signal.label_zh(),
                            new_crash_count
                        ),
                    };
                    self.quarantined.insert(plugin_id.clone(), entry);
                    self.dedicated_only_plugins.remove(plugin_id);
                    self.statuses
                        .insert(plugin_id.clone(), PluginScanStatus::Quarantined);
                    self.items_since_checkpoint = self.items_since_checkpoint.saturating_add(1);
                }
            }
            Some(disp)
        } else {
            None
        };

        Ok(CrashFenceOutcome {
            worker_id,
            fenced_epoch,
            signal,
            attributed_plugin_id: active_opt,
            disposition,
            requeued_innocent_plugins,
            degraded_single_mode_active: self.degraded_single_mode,
        })
    }

    pub fn tick_watchdogs(&mut self, now_ms: u64) -> Vec<WatchdogTripEvent> {
        let mut to_trip: Vec<(u32, CrashSignal)> = Vec::new();

        for (worker_id, slot) in &mut self.workers {
            if let SandboxWorkerState::Probing {
                started_ms,
                last_heartbeat_ms,
                missed_heartbeats,
                ..
            } = &mut slot.state
            {
                let wall_elapsed = now_ms.saturating_sub(*started_ms);
                if wall_elapsed >= self.policy.resource_limit.wall_timeout_ms {
                    to_trip.push((*worker_id, CrashSignal::WatchdogTimeout));
                    continue;
                }
                let hb_elapsed = now_ms.saturating_sub(*last_heartbeat_ms);
                let missed =
                    (hb_elapsed / self.policy.resource_limit.heartbeat_interval_ms).min(255) as u8;
                *missed_heartbeats = missed;
                if missed >= self.policy.resource_limit.max_missed_heartbeats {
                    to_trip.push((*worker_id, CrashSignal::HeartbeatLost));
                }
            }
        }

        let mut events = Vec::new();
        for (worker_id, signal) in to_trip {
            if let Ok(outcome) = self.report_worker_crash(worker_id, signal, now_ms) {
                self.watchdog_trip_total = self.watchdog_trip_total.saturating_add(1);
                events.push(WatchdogTripEvent {
                    worker_id,
                    signal,
                    outcome,
                });
            }
        }
        events
    }

    pub fn release_quarantine_override(&mut self, plugin_id: &str) -> Result<(), ScanFenceError> {
        let entry =
            self.quarantined
                .get(plugin_id)
                .ok_or_else(|| ScanFenceError::PluginNotFound {
                    plugin_id: plugin_id.to_string(),
                })?;
        if !entry.manual_override_allowed {
            return Err(ScanFenceError::QuarantineOverrideDenied {
                plugin_id: plugin_id.to_string(),
                reason_zh: "该插件已被策略锁定，禁止手动解除隔离".to_string(),
            });
        }
        self.quarantined.remove(plugin_id);
        self.retry_counts.insert(plugin_id.to_string(), 0);
        self.dedicated_only_plugins.insert(plugin_id.to_string());
        self.statuses
            .insert(plugin_id.to_string(), PluginScanStatus::Pending);
        Ok(())
    }

    pub fn build_checkpoint(&mut self, now_ms: u64) -> CheckpointRecord {
        self.checkpoint_seq = self.checkpoint_seq.saturating_add(1);
        self.last_checkpoint_ms = now_ms;
        self.items_since_checkpoint = 0;

        let mut verified_fingerprints = BTreeMap::new();
        for id in self.verified_metadata.keys() {
            if let Some(cand) = self.candidates.get(id) {
                verified_fingerprints.insert(id.clone(), cand.fingerprint.clone());
            }
        }

        let mut pending_ids = BTreeSet::new();
        for (id, st) in &self.statuses {
            if matches!(
                st,
                PluginScanStatus::Pending | PluginScanStatus::InFlight { .. }
            ) {
                pending_ids.insert(id.clone());
            }
        }

        let mut record = CheckpointRecord {
            schema_version: CHECKPOINT_SCHEMA_VERSION,
            session_id: self.session_id,
            checkpoint_seq: self.checkpoint_seq,
            created_at_ms: now_ms,
            degraded_single_mode: self.degraded_single_mode,
            completed_verified: self.verified_metadata.clone(),
            verified_fingerprints,
            quarantined: self.quarantined.clone(),
            soft_failed: self.soft_failures.clone(),
            retry_counts: self.retry_counts.clone(),
            pending_ids,
            checksum_fnv64: 0,
        };
        record.checksum_fnv64 = record.compute_checksum();
        record
    }

    pub fn audit_report(&self) -> ScanSessionAuditReport {
        let mut verified_count = 0usize;
        let mut skipped_cached_count = 0usize;
        let mut pending_count = 0usize;
        let mut in_flight_count = 0usize;
        let mut soft_failed_count = 0usize;
        let mut quarantined_count = 0usize;

        for st in self.statuses.values() {
            match st {
                PluginScanStatus::Verified => verified_count += 1,
                PluginScanStatus::SkippedCached => skipped_cached_count += 1,
                PluginScanStatus::Pending => pending_count += 1,
                PluginScanStatus::InFlight { .. } => in_flight_count += 1,
                PluginScanStatus::SoftFailed => soft_failed_count += 1,
                PluginScanStatus::Quarantined => quarantined_count += 1,
            }
        }

        let active_workers = self
            .workers
            .values()
            .filter(|w| {
                matches!(
                    w.state,
                    SandboxWorkerState::Idle | SandboxWorkerState::Probing { .. }
                )
            })
            .count();

        let total_candidates = self.candidates.len();
        let healthy_done = verified_count.saturating_add(skipped_cached_count);
        let completed_all = healthy_done
            .saturating_add(soft_failed_count)
            .saturating_add(quarantined_count);

        let health_score_bps = if completed_all == 0 {
            10_000u16
        } else {
            let base = ((healthy_done as u64) * 10_000) / (completed_all as u64);
            let penalty = (self.total_crash_events.min(20)) * 150;
            base.saturating_sub(penalty).min(10_000) as u16
        };

        let summary_zh = format!(
            "会话 {} 共 {} 个插件：通过 {}、缓存跳过 {}、待扫 {}、探测中 {}、软失败 {}、已隔离 {}；累计崩溃 {} 次，无辜重排 {} 次，看门狗熔断 {} 次",
            self.session_id,
            total_candidates,
            verified_count,
            skipped_cached_count,
            pending_count,
            in_flight_count,
            soft_failed_count,
            quarantined_count,
            self.total_crash_events,
            self.innocent_requeued_total,
            self.watchdog_trip_total
        );

        ScanSessionAuditReport {
            session_id: self.session_id,
            total_candidates,
            verified_count,
            skipped_cached_count,
            pending_count,
            in_flight_count,
            soft_failed_count,
            quarantined_count,
            active_workers,
            total_crash_events: self.total_crash_events,
            innocent_requeued_total: self.innocent_requeued_total,
            watchdog_trip_total: self.watchdog_trip_total,
            stale_fence_rejected_total: self.stale_fence_rejected_total,
            degraded_single_mode: self.degraded_single_mode,
            checkpoint_seq: self.checkpoint_seq,
            health_score_bps,
            summary_zh,
        }
    }

    fn complete_active_probe_on_worker(
        &mut self,
        worker_id: u32,
        plugin_id: &str,
        now_ms: u64,
    ) -> Result<(SandboxIsolationLevel, u64, u64, Option<String>, bool), ScanFenceError> {
        let slot = self
            .workers
            .get_mut(&worker_id)
            .ok_or(ScanFenceError::WorkerNotFound { worker_id })?;

        let (started_ms, next_plugin) = match &mut slot.state {
            SandboxWorkerState::Probing {
                active_plugin_id,
                remaining_batch,
                started_ms,
                last_heartbeat_ms,
                missed_heartbeats,
            } => {
                if active_plugin_id != plugin_id {
                    return Err(ScanFenceError::MalformedIpcFrame {
                        reason_zh: format!(
                            "工作进程 {} 完成的插件 {} 与当前活跃插件 {} 不匹配",
                            worker_id, plugin_id, active_plugin_id
                        ),
                    });
                }
                let prev_start = *started_ms;
                if remaining_batch.is_empty() {
                    (prev_start, None)
                } else {
                    let next = remaining_batch.remove(0);
                    *active_plugin_id = next.clone();
                    *started_ms = now_ms;
                    *last_heartbeat_ms = now_ms;
                    *missed_heartbeats = 0;
                    (prev_start, Some(next))
                }
            }
            _ => {
                return Err(ScanFenceError::InvalidWorkerState {
                    worker_id,
                    reason_zh: "工作进程当前未处于探测状态，无法提交探测结果".to_string(),
                });
            }
        };

        slot.processed_in_lifecycle = slot.processed_in_lifecycle.saturating_add(1);
        let needs_recycle = slot.processed_in_lifecycle >= self.policy.max_plugins_before_recycle;
        let iso = slot.isolation;
        let epoch = slot.epoch;

        if next_plugin.is_none() {
            slot.state = if needs_recycle {
                SandboxWorkerState::Recycling
            } else {
                SandboxWorkerState::Idle
            };
        }

        Ok((iso, epoch, started_ms, next_plugin, needs_recycle))
    }

    fn record_attempt(&mut self, plugin_id: &str, record: ScanAttemptRecord) {
        self.attempt_history
            .entry(plugin_id.to_string())
            .or_default()
            .push(record);
    }
}

fn fnv_u8(h: &mut u64, b: u8) {
    *h ^= b as u64;
    *h = h.wrapping_mul(FNV1A_PRIME);
}

fn fnv_u16(h: &mut u64, v: u16) {
    for b in v.to_le_bytes() {
        fnv_u8(h, b);
    }
}

fn fnv_u32(h: &mut u64, v: u32) {
    for b in v.to_le_bytes() {
        fnv_u8(h, b);
    }
}

fn fnv_u64(h: &mut u64, v: u64) {
    for b in v.to_le_bytes() {
        fnv_u8(h, b);
    }
}

fn fnv_str(h: &mut u64, s: &str) {
    fnv_u64(h, s.len() as u64);
    for b in s.as_bytes() {
        fnv_u8(h, *b);
    }
}

fn fnv_fingerprint(h: &mut u64, fp: &PluginFingerprint) {
    fnv_str(h, &fp.path_canonical);
    fnv_u8(h, fp.format.tag_u8());
    fnv_u8(h, fp.arch.tag_u8());
    fnv_u64(h, fp.file_size_bytes);
    fnv_u64(h, fp.mtime_epoch_ms);
    fnv_u64(h, fp.content_hash_fnv64);
}

#[cfg(test)]
mod tests;

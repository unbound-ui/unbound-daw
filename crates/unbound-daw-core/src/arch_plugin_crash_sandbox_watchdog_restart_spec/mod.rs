use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SandboxError {
    InvalidConfig(String),
    DuplicatePluginInstance(String),
    PluginInstanceNotFound(String),
    PoolNotFound(String),
    PoolCapacityExceeded {
        pool_id: String,
        limit: usize,
    },
    MemoryQuotaExceeded {
        plugin_id: String,
        requested_mb: u32,
        available_mb: u32,
    },
    NonMonotonicTimestamp {
        previous_ms: u64,
        current_ms: u64,
    },
    InvalidSnapshot(String),
    SnapshotNotFound {
        plugin_id: String,
        version: u64,
    },
    CircuitOpen {
        plugin_id: String,
        cooldown_until_ms: u64,
    },
    InvalidStateTransition {
        plugin_id: String,
        from: String,
        to: String,
    },
    UnsafeAudioRecovery(String),
}

impl fmt::Display for SandboxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(msg) => write!(f, "沙箱配置参数无效：{}", msg),
            Self::DuplicatePluginInstance(id) => write!(f, "插件实例已注册，禁止重复登记：{}", id),
            Self::PluginInstanceNotFound(id) => write!(f, "未找到指定插件实例：{}", id),
            Self::PoolNotFound(id) => write!(f, "未找到指定沙箱进程池：{}", id),
            Self::PoolCapacityExceeded { pool_id, limit } => {
                write!(f, "沙箱进程池 {} 已达容量上限 {}", pool_id, limit)
            }
            Self::MemoryQuotaExceeded {
                plugin_id,
                requested_mb,
                available_mb,
            } => write!(
                f,
                "插件 {} 申请内存 {} MB 超出剩余沙箱预算 {} MB",
                plugin_id, requested_mb, available_mb
            ),
            Self::NonMonotonicTimestamp {
                previous_ms,
                current_ms,
            } => write!(
                f,
                "时间戳未单调递增：上次为 {} 毫秒，当前为 {} 毫秒",
                previous_ms, current_ms
            ),
            Self::InvalidSnapshot(msg) => write!(f, "参数快照校验失败：{}", msg),
            Self::SnapshotNotFound { plugin_id, version } => {
                write!(f, "未找到插件 {} 的第 {} 版参数快照", plugin_id, version)
            }
            Self::CircuitOpen {
                plugin_id,
                cooldown_until_ms,
            } => write!(
                f,
                "插件 {} 正处于熔断冷却期，截止时间戳 {} 毫秒",
                plugin_id, cooldown_until_ms
            ),
            Self::InvalidStateTransition {
                plugin_id,
                from,
                to,
            } => {
                write!(
                    f,
                    "插件 {} 状态迁移非法：不能从 {} 迁移至 {}",
                    plugin_id, from, to
                )
            }
            Self::UnsafeAudioRecovery(msg) => {
                write!(f, "音频旁通防爆音恢复校验未通过：{}", msg)
            }
        }
    }
}

impl std::error::Error for SandboxError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PluginRiskTier {
    BuiltinTrusted,
    VerifiedThirdParty,
    HighRiskExperimental,
    LegacyBridged,
}

impl PluginRiskTier {
    pub fn chinese_label(self) -> &'static str {
        match self {
            Self::BuiltinTrusted => "内置受信插件",
            Self::VerifiedThirdParty => "已认证第三方插件",
            Self::HighRiskExperimental => "高风险实验性插件",
            Self::LegacyBridged => "旧版桥接插件",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum IsolationStrategy {
    TrustedInProcess,
    SharedVendorPool,
    SharedRiskTierPool,
    DedicatedProcess,
}

impl IsolationStrategy {
    pub fn chinese_label(self) -> &'static str {
        match self {
            Self::TrustedInProcess => "进程内受信直连",
            Self::SharedVendorPool => "按厂商共享进程池",
            Self::SharedRiskTierPool => "按风险等级共享进程池",
            Self::DedicatedProcess => "独占沙箱进程",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SandboxPoolConfig {
    pub max_processes: usize,
    pub max_instances_per_shared_pool: usize,
    pub default_memory_quota_mb: u32,
    pub total_memory_budget_mb: u32,
    pub shm_ring_buffer_frames: u32,
    pub auto_escalate_to_dedicated_on_crash: bool,
    pub allow_in_process_for_builtin: bool,
}

impl SandboxPoolConfig {
    pub fn validate(&self) -> Result<(), SandboxError> {
        if self.max_processes == 0 {
            return Err(SandboxError::InvalidConfig(
                "最大沙箱进程数必须大于零".to_string(),
            ));
        }
        if self.max_instances_per_shared_pool == 0 {
            return Err(SandboxError::InvalidConfig(
                "共享进程池单池最大实例数必须大于零".to_string(),
            ));
        }
        if self.default_memory_quota_mb == 0 {
            return Err(SandboxError::InvalidConfig(
                "默认单插件内存配额必须大于零".to_string(),
            ));
        }
        if self.total_memory_budget_mb < self.default_memory_quota_mb {
            return Err(SandboxError::InvalidConfig(
                "沙箱总内存预算不能低于默认单插件配额".to_string(),
            ));
        }
        if self.shm_ring_buffer_frames < 64 {
            return Err(SandboxError::InvalidConfig(
                "共享内存环形缓冲区帧数不得少于 64 帧".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatchdogConfig {
    pub heartbeat_interval_ms: u64,
    pub soft_timeout_ms: u64,
    pub hard_timeout_ms: u64,
    pub max_consecutive_misses: u32,
    pub audio_deadline_budget_us: u32,
    pub max_consecutive_overruns: u32,
}

impl WatchdogConfig {
    pub fn validate(&self) -> Result<(), SandboxError> {
        if self.heartbeat_interval_ms == 0 {
            return Err(SandboxError::InvalidConfig(
                "心跳检测周期必须大于零毫秒".to_string(),
            ));
        }
        if self.soft_timeout_ms < self.heartbeat_interval_ms {
            return Err(SandboxError::InvalidConfig(
                "软超时阈值不得小于心跳检测周期".to_string(),
            ));
        }
        if self.hard_timeout_ms <= self.soft_timeout_ms {
            return Err(SandboxError::InvalidConfig(
                "硬超时阈值必须严格大于软超时阈值".to_string(),
            ));
        }
        if self.max_consecutive_misses == 0 {
            return Err(SandboxError::InvalidConfig(
                "最大连续心跳丢失次数必须大于零".to_string(),
            ));
        }
        if self.audio_deadline_budget_us == 0 {
            return Err(SandboxError::InvalidConfig(
                "音频回调截止时间预算必须大于零微秒".to_string(),
            ));
        }
        if self.max_consecutive_overruns == 0 {
            return Err(SandboxError::InvalidConfig(
                "最大连续音频超限次数必须大于零".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestartCircuitConfig {
    pub initial_backoff_ms: u64,
    pub backoff_multiplier_x100: u32,
    pub max_backoff_ms: u64,
    pub jitter_percent: u8,
    pub sliding_window_ms: u64,
    pub max_restarts_in_window: u32,
    pub circuit_cooldown_ms: u64,
    pub half_open_probe_successes_required: u32,
    pub max_total_crashes_before_quarantine: u32,
}

impl RestartCircuitConfig {
    pub fn validate(&self) -> Result<(), SandboxError> {
        if self.initial_backoff_ms == 0 {
            return Err(SandboxError::InvalidConfig(
                "初始退避时长必须大于零毫秒".to_string(),
            ));
        }
        if self.backoff_multiplier_x100 < 100 {
            return Err(SandboxError::InvalidConfig(
                "指数退避倍率不得小于 100（即 1.0 倍）".to_string(),
            ));
        }
        if self.max_backoff_ms < self.initial_backoff_ms {
            return Err(SandboxError::InvalidConfig(
                "最大退避上限不得小于初始退避时长".to_string(),
            ));
        }
        if self.jitter_percent > 25 {
            return Err(SandboxError::InvalidConfig(
                "确定性抖动比例不得超过百分之二十五".to_string(),
            ));
        }
        if self.sliding_window_ms == 0 {
            return Err(SandboxError::InvalidConfig(
                "重启计数滑动窗口时长必须大于零毫秒".to_string(),
            ));
        }
        if self.max_restarts_in_window == 0 {
            return Err(SandboxError::InvalidConfig(
                "窗口内允许的最大重启次数必须大于零".to_string(),
            ));
        }
        if self.circuit_cooldown_ms == 0 {
            return Err(SandboxError::InvalidConfig(
                "熔断冷却时长必须大于零毫秒".to_string(),
            ));
        }
        if self.half_open_probe_successes_required == 0 {
            return Err(SandboxError::InvalidConfig(
                "半开探测所需连续健康心跳次数必须大于零".to_string(),
            ));
        }
        if self.max_total_crashes_before_quarantine < self.max_restarts_in_window {
            return Err(SandboxError::InvalidConfig(
                "永久隔离崩溃阈值不得小于单窗口最大重启次数".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotRecoveryConfig {
    pub max_retained_snapshots: usize,
    pub fade_out_frames: u32,
    pub silent_hold_frames: u32,
    pub fade_in_frames: u32,
    pub sample_rate_hz: u32,
    pub max_dc_offset_milli: u32,
    pub max_peak_dbfs_x10: i32,
    pub rollback_on_repeat_crash: bool,
}

impl SnapshotRecoveryConfig {
    pub fn validate(&self) -> Result<(), SandboxError> {
        if self.max_retained_snapshots == 0 {
            return Err(SandboxError::InvalidConfig(
                "参数快照最大保留份数必须大于零".to_string(),
            ));
        }
        if self.fade_out_frames < 32 || self.fade_in_frames < 32 {
            return Err(SandboxError::InvalidConfig(
                "防爆音淡出与淡入过渡帧数均不得少于 32 帧".to_string(),
            ));
        }
        if self.sample_rate_hz < 8000 {
            return Err(SandboxError::InvalidConfig(
                "采样率不得低于 8000 赫兹".to_string(),
            ));
        }
        if self.max_dc_offset_milli == 0 || self.max_dc_offset_milli > 100 {
            return Err(SandboxError::InvalidConfig(
                "直流偏移容忍上限必须在 1 至 100 千分比之间".to_string(),
            ));
        }
        if self.max_peak_dbfs_x10 > 0 || self.max_peak_dbfs_x10 < -600 {
            return Err(SandboxError::InvalidConfig(
                "峰值限幅阈值必须在 -60.0 至 0.0 dBFS 之间".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SandboxSupervisorConfig {
    pub pool: SandboxPoolConfig,
    pub watchdog: WatchdogConfig,
    pub circuit: RestartCircuitConfig,
    pub recovery: SnapshotRecoveryConfig,
}

impl SandboxSupervisorConfig {
    pub fn recommended_default() -> Self {
        Self {
            pool: SandboxPoolConfig {
                max_processes: 16,
                max_instances_per_shared_pool: 4,
                default_memory_quota_mb: 256,
                total_memory_budget_mb: 4096,
                shm_ring_buffer_frames: 512,
                auto_escalate_to_dedicated_on_crash: true,
                allow_in_process_for_builtin: true,
            },
            watchdog: WatchdogConfig {
                heartbeat_interval_ms: 100,
                soft_timeout_ms: 250,
                hard_timeout_ms: 600,
                max_consecutive_misses: 3,
                audio_deadline_budget_us: 4500,
                max_consecutive_overruns: 4,
            },
            circuit: RestartCircuitConfig {
                initial_backoff_ms: 200,
                backoff_multiplier_x100: 200,
                max_backoff_ms: 5000,
                jitter_percent: 10,
                sliding_window_ms: 60_000,
                max_restarts_in_window: 3,
                circuit_cooldown_ms: 15_000,
                half_open_probe_successes_required: 2,
                max_total_crashes_before_quarantine: 6,
            },
            recovery: SnapshotRecoveryConfig {
                max_retained_snapshots: 4,
                fade_out_frames: 128,
                silent_hold_frames: 64,
                fade_in_frames: 128,
                sample_rate_hz: 48_000,
                max_dc_offset_milli: 5,
                max_peak_dbfs_x10: -3,
                rollback_on_repeat_crash: true,
            },
        }
    }

    pub fn validate(&self) -> Result<(), SandboxError> {
        self.pool.validate()?;
        self.watchdog.validate()?;
        self.circuit.validate()?;
        self.recovery.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SandboxPoolState {
    pub pool_id: String,
    pub strategy: IsolationStrategy,
    pub vendor_key: Option<String>,
    pub risk_tier: PluginRiskTier,
    pub member_plugin_ids: BTreeSet<String>,
    pub allocated_memory_mb: u32,
    pub memory_limit_mb: u32,
    pub process_pid: u32,
    pub crash_count: u32,
    pub active: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FaultCategory {
    HeartbeatTimeout,
    AudioDeadlineOverrun,
    ProcessCrashSignal(i32),
    OutOfMemory,
    SnapshotRestoreFailure,
}

impl FaultCategory {
    pub fn chinese_label(&self) -> String {
        match self {
            Self::HeartbeatTimeout => "心跳硬超时".to_string(),
            Self::AudioDeadlineOverrun => "音频回调连续超限".to_string(),
            Self::ProcessCrashSignal(sig) => format!("进程异常信号终止({})", sig),
            Self::OutOfMemory => "沙箱内存超限终止".to_string(),
            Self::SnapshotRestoreFailure => "参数快照恢复失败".to_string(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeartbeatSample {
    pub timestamp_ms: u64,
    pub roundtrip_latency_us: u32,
    pub audio_callback_us: u32,
    pub rss_memory_mb: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WatchdogVerdict {
    Healthy,
    SoftWarning {
        elapsed_ms: u64,
        consecutive_misses: u32,
    },
    FaultDetected {
        category: FaultCategory,
        detail: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CircuitState {
    Closed,
    HalfOpen { remaining_probes: u32 },
    Open { cooldown_until_ms: u64 },
    Quarantined,
}

impl CircuitState {
    pub fn chinese_label(self) -> &'static str {
        match self {
            Self::Closed => "闭合正常",
            Self::HalfOpen { .. } => "半开探测",
            Self::Open { .. } => "熔断断开",
            Self::Quarantined => "永久隔离",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RestartDecision {
    ScheduleRestart {
        attempt: u32,
        delay_ms: u64,
        execute_at_ms: u64,
        escalate_to_dedicated: bool,
        target_snapshot_version: Option<u64>,
    },
    TripCircuitOpen {
        cooldown_until_ms: u64,
        reason: String,
    },
    PermanentQuarantine {
        reason: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParameterSnapshot {
    pub version: u64,
    pub captured_at_ms: u64,
    pub parameters_scaled: BTreeMap<u32, i64>,
    pub preset_tag: String,
    pub checksum: u64,
    pub verified_stable: bool,
    pub tainted: bool,
}

impl ParameterSnapshot {
    pub fn compute_checksum(
        version: u64,
        preset_tag: &str,
        parameters_scaled: &BTreeMap<u32, i64>,
    ) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        for byte in version.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
        for byte in preset_tag.as_bytes() {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
        for (param_id, scaled_val) in parameters_scaled {
            for byte in param_id.to_le_bytes() {
                hash ^= u64::from(byte);
                hash = hash.wrapping_mul(FNV_PRIME);
            }
            for byte in scaled_val.to_le_bytes() {
                hash ^= u64::from(byte);
                hash = hash.wrapping_mul(FNV_PRIME);
            }
        }
        hash
    }

    pub fn verify_integrity(&self) -> bool {
        self.checksum
            == Self::compute_checksum(self.version, &self.preset_tag, &self.parameters_scaled)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioBypassPhase {
    ActiveProcessing,
    FadingOut { remaining_frames: u32 },
    HardBypassSilent { remaining_hold_frames: u32 },
    RestoringState { snapshot_version: Option<u64> },
    FadingIn { remaining_frames: u32 },
    PermanentBypassQuarantined,
}

impl AudioBypassPhase {
    pub fn chinese_label(self) -> &'static str {
        match self {
            Self::ActiveProcessing => "正常音频处理",
            Self::FadingOut { .. } => "防爆音淡出中",
            Self::HardBypassSilent { .. } => "静默硬旁通中",
            Self::RestoringState { .. } => "参数快照回放中",
            Self::FadingIn { .. } => "防爆音淡入恢复中",
            Self::PermanentBypassQuarantined => "永久旁通隔离",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioRecoveryProbe {
    pub dc_offset_milli: u32,
    pub peak_dbfs_x10: i32,
    pub contains_non_finite: bool,
    pub actual_fade_out_frames: u32,
    pub actual_fade_in_frames: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginLifecycleState {
    Running,
    DegradedWarning,
    RestartPending { execute_at_ms: u64, attempt: u32 },
    RecoveringAudio,
    CircuitOpenPaused,
    QuarantinedBypassed,
}

impl PluginLifecycleState {
    pub fn chinese_label(self) -> &'static str {
        match self {
            Self::Running => "正常运行",
            Self::DegradedWarning => "降级告警",
            Self::RestartPending { .. } => "等待退避重启",
            Self::RecoveringAudio => "音频淡入恢复中",
            Self::CircuitOpenPaused => "熔断暂停旁通",
            Self::QuarantinedBypassed => "永久隔离旁通",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginRegistration {
    pub plugin_id: String,
    pub display_name: String,
    pub vendor_id: String,
    pub risk_tier: PluginRiskTier,
    pub requested_memory_mb: u32,
    pub preferred_strategy: Option<IsolationStrategy>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuditEventKind {
    Registered,
    HeartbeatWarning,
    FaultTriggered,
    PoolEscalated,
    SnapshotCaptured,
    SnapshotRollback,
    RestartScheduled,
    RestartCompleted,
    CircuitTripped,
    CircuitRecovered,
    Quarantined,
    ManualReset,
    AudioBypassVerified,
}

impl AuditEventKind {
    pub fn chinese_label(self) -> &'static str {
        match self {
            Self::Registered => "插件注册",
            Self::HeartbeatWarning => "心跳告警",
            Self::FaultTriggered => "故障触发",
            Self::PoolEscalated => "隔离升级",
            Self::SnapshotCaptured => "快照捕获",
            Self::SnapshotRollback => "快照回退",
            Self::RestartScheduled => "退避排程",
            Self::RestartCompleted => "重启执行",
            Self::CircuitTripped => "熔断触发",
            Self::CircuitRecovered => "熔断闭合",
            Self::Quarantined => "永久隔离",
            Self::ManualReset => "人工复位",
            Self::AudioBypassVerified => "防爆音验收",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditEvent {
    pub seq: u64,
    pub timestamp_ms: u64,
    pub plugin_id: String,
    pub kind: AuditEventKind,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginSandboxRecord {
    pub plugin_id: String,
    pub display_name: String,
    pub vendor_id: String,
    pub risk_tier: PluginRiskTier,
    pub pool_id: String,
    pub isolation_strategy: IsolationStrategy,
    pub memory_quota_mb: u32,
    pub lifecycle: PluginLifecycleState,
    pub circuit: CircuitState,
    pub audio_phase: AudioBypassPhase,
    pub last_heartbeat_ms: u64,
    pub consecutive_misses: u32,
    pub consecutive_overruns: u32,
    pub heartbeat_count: u64,
    pub latency_samples_us: Vec<u32>,
    pub recent_restart_timestamps_ms: Vec<u64>,
    pub total_crash_count: u32,
    pub successful_restarts: u32,
    pub snapshot_restore_attempts: u32,
    pub snapshot_restore_successes: u32,
    pub clickless_verifications: u32,
    pub active_snapshot_version: Option<u64>,
    pub next_snapshot_version: u64,
    pub snapshots: BTreeMap<u64, ParameterSnapshot>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginHealthSummary {
    pub plugin_id: String,
    pub display_name: String,
    pub pool_id: String,
    pub isolation_strategy: IsolationStrategy,
    pub lifecycle: PluginLifecycleState,
    pub circuit: CircuitState,
    pub audio_phase: AudioBypassPhase,
    pub total_crash_count: u32,
    pub successful_restarts: u32,
    pub avg_latency_us: u32,
    pub p95_latency_us: u32,
    pub max_latency_us: u32,
    pub active_snapshot_version: Option<u64>,
    pub retained_snapshot_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PoolUtilizationSummary {
    pub pool_id: String,
    pub strategy: IsolationStrategy,
    pub member_count: usize,
    pub allocated_memory_mb: u32,
    pub memory_limit_mb: u32,
    pub crash_count: u32,
    pub active: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverallRiskLevel {
    Nominal,
    Elevated,
    Critical,
}

impl OverallRiskLevel {
    pub fn chinese_label(self) -> &'static str {
        match self {
            Self::Nominal => "健康平稳",
            Self::Elevated => "风险升高",
            Self::Critical => "严重告警",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SandboxAuditReport {
    pub generated_at_ms: u64,
    pub overall_risk: OverallRiskLevel,
    pub total_plugins: usize,
    pub running_plugins: usize,
    pub degraded_or_restarting_plugins: usize,
    pub circuit_open_plugins: usize,
    pub quarantined_plugins: usize,
    pub active_process_count: usize,
    pub total_allocated_memory_mb: u32,
    pub total_memory_budget_mb: u32,
    pub total_crashes: u32,
    pub total_restarts: u32,
    pub snapshot_restore_success_rate_bps: u32,
    pub clickless_compliance_bps: u32,
    pub pools: Vec<PoolUtilizationSummary>,
    pub plugins: Vec<PluginHealthSummary>,
    pub recommendations: Vec<String>,
    pub events: Vec<AuditEvent>,
}

impl SandboxAuditReport {
    pub fn format_chinese_summary(&self) -> String {
        let mut lines = Vec::new();
        lines.push(format!(
            "沙箱看门狗审计报告（时间戳 {} 毫秒，总体风险：{}）",
            self.generated_at_ms,
            self.overall_risk.chinese_label()
        ));
        lines.push(format!(
            "实例概览：总数 {}，正常 {}，告警或重启中 {}，熔断暂停 {}，永久隔离 {}",
            self.total_plugins,
            self.running_plugins,
            self.degraded_or_restarting_plugins,
            self.circuit_open_plugins,
            self.quarantined_plugins
        ));
        lines.push(format!(
            "进程池与内存：活跃进程 {}，已分配内存 {} / {} MB，累计崩溃 {} 次，成功重启 {} 次",
            self.active_process_count,
            self.total_allocated_memory_mb,
            self.total_memory_budget_mb,
            self.total_crashes,
            self.total_restarts
        ));
        lines.push(format!(
            "恢复指标：参数快照恢复成功率 {}.{:02}%，防爆音过渡合规度 {}.{:02}%",
            self.snapshot_restore_success_rate_bps / 100,
            self.snapshot_restore_success_rate_bps % 100,
            self.clickless_compliance_bps / 100,
            self.clickless_compliance_bps % 100
        ));
        if !self.recommendations.is_empty() {
            lines.push("治理建议：".to_string());
            for (idx, item) in self.recommendations.iter().enumerate() {
                lines.push(format!("{}. {}", idx + 1, item));
            }
        }
        lines.join("\n")
    }
}

#[derive(Debug, Clone)]
pub struct PluginSandboxSupervisor {
    config: SandboxSupervisorConfig,
    pools: BTreeMap<String, SandboxPoolState>,
    plugins: BTreeMap<String, PluginSandboxRecord>,
    events: Vec<AuditEvent>,
    next_event_seq: u64,
    next_pid: u32,
    last_clock_ms: u64,
}

impl PluginSandboxSupervisor {
    pub fn new(config: SandboxSupervisorConfig) -> Result<Self, SandboxError> {
        config.validate()?;
        Ok(Self {
            config,
            pools: BTreeMap::new(),
            plugins: BTreeMap::new(),
            events: Vec::new(),
            next_event_seq: 1,
            next_pid: 10_000,
            last_clock_ms: 0,
        })
    }

    pub fn config(&self) -> &SandboxSupervisorConfig {
        &self.config
    }

    pub fn pool(&self, pool_id: &str) -> Option<&SandboxPoolState> {
        self.pools.get(pool_id)
    }

    pub fn plugin(&self, plugin_id: &str) -> Option<&PluginSandboxRecord> {
        self.plugins.get(plugin_id)
    }

    pub fn audit_events(&self) -> &[AuditEvent] {
        &self.events
    }

    pub fn register_plugin(
        &mut self,
        reg: PluginRegistration,
        now_ms: u64,
    ) -> Result<String, SandboxError> {
        self.advance_clock(now_ms)?;
        if reg.plugin_id.trim().is_empty() {
            return Err(SandboxError::InvalidConfig("插件标识不能为空".to_string()));
        }
        if reg.display_name.trim().is_empty() {
            return Err(SandboxError::InvalidConfig("插件名称不能为空".to_string()));
        }
        if reg.vendor_id.trim().is_empty() {
            return Err(SandboxError::InvalidConfig(
                "插件厂商标识不能为空".to_string(),
            ));
        }
        if self.plugins.contains_key(&reg.plugin_id) {
            return Err(SandboxError::DuplicatePluginInstance(reg.plugin_id));
        }

        let quota_mb = if reg.requested_memory_mb == 0 {
            self.config.pool.default_memory_quota_mb
        } else {
            reg.requested_memory_mb
        };

        let allocated_total = self.total_allocated_memory_mb();
        let available_mb = self
            .config
            .pool
            .total_memory_budget_mb
            .saturating_sub(allocated_total);
        if quota_mb > available_mb {
            return Err(SandboxError::MemoryQuotaExceeded {
                plugin_id: reg.plugin_id,
                requested_mb: quota_mb,
                available_mb,
            });
        }

        let strategy = self.resolve_strategy(reg.risk_tier, reg.preferred_strategy);
        let pool_id = self.assign_or_create_pool(
            &reg.plugin_id,
            &reg.vendor_id,
            reg.risk_tier,
            strategy,
            quota_mb,
        )?;

        let record = PluginSandboxRecord {
            plugin_id: reg.plugin_id.clone(),
            display_name: reg.display_name.clone(),
            vendor_id: reg.vendor_id,
            risk_tier: reg.risk_tier,
            pool_id: pool_id.clone(),
            isolation_strategy: strategy,
            memory_quota_mb: quota_mb,
            lifecycle: PluginLifecycleState::Running,
            circuit: CircuitState::Closed,
            audio_phase: AudioBypassPhase::ActiveProcessing,
            last_heartbeat_ms: now_ms,
            consecutive_misses: 0,
            consecutive_overruns: 0,
            heartbeat_count: 0,
            latency_samples_us: Vec::new(),
            recent_restart_timestamps_ms: Vec::new(),
            total_crash_count: 0,
            successful_restarts: 0,
            snapshot_restore_attempts: 0,
            snapshot_restore_successes: 0,
            clickless_verifications: 0,
            active_snapshot_version: None,
            next_snapshot_version: 1,
            snapshots: BTreeMap::new(),
        };

        self.plugins.insert(reg.plugin_id.clone(), record);
        self.push_event(
            now_ms,
            &reg.plugin_id,
            AuditEventKind::Registered,
            format!(
                "已登记插件 {}（{}），分配至进程池 {}，策略：{}，内存配额 {} MB",
                reg.display_name,
                reg.risk_tier.chinese_label(),
                pool_id,
                strategy.chinese_label(),
                quota_mb
            ),
        );
        Ok(pool_id)
    }

    pub fn capture_snapshot(
        &mut self,
        plugin_id: &str,
        parameters_scaled: BTreeMap<u32, i64>,
        preset_tag: String,
        now_ms: u64,
    ) -> Result<u64, SandboxError> {
        self.advance_clock(now_ms)?;
        if preset_tag.trim().is_empty() {
            return Err(SandboxError::InvalidSnapshot(
                "快照预设标签不能为空".to_string(),
            ));
        }

        let max_keep = self.config.recovery.max_retained_snapshots;
        let version = {
            let record = self
                .plugins
                .get_mut(plugin_id)
                .ok_or_else(|| SandboxError::PluginInstanceNotFound(plugin_id.to_string()))?;

            let version = record.next_snapshot_version;
            record.next_snapshot_version = record.next_snapshot_version.saturating_add(1);
            let checksum =
                ParameterSnapshot::compute_checksum(version, &preset_tag, &parameters_scaled);
            let verified_stable = matches!(record.lifecycle, PluginLifecycleState::Running)
                && matches!(record.circuit, CircuitState::Closed);

            let snapshot = ParameterSnapshot {
                version,
                captured_at_ms: now_ms,
                parameters_scaled,
                preset_tag: preset_tag.clone(),
                checksum,
                verified_stable,
                tainted: false,
            };
            record.snapshots.insert(version, snapshot);
            record.active_snapshot_version = Some(version);

            while record.snapshots.len() > max_keep {
                let oldest_key = match record.snapshots.keys().next() {
                    Some(k) => *k,
                    None => break,
                };
                record.snapshots.remove(&oldest_key);
            }
            version
        };

        self.push_event(
            now_ms,
            plugin_id,
            AuditEventKind::SnapshotCaptured,
            format!("已捕获第 {} 版参数快照，标签：{}", version, preset_tag),
        );
        Ok(version)
    }

    pub fn record_heartbeat(
        &mut self,
        plugin_id: &str,
        sample: HeartbeatSample,
    ) -> Result<WatchdogVerdict, SandboxError> {
        self.advance_clock(sample.timestamp_ms)?;

        let (memory_quota_mb, overrun_triggered, overrun_count, circuit_closed_now, rss_exceeded) = {
            let record = self
                .plugins
                .get_mut(plugin_id)
                .ok_or_else(|| SandboxError::PluginInstanceNotFound(plugin_id.to_string()))?;

            if matches!(
                record.lifecycle,
                PluginLifecycleState::CircuitOpenPaused | PluginLifecycleState::QuarantinedBypassed
            ) {
                return Err(SandboxError::InvalidStateTransition {
                    plugin_id: plugin_id.to_string(),
                    from: record.lifecycle.chinese_label().to_string(),
                    to: "心跳健康上报".to_string(),
                });
            }

            record.last_heartbeat_ms = sample.timestamp_ms;
            record.consecutive_misses = 0;
            record.heartbeat_count = record.heartbeat_count.saturating_add(1);
            record.latency_samples_us.push(sample.roundtrip_latency_us);

            let rss_exceeded = sample.rss_memory_mb > record.memory_quota_mb;
            if sample.audio_callback_us > self.config.watchdog.audio_deadline_budget_us {
                record.consecutive_overruns = record.consecutive_overruns.saturating_add(1);
            } else {
                record.consecutive_overruns = 0;
            }

            let overrun_triggered =
                record.consecutive_overruns >= self.config.watchdog.max_consecutive_overruns;

            let mut circuit_closed_now = false;
            if !rss_exceeded && !overrun_triggered {
                if let CircuitState::HalfOpen { remaining_probes } = record.circuit {
                    if remaining_probes <= 1 {
                        record.circuit = CircuitState::Closed;
                        circuit_closed_now = true;
                        if let Some(ver) = record.active_snapshot_version {
                            if let Some(snap) = record.snapshots.get_mut(&ver) {
                                snap.verified_stable = true;
                            }
                        }
                    } else {
                        record.circuit = CircuitState::HalfOpen {
                            remaining_probes: remaining_probes - 1,
                        };
                    }
                }
                if matches!(record.lifecycle, PluginLifecycleState::DegradedWarning) {
                    record.lifecycle = PluginLifecycleState::Running;
                }
            }

            (
                record.memory_quota_mb,
                overrun_triggered,
                record.consecutive_overruns,
                circuit_closed_now,
                rss_exceeded,
            )
        };

        if circuit_closed_now {
            self.push_event(
                sample.timestamp_ms,
                plugin_id,
                AuditEventKind::CircuitRecovered,
                "半开探测连续心跳健康，熔断器已恢复闭合状态".to_string(),
            );
        }

        if rss_exceeded {
            let detail = format!(
                "沙箱实测常驻内存 {} MB 超过配额 {} MB",
                sample.rss_memory_mb, memory_quota_mb
            );
            return Ok(WatchdogVerdict::FaultDetected {
                category: FaultCategory::OutOfMemory,
                detail,
            });
        }

        if overrun_triggered {
            let detail = format!(
                "音频回调连续 {} 次超出预算 {} 微秒（本次 {} 微秒）",
                overrun_count,
                self.config.watchdog.audio_deadline_budget_us,
                sample.audio_callback_us
            );
            return Ok(WatchdogVerdict::FaultDetected {
                category: FaultCategory::AudioDeadlineOverrun,
                detail,
            });
        }

        Ok(WatchdogVerdict::Healthy)
    }

    pub fn evaluate_watchdog(
        &mut self,
        now_ms: u64,
    ) -> Result<BTreeMap<String, WatchdogVerdict>, SandboxError> {
        self.advance_clock(now_ms)?;

        let mut verdicts = BTreeMap::new();
        let mut warning_events = Vec::new();
        let plugin_ids: Vec<String> = self.plugins.keys().cloned().collect();

        for plugin_id in plugin_ids {
            let record = match self.plugins.get_mut(&plugin_id) {
                Some(r) => r,
                None => continue,
            };

            match record.lifecycle {
                PluginLifecycleState::Running | PluginLifecycleState::DegradedWarning => {
                    let elapsed = now_ms.saturating_sub(record.last_heartbeat_ms);
                    if elapsed >= self.config.watchdog.hard_timeout_ms {
                        record.consecutive_misses = record.consecutive_misses.saturating_add(1);
                        let detail = format!(
                            "心跳中断 {} 毫秒，达到硬超时阈值 {} 毫秒",
                            elapsed, self.config.watchdog.hard_timeout_ms
                        );
                        verdicts.insert(
                            plugin_id,
                            WatchdogVerdict::FaultDetected {
                                category: FaultCategory::HeartbeatTimeout,
                                detail,
                            },
                        );
                    } else if elapsed >= self.config.watchdog.soft_timeout_ms {
                        record.consecutive_misses = record.consecutive_misses.saturating_add(1);
                        if record.consecutive_misses >= self.config.watchdog.max_consecutive_misses
                        {
                            let detail = format!(
                                "连续 {} 次心跳软超时（已失联 {} 毫秒），触发看门狗故障判定",
                                record.consecutive_misses, elapsed
                            );
                            verdicts.insert(
                                plugin_id,
                                WatchdogVerdict::FaultDetected {
                                    category: FaultCategory::HeartbeatTimeout,
                                    detail,
                                },
                            );
                        } else {
                            record.lifecycle = PluginLifecycleState::DegradedWarning;
                            warning_events.push((
                                plugin_id.clone(),
                                format!(
                                    "心跳延迟 {} 毫秒，连续告警 {} 次",
                                    elapsed, record.consecutive_misses
                                ),
                            ));
                            verdicts.insert(
                                plugin_id,
                                WatchdogVerdict::SoftWarning {
                                    elapsed_ms: elapsed,
                                    consecutive_misses: record.consecutive_misses,
                                },
                            );
                        }
                    } else {
                        verdicts.insert(plugin_id, WatchdogVerdict::Healthy);
                    }
                }
                PluginLifecycleState::CircuitOpenPaused => {
                    if let CircuitState::Open { cooldown_until_ms } = record.circuit {
                        if now_ms >= cooldown_until_ms {
                            record.circuit = CircuitState::HalfOpen {
                                remaining_probes: self
                                    .config
                                    .circuit
                                    .half_open_probe_successes_required,
                            };
                            record.lifecycle = PluginLifecycleState::RestartPending {
                                execute_at_ms: now_ms,
                                attempt: 1,
                            };
                            record.audio_phase = AudioBypassPhase::HardBypassSilent {
                                remaining_hold_frames: self.config.recovery.silent_hold_frames,
                            };
                        }
                    }
                    verdicts.insert(plugin_id, WatchdogVerdict::Healthy);
                }
                _ => {
                    verdicts.insert(plugin_id, WatchdogVerdict::Healthy);
                }
            }
        }

        for (pid, msg) in warning_events {
            self.push_event(now_ms, &pid, AuditEventKind::HeartbeatWarning, msg);
        }

        Ok(verdicts)
    }

    pub fn report_fault(
        &mut self,
        plugin_id: &str,
        category: FaultCategory,
        detail: String,
        now_ms: u64,
    ) -> Result<RestartDecision, SandboxError> {
        self.advance_clock(now_ms)?;

        if !self.plugins.contains_key(plugin_id) {
            return Err(SandboxError::PluginInstanceNotFound(plugin_id.to_string()));
        }

        self.push_event(
            now_ms,
            plugin_id,
            AuditEventKind::FaultTriggered,
            format!("触发故障 [{}]：{}", category.chinese_label(), detail),
        );

        let pool_id = match self.plugins.get(plugin_id) {
            Some(r) => r.pool_id.clone(),
            None => return Err(SandboxError::PluginInstanceNotFound(plugin_id.to_string())),
        };
        if let Some(pool) = self.pools.get_mut(&pool_id) {
            pool.crash_count = pool.crash_count.saturating_add(1);
        }

        let (
            total_crashes,
            window_count,
            should_escalate,
            tainted_snapshot_version,
            target_snapshot_version,
        ) = {
            let record = self
                .plugins
                .get_mut(plugin_id)
                .ok_or_else(|| SandboxError::PluginInstanceNotFound(plugin_id.to_string()))?;

            record.total_crash_count = record.total_crash_count.saturating_add(1);
            let window_start = now_ms.saturating_sub(self.config.circuit.sliding_window_ms);
            record
                .recent_restart_timestamps_ms
                .retain(|ts| *ts >= window_start);

            let mut tainted_ver = None;
            if self.config.recovery.rollback_on_repeat_crash
                && (record.total_crash_count >= 2
                    || matches!(category, FaultCategory::SnapshotRestoreFailure))
            {
                if let Some(active_ver) = record.active_snapshot_version {
                    if let Some(snap) = record.snapshots.get_mut(&active_ver) {
                        snap.tainted = true;
                        snap.verified_stable = false;
                        tainted_ver = Some(active_ver);
                    }
                }
            }

            let target_ver = select_best_snapshot_version(&record.snapshots);
            let should_escalate = self.config.pool.auto_escalate_to_dedicated_on_crash
                && record.isolation_strategy != IsolationStrategy::DedicatedProcess;

            (
                record.total_crash_count,
                record.recent_restart_timestamps_ms.len() as u32,
                should_escalate,
                tainted_ver,
                target_ver,
            )
        };

        if let Some(tainted_ver) = tainted_snapshot_version {
            self.push_event(
                now_ms,
                plugin_id,
                AuditEventKind::SnapshotRollback,
                match target_snapshot_version {
                    Some(fallback) => format!(
                        "第 {} 版参数快照已标记污染，恢复将回退至第 {} 版稳定快照",
                        tainted_ver, fallback
                    ),
                    None => format!(
                        "第 {} 版参数快照已标记污染，无可用历史快照，将回退至出厂默认参数",
                        tainted_ver
                    ),
                },
            );
        }

        if total_crashes >= self.config.circuit.max_total_crashes_before_quarantine {
            let reason = format!(
                "累计崩溃达 {} 次，已触及永久隔离上限 {}",
                total_crashes, self.config.circuit.max_total_crashes_before_quarantine
            );
            if let Some(record) = self.plugins.get_mut(plugin_id) {
                record.circuit = CircuitState::Quarantined;
                record.lifecycle = PluginLifecycleState::QuarantinedBypassed;
                record.audio_phase = AudioBypassPhase::PermanentBypassQuarantined;
            }
            self.push_event(
                now_ms,
                plugin_id,
                AuditEventKind::Quarantined,
                reason.clone(),
            );
            return Ok(RestartDecision::PermanentQuarantine { reason });
        }

        if window_count >= self.config.circuit.max_restarts_in_window {
            let cooldown_until_ms = now_ms.saturating_add(self.config.circuit.circuit_cooldown_ms);
            let reason = format!(
                "滑动窗口内重启已达上限 {} 次，熔断至 {} 毫秒",
                self.config.circuit.max_restarts_in_window, cooldown_until_ms
            );
            if let Some(record) = self.plugins.get_mut(plugin_id) {
                record.circuit = CircuitState::Open { cooldown_until_ms };
                record.lifecycle = PluginLifecycleState::CircuitOpenPaused;
                record.audio_phase = AudioBypassPhase::FadingOut {
                    remaining_frames: self.config.recovery.fade_out_frames,
                };
            }
            self.push_event(
                now_ms,
                plugin_id,
                AuditEventKind::CircuitTripped,
                reason.clone(),
            );
            return Ok(RestartDecision::TripCircuitOpen {
                cooldown_until_ms,
                reason,
            });
        }

        let escalated = if should_escalate {
            self.try_escalate_to_dedicated_pool(plugin_id, now_ms)?
        } else {
            false
        };

        let attempt = window_count.saturating_add(1);
        let delay_ms = self.compute_backoff_delay_ms(plugin_id, attempt);
        let execute_at_ms = now_ms.saturating_add(delay_ms);

        if let Some(record) = self.plugins.get_mut(plugin_id) {
            record.recent_restart_timestamps_ms.push(now_ms);
            record.lifecycle = PluginLifecycleState::RestartPending {
                execute_at_ms,
                attempt,
            };
            record.audio_phase = AudioBypassPhase::FadingOut {
                remaining_frames: self.config.recovery.fade_out_frames,
            };
            record.consecutive_misses = 0;
            record.consecutive_overruns = 0;
        }

        self.push_event(
            now_ms,
            plugin_id,
            AuditEventKind::RestartScheduled,
            format!(
                "已排程第 {} 次指数退避重启，延迟 {} 毫秒（执行时间 {} 毫秒），隔离升级：{}",
                attempt,
                delay_ms,
                execute_at_ms,
                if escalated { "是" } else { "否" }
            ),
        );

        Ok(RestartDecision::ScheduleRestart {
            attempt,
            delay_ms,
            execute_at_ms,
            escalate_to_dedicated: escalated,
            target_snapshot_version,
        })
    }

    pub fn advance_audio_bypass(
        &mut self,
        plugin_id: &str,
        processed_frames: u32,
    ) -> Result<AudioBypassPhase, SandboxError> {
        let record = self
            .plugins
            .get_mut(plugin_id)
            .ok_or_else(|| SandboxError::PluginInstanceNotFound(plugin_id.to_string()))?;

        let next_phase = match record.audio_phase {
            AudioBypassPhase::FadingOut { remaining_frames } => {
                if processed_frames >= remaining_frames {
                    AudioBypassPhase::HardBypassSilent {
                        remaining_hold_frames: self.config.recovery.silent_hold_frames,
                    }
                } else {
                    AudioBypassPhase::FadingOut {
                        remaining_frames: remaining_frames - processed_frames,
                    }
                }
            }
            AudioBypassPhase::HardBypassSilent {
                remaining_hold_frames,
            } => AudioBypassPhase::HardBypassSilent {
                remaining_hold_frames: remaining_hold_frames.saturating_sub(processed_frames),
            },
            AudioBypassPhase::FadingIn { remaining_frames } => {
                if processed_frames >= remaining_frames {
                    AudioBypassPhase::ActiveProcessing
                } else {
                    AudioBypassPhase::FadingIn {
                        remaining_frames: remaining_frames - processed_frames,
                    }
                }
            }
            other => other,
        };

        record.audio_phase = next_phase;
        Ok(next_phase)
    }

    pub fn execute_scheduled_restart(
        &mut self,
        plugin_id: &str,
        now_ms: u64,
    ) -> Result<Option<ParameterSnapshot>, SandboxError> {
        self.advance_clock(now_ms)?;

        let (pool_id, restored_snapshot) =
            {
                let record = self
                    .plugins
                    .get_mut(plugin_id)
                    .ok_or_else(|| SandboxError::PluginInstanceNotFound(plugin_id.to_string()))?;

                if let CircuitState::Open { cooldown_until_ms } = record.circuit {
                    if now_ms < cooldown_until_ms {
                        return Err(SandboxError::CircuitOpen {
                            plugin_id: plugin_id.to_string(),
                            cooldown_until_ms,
                        });
                    }
                }
                if matches!(record.circuit, CircuitState::Quarantined) {
                    return Err(SandboxError::InvalidStateTransition {
                        plugin_id: plugin_id.to_string(),
                        from: "永久隔离".to_string(),
                        to: "自动重启".to_string(),
                    });
                }

                let execute_at_ms = match record.lifecycle {
                    PluginLifecycleState::RestartPending { execute_at_ms, .. } => execute_at_ms,
                    other => {
                        return Err(SandboxError::InvalidStateTransition {
                            plugin_id: plugin_id.to_string(),
                            from: other.chinese_label().to_string(),
                            to: "执行重启".to_string(),
                        });
                    }
                };

                if now_ms < execute_at_ms {
                    return Err(SandboxError::InvalidStateTransition {
                        plugin_id: plugin_id.to_string(),
                        from: format!("退避等待至 {} 毫秒", execute_at_ms),
                        to: format!("提前在 {} 毫秒重启", now_ms),
                    });
                }

                if !matches!(
                    record.audio_phase,
                    AudioBypassPhase::HardBypassSilent {
                        remaining_hold_frames: 0
                    }
                ) {
                    return Err(SandboxError::UnsafeAudioRecovery(
                        "必须完成淡出与静默保持帧后才能执行沙箱重启".to_string(),
                    ));
                }

                let selected_version = select_best_snapshot_version(&record.snapshots);
                let mut restored = None;
                if let Some(ver) = selected_version {
                    record.snapshot_restore_attempts =
                        record.snapshot_restore_attempts.saturating_add(1);
                    let snap = record.snapshots.get(&ver).cloned().ok_or(
                        SandboxError::SnapshotNotFound {
                            plugin_id: plugin_id.to_string(),
                            version: ver,
                        },
                    )?;
                    if !snap.verify_integrity() {
                        return Err(SandboxError::InvalidSnapshot(format!(
                            "插件 {} 第 {} 版快照校验和不匹配",
                            plugin_id, ver
                        )));
                    }
                    record.snapshot_restore_successes =
                        record.snapshot_restore_successes.saturating_add(1);
                    record.active_snapshot_version = Some(ver);
                    restored = Some(snap);
                }

                record.lifecycle = PluginLifecycleState::RecoveringAudio;
                record.audio_phase = AudioBypassPhase::RestoringState {
                    snapshot_version: selected_version,
                };
                record.last_heartbeat_ms = now_ms;
                record.successful_restarts = record.successful_restarts.saturating_add(1);
                if matches!(record.circuit, CircuitState::Closed) {
                    record.circuit = CircuitState::HalfOpen {
                        remaining_probes: self.config.circuit.half_open_probe_successes_required,
                    };
                }

                (record.pool_id.clone(), restored)
            };

        let new_pid = self.allocate_pid();
        if let Some(pool) = self.pools.get_mut(&pool_id) {
            pool.process_pid = new_pid;
            pool.active = true;
        }

        self.push_event(
            now_ms,
            plugin_id,
            AuditEventKind::RestartCompleted,
            match &restored_snapshot {
                Some(s) => format!(
                    "沙箱进程已重启（新进程号 {}），并回放第 {} 版参数快照",
                    new_pid, s.version
                ),
                None => format!(
                    "沙箱进程已重启（新进程号 {}），使用出厂默认参数初始化",
                    new_pid
                ),
            },
        );

        Ok(restored_snapshot)
    }

    pub fn complete_audio_recovery(
        &mut self,
        plugin_id: &str,
        probe: AudioRecoveryProbe,
        now_ms: u64,
    ) -> Result<PluginLifecycleState, SandboxError> {
        self.advance_clock(now_ms)?;

        if probe.contains_non_finite {
            return Err(SandboxError::UnsafeAudioRecovery(
                "恢复输出包含非有限浮点采样值，已阻止切回主音频总线".to_string(),
            ));
        }
        if probe.dc_offset_milli > self.config.recovery.max_dc_offset_milli {
            return Err(SandboxError::UnsafeAudioRecovery(format!(
                "直流偏移 {} 千分比超过安全阈值 {} 千分比",
                probe.dc_offset_milli, self.config.recovery.max_dc_offset_milli
            )));
        }
        if probe.peak_dbfs_x10 > self.config.recovery.max_peak_dbfs_x10 {
            return Err(SandboxError::UnsafeAudioRecovery(format!(
                "峰值电平 {}.{} dBFS 超出限幅阈值 {}.{} dBFS",
                probe.peak_dbfs_x10 / 10,
                probe.peak_dbfs_x10.unsigned_abs() % 10,
                self.config.recovery.max_peak_dbfs_x10 / 10,
                self.config.recovery.max_peak_dbfs_x10.unsigned_abs() % 10
            )));
        }
        if probe.actual_fade_out_frames < self.config.recovery.fade_out_frames
            || probe.actual_fade_in_frames < self.config.recovery.fade_in_frames
        {
            return Err(SandboxError::UnsafeAudioRecovery(format!(
                "实际淡出 {} 帧或淡入 {} 帧低于规范要求（淡出 {} 帧，淡入 {} 帧）",
                probe.actual_fade_out_frames,
                probe.actual_fade_in_frames,
                self.config.recovery.fade_out_frames,
                self.config.recovery.fade_in_frames
            )));
        }

        let record = self
            .plugins
            .get_mut(plugin_id)
            .ok_or_else(|| SandboxError::PluginInstanceNotFound(plugin_id.to_string()))?;

        if !matches!(record.lifecycle, PluginLifecycleState::RecoveringAudio) {
            return Err(SandboxError::InvalidStateTransition {
                plugin_id: plugin_id.to_string(),
                from: record.lifecycle.chinese_label().to_string(),
                to: "完成音频淡入恢复".to_string(),
            });
        }

        record.audio_phase = AudioBypassPhase::FadingIn {
            remaining_frames: self.config.recovery.fade_in_frames,
        };
        record.lifecycle = PluginLifecycleState::Running;
        record.clickless_verifications = record.clickless_verifications.saturating_add(1);
        record.last_heartbeat_ms = now_ms;

        self.push_event(
            now_ms,
            plugin_id,
            AuditEventKind::AudioBypassVerified,
            format!(
                "防爆音恢复验收通过（直流偏移 {} 千分比，峰值 {}.{} dBFS），进入淡入阶段",
                probe.dc_offset_milli,
                probe.peak_dbfs_x10 / 10,
                probe.peak_dbfs_x10.unsigned_abs() % 10
            ),
        );

        Ok(PluginLifecycleState::Running)
    }

    pub fn manual_reset_plugin(
        &mut self,
        plugin_id: &str,
        now_ms: u64,
    ) -> Result<(), SandboxError> {
        self.advance_clock(now_ms)?;

        let record = self
            .plugins
            .get_mut(plugin_id)
            .ok_or_else(|| SandboxError::PluginInstanceNotFound(plugin_id.to_string()))?;

        record.circuit = CircuitState::HalfOpen {
            remaining_probes: self.config.circuit.half_open_probe_successes_required,
        };
        record.lifecycle = PluginLifecycleState::RestartPending {
            execute_at_ms: now_ms,
            attempt: 1,
        };
        record.audio_phase = AudioBypassPhase::HardBypassSilent {
            remaining_hold_frames: 0,
        };
        record.recent_restart_timestamps_ms.clear();
        record.consecutive_misses = 0;
        record.consecutive_overruns = 0;
        record.total_crash_count = 0;

        self.push_event(
            now_ms,
            plugin_id,
            AuditEventKind::ManualReset,
            "已执行人工复位，清空熔断与永久隔离状态并准备半开探测重启".to_string(),
        );
        Ok(())
    }

    pub fn compute_backoff_delay_ms(&self, plugin_id: &str, attempt: u32) -> u64 {
        let mut delay = self.config.circuit.initial_backoff_ms;
        let mult = u64::from(self.config.circuit.backoff_multiplier_x100);
        let steps = attempt.saturating_sub(1);
        for _ in 0..steps {
            delay = delay.saturating_mul(mult) / 100;
            if delay >= self.config.circuit.max_backoff_ms {
                delay = self.config.circuit.max_backoff_ms;
                break;
            }
        }
        let capped = delay.min(self.config.circuit.max_backoff_ms);
        let jitter_pct = u64::from(self.config.circuit.jitter_percent);
        if jitter_pct == 0 {
            return capped;
        }
        let max_jitter = capped.saturating_mul(jitter_pct) / 100;
        if max_jitter == 0 {
            return capped;
        }
        let mut hash = FNV_OFFSET_BASIS;
        for b in plugin_id.as_bytes() {
            hash ^= u64::from(*b);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
        for b in attempt.to_le_bytes() {
            hash ^= u64::from(b);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
        let offset = hash % (max_jitter.saturating_add(1));
        capped
            .saturating_add(offset)
            .min(self.config.circuit.max_backoff_ms)
    }

    pub fn generate_audit_report(&self, now_ms: u64) -> SandboxAuditReport {
        let mut running_plugins = 0usize;
        let mut degraded_or_restarting_plugins = 0usize;
        let mut circuit_open_plugins = 0usize;
        let mut quarantined_plugins = 0usize;
        let mut total_crashes = 0u32;
        let mut total_restarts = 0u32;
        let mut total_restore_attempts = 0u32;
        let mut total_restore_successes = 0u32;
        let mut total_clickless_ok = 0u32;

        let mut plugin_summaries = Vec::new();
        for record in self.plugins.values() {
            match record.lifecycle {
                PluginLifecycleState::Running => running_plugins += 1,
                PluginLifecycleState::DegradedWarning
                | PluginLifecycleState::RestartPending { .. }
                | PluginLifecycleState::RecoveringAudio => degraded_or_restarting_plugins += 1,
                PluginLifecycleState::CircuitOpenPaused => circuit_open_plugins += 1,
                PluginLifecycleState::QuarantinedBypassed => quarantined_plugins += 1,
            }

            total_crashes = total_crashes.saturating_add(record.total_crash_count);
            total_restarts = total_restarts.saturating_add(record.successful_restarts);
            total_restore_attempts =
                total_restore_attempts.saturating_add(record.snapshot_restore_attempts);
            total_restore_successes =
                total_restore_successes.saturating_add(record.snapshot_restore_successes);
            total_clickless_ok = total_clickless_ok.saturating_add(record.clickless_verifications);

            let (avg_us, p95_us, max_us) = compute_latency_stats(&record.latency_samples_us);
            plugin_summaries.push(PluginHealthSummary {
                plugin_id: record.plugin_id.clone(),
                display_name: record.display_name.clone(),
                pool_id: record.pool_id.clone(),
                isolation_strategy: record.isolation_strategy,
                lifecycle: record.lifecycle,
                circuit: record.circuit,
                audio_phase: record.audio_phase,
                total_crash_count: record.total_crash_count,
                successful_restarts: record.successful_restarts,
                avg_latency_us: avg_us,
                p95_latency_us: p95_us,
                max_latency_us: max_us,
                active_snapshot_version: record.active_snapshot_version,
                retained_snapshot_count: record.snapshots.len(),
            });
        }

        let mut pool_summaries = Vec::new();
        let mut active_process_count = 0usize;
        for pool in self.pools.values() {
            if pool.active && !pool.member_plugin_ids.is_empty() {
                active_process_count += 1;
            }
            pool_summaries.push(PoolUtilizationSummary {
                pool_id: pool.pool_id.clone(),
                strategy: pool.strategy,
                member_count: pool.member_plugin_ids.len(),
                allocated_memory_mb: pool.allocated_memory_mb,
                memory_limit_mb: pool.memory_limit_mb,
                crash_count: pool.crash_count,
                active: pool.active,
            });
        }

        let snapshot_restore_success_rate_bps = if total_restore_attempts == 0 {
            10_000
        } else {
            ((u64::from(total_restore_successes) * 10_000) / u64::from(total_restore_attempts))
                as u32
        };

        let clickless_compliance_bps = if total_restarts == 0 {
            10_000
        } else {
            let clamped = total_clickless_ok.min(total_restarts);
            ((u64::from(clamped) * 10_000) / u64::from(total_restarts)) as u32
        };

        let overall_risk = if quarantined_plugins > 0 || circuit_open_plugins > 0 {
            OverallRiskLevel::Critical
        } else if degraded_or_restarting_plugins > 0 || total_crashes > 0 {
            OverallRiskLevel::Elevated
        } else {
            OverallRiskLevel::Nominal
        };

        let mut recommendations = Vec::new();
        if quarantined_plugins > 0 {
            recommendations.push(format!(
                "当前有 {} 个插件处于永久隔离旁通状态，建议升级插件版本或排查宿主机驱动后执行人工复位",
                quarantined_plugins
            ));
        }
        if circuit_open_plugins > 0 {
            recommendations.push(format!(
                "当前有 {} 个插件触发熔断冷却，建议检查工程采样率、缓冲区大小与最近修改的参数自动化曲线",
                circuit_open_plugins
            ));
        }
        let allocated_mem = self.total_allocated_memory_mb();
        if allocated_mem.saturating_mul(10)
            >= self.config.pool.total_memory_budget_mb.saturating_mul(8)
        {
            recommendations.push(format!(
                "沙箱内存已分配 {} MB（超过总预算 {} MB 的 80%），建议冻结部分非活跃轨或提升预算上限",
                allocated_mem, self.config.pool.total_memory_budget_mb
            ));
        }
        if recommendations.is_empty() {
            recommendations.push("全部插件沙箱运行稳定，暂无需人工干预".to_string());
        }

        SandboxAuditReport {
            generated_at_ms: now_ms,
            overall_risk,
            total_plugins: self.plugins.len(),
            running_plugins,
            degraded_or_restarting_plugins,
            circuit_open_plugins,
            quarantined_plugins,
            active_process_count,
            total_allocated_memory_mb: allocated_mem,
            total_memory_budget_mb: self.config.pool.total_memory_budget_mb,
            total_crashes,
            total_restarts,
            snapshot_restore_success_rate_bps,
            clickless_compliance_bps,
            pools: pool_summaries,
            plugins: plugin_summaries,
            recommendations,
            events: self.events.clone(),
        }
    }

    fn resolve_strategy(
        &self,
        risk_tier: PluginRiskTier,
        preferred: Option<IsolationStrategy>,
    ) -> IsolationStrategy {
        match risk_tier {
            PluginRiskTier::HighRiskExperimental | PluginRiskTier::LegacyBridged => {
                IsolationStrategy::DedicatedProcess
            }
            PluginRiskTier::BuiltinTrusted => match preferred {
                Some(IsolationStrategy::TrustedInProcess)
                    if self.config.pool.allow_in_process_for_builtin =>
                {
                    IsolationStrategy::TrustedInProcess
                }
                Some(other) if other != IsolationStrategy::TrustedInProcess => other,
                _ => {
                    if self.config.pool.allow_in_process_for_builtin {
                        IsolationStrategy::TrustedInProcess
                    } else {
                        IsolationStrategy::SharedRiskTierPool
                    }
                }
            },
            PluginRiskTier::VerifiedThirdParty => match preferred {
                Some(IsolationStrategy::TrustedInProcess) | None => {
                    IsolationStrategy::SharedVendorPool
                }
                Some(other) => other,
            },
        }
    }

    fn assign_or_create_pool(
        &mut self,
        plugin_id: &str,
        vendor_id: &str,
        risk_tier: PluginRiskTier,
        strategy: IsolationStrategy,
        quota_mb: u32,
    ) -> Result<String, SandboxError> {
        let base_pool_id = match strategy {
            IsolationStrategy::TrustedInProcess => "pool-inproc-builtin".to_string(),
            IsolationStrategy::SharedVendorPool => format!("pool-vendor-{}", vendor_id),
            IsolationStrategy::SharedRiskTierPool => {
                format!("pool-tier-{:?}", risk_tier).to_lowercase()
            }
            IsolationStrategy::DedicatedProcess => format!("pool-dedicated-{}", plugin_id),
        };

        if let Some(existing) = self.pools.get_mut(&base_pool_id) {
            let cap = if strategy == IsolationStrategy::DedicatedProcess {
                1
            } else {
                self.config.pool.max_instances_per_shared_pool
            };
            if existing.member_plugin_ids.len() >= cap {
                return Err(SandboxError::PoolCapacityExceeded {
                    pool_id: base_pool_id,
                    limit: cap,
                });
            }
            existing.member_plugin_ids.insert(plugin_id.to_string());
            existing.allocated_memory_mb = existing.allocated_memory_mb.saturating_add(quota_mb);
            existing.memory_limit_mb = existing.memory_limit_mb.saturating_add(quota_mb);
            existing.active = true;
            return Ok(base_pool_id);
        }

        let active_pools = self.pools.values().filter(|p| p.active).count();
        if active_pools >= self.config.pool.max_processes {
            return Err(SandboxError::PoolCapacityExceeded {
                pool_id: base_pool_id,
                limit: self.config.pool.max_processes,
            });
        }

        let pid = self.allocate_pid();
        let mut members = BTreeSet::new();
        members.insert(plugin_id.to_string());

        let pool = SandboxPoolState {
            pool_id: base_pool_id.clone(),
            strategy,
            vendor_key: if strategy == IsolationStrategy::SharedVendorPool {
                Some(vendor_id.to_string())
            } else {
                None
            },
            risk_tier,
            member_plugin_ids: members,
            allocated_memory_mb: quota_mb,
            memory_limit_mb: quota_mb,
            process_pid: pid,
            crash_count: 0,
            active: true,
        };
        self.pools.insert(base_pool_id.clone(), pool);
        Ok(base_pool_id)
    }

    fn try_escalate_to_dedicated_pool(
        &mut self,
        plugin_id: &str,
        now_ms: u64,
    ) -> Result<bool, SandboxError> {
        let (old_pool_id, quota_mb, risk_tier) = {
            let record = self
                .plugins
                .get(plugin_id)
                .ok_or_else(|| SandboxError::PluginInstanceNotFound(plugin_id.to_string()))?;
            if record.isolation_strategy == IsolationStrategy::DedicatedProcess {
                return Ok(false);
            }
            (
                record.pool_id.clone(),
                record.memory_quota_mb,
                record.risk_tier,
            )
        };

        let active_pools = self.pools.values().filter(|p| p.active).count();
        let old_pool_becomes_empty = match self.pools.get(&old_pool_id) {
            Some(p) => p.member_plugin_ids.len() <= 1,
            None => return Err(SandboxError::PoolNotFound(old_pool_id)),
        };
        if !old_pool_becomes_empty && active_pools >= self.config.pool.max_processes {
            return Ok(false);
        }

        if let Some(old_pool) = self.pools.get_mut(&old_pool_id) {
            old_pool.member_plugin_ids.remove(plugin_id);
            old_pool.allocated_memory_mb = old_pool.allocated_memory_mb.saturating_sub(quota_mb);
            old_pool.memory_limit_mb = old_pool.memory_limit_mb.saturating_sub(quota_mb);
            if old_pool.member_plugin_ids.is_empty() {
                old_pool.active = false;
            }
        }

        let new_pool_id = format!("pool-dedicated-{}", plugin_id);
        let pid = self.allocate_pid();
        let mut members = BTreeSet::new();
        members.insert(plugin_id.to_string());
        self.pools.insert(
            new_pool_id.clone(),
            SandboxPoolState {
                pool_id: new_pool_id.clone(),
                strategy: IsolationStrategy::DedicatedProcess,
                vendor_key: None,
                risk_tier,
                member_plugin_ids: members,
                allocated_memory_mb: quota_mb,
                memory_limit_mb: quota_mb,
                process_pid: pid,
                crash_count: 0,
                active: true,
            },
        );

        if let Some(record) = self.plugins.get_mut(plugin_id) {
            record.pool_id = new_pool_id.clone();
            record.isolation_strategy = IsolationStrategy::DedicatedProcess;
        }

        self.push_event(
            now_ms,
            plugin_id,
            AuditEventKind::PoolEscalated,
            format!(
                "崩溃后已从原进程池 {} 升级迁移至独占沙箱进程 {}",
                old_pool_id, new_pool_id
            ),
        );
        Ok(true)
    }

    fn total_allocated_memory_mb(&self) -> u32 {
        self.plugins
            .values()
            .fold(0u32, |acc, r| acc.saturating_add(r.memory_quota_mb))
    }

    fn advance_clock(&mut self, now_ms: u64) -> Result<(), SandboxError> {
        if now_ms < self.last_clock_ms {
            return Err(SandboxError::NonMonotonicTimestamp {
                previous_ms: self.last_clock_ms,
                current_ms: now_ms,
            });
        }
        self.last_clock_ms = now_ms;
        Ok(())
    }

    fn allocate_pid(&mut self) -> u32 {
        let pid = self.next_pid;
        self.next_pid = self.next_pid.saturating_add(1);
        pid
    }

    fn push_event(
        &mut self,
        timestamp_ms: u64,
        plugin_id: &str,
        kind: AuditEventKind,
        detail: String,
    ) {
        let seq = self.next_event_seq;
        self.next_event_seq = self.next_event_seq.saturating_add(1);
        self.events.push(AuditEvent {
            seq,
            timestamp_ms,
            plugin_id: plugin_id.to_string(),
            kind,
            detail,
        });
    }
}

fn select_best_snapshot_version(snapshots: &BTreeMap<u64, ParameterSnapshot>) -> Option<u64> {
    for (ver, snap) in snapshots.iter().rev() {
        if !snap.tainted && snap.verified_stable && snap.verify_integrity() {
            return Some(*ver);
        }
    }
    for (ver, snap) in snapshots.iter().rev() {
        if !snap.tainted && snap.verify_integrity() {
            return Some(*ver);
        }
    }
    None
}

fn compute_latency_stats(samples: &[u32]) -> (u32, u32, u32) {
    if samples.is_empty() {
        return (0, 0, 0);
    }
    let mut sorted = samples.to_vec();
    sorted.sort_unstable();
    let sum: u64 = sorted.iter().map(|v| u64::from(*v)).sum();
    let avg = (sum / sorted.len() as u64) as u32;
    let p95_idx = ((sorted.len() - 1) * 95) / 100;
    let p95 = sorted[p95_idx];
    let max_val = sorted[sorted.len() - 1];
    (avg, p95, max_val)
}

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum IsolationPolicy {
    PerPluginProcess,
    GroupedByVendor,
    GroupedByFormat,
    SharedPool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PluginFormat {
    Vst3,
    Clap,
    AudioUnit,
    Lv2,
    InternalBridge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BypassMode {
    HardBypassDryPassThrough,
    SoftCrossfadeBypass { fade_ms: u32 },
    SilentMute,
    HoldLastCleanTail { hold_ms: u32 },
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum CrashReason {
    ProcessExitNonZero { exit_code: i32 },
    SignalTerminated { signal: u32 },
    HeartbeatTimeout { missed_beats: u32, silent_ms: u64 },
    IpcPipeBroken,
    SharedMemoryCorrupted,
    AudioDeadlineOverrunBurst { consecutive_overruns: u32 },
    OomKilled,
}

impl CrashReason {
    pub fn description_zh(&self) -> String {
        match self {
            Self::ProcessExitNonZero { exit_code } => {
                format!("沙箱进程异常退出（退出码：{}）", exit_code)
            }
            Self::SignalTerminated { signal } => {
                format!("沙箱进程被系统信号终止（信号编号：{}）", signal)
            }
            Self::HeartbeatTimeout {
                missed_beats,
                silent_ms,
            } => format!(
                "沙箱宿主心跳超时（连续丢失 {} 次，静默 {} 毫秒）",
                missed_beats, silent_ms
            ),
            Self::IpcPipeBroken => String::from("跨进程通信管道断开"),
            Self::SharedMemoryCorrupted => String::from("共享音频内存校验损坏"),
            Self::AudioDeadlineOverrunBurst {
                consecutive_overruns,
            } => format!(
                "音频回调截止时间连续超时（连续 {} 次）",
                consecutive_overruns
            ),
            Self::OomKilled => String::from("沙箱进程因内存超限被系统终止"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SandboxLifecycleState {
    Starting,
    Healthy,
    Degraded,
    Unresponsive,
    Bypassed,
    Restarting,
    Quarantined,
    Terminated,
}

impl SandboxLifecycleState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Starting => "启动中",
            Self::Healthy => "健康运行",
            Self::Degraded => "性能降级",
            Self::Unresponsive => "无响应",
            Self::Bypassed => "已旁路等待重启",
            Self::Restarting => "重启恢复中",
            Self::Quarantined => "崩溃限流隔离",
            Self::Terminated => "已终止",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PluginHealthStatus {
    Active,
    BypassedAuto,
    BypassedManual,
    Recovering,
    Quarantined,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SandboxSpecError {
    InvalidConfig(String),
    InvalidIdentifier(String),
    DuplicateSandbox(String),
    SandboxNotFound(String),
    DuplicatePlugin(String),
    PluginNotFound(String),
    TimeRegression {
        current_ms: u64,
        provided_ms: u64,
    },
    InvalidHeartbeatSequence {
        sandbox_id: String,
        last_seq: u64,
        received_seq: u64,
    },
    InvalidStateTransition {
        sandbox_id: String,
        from: SandboxLifecycleState,
        to: SandboxLifecycleState,
    },
    CapacityExceeded {
        kind: String,
        limit: usize,
    },
}

impl fmt::Display for SandboxSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(msg) => write!(f, "沙箱配置参数无效：{}", msg),
            Self::InvalidIdentifier(msg) => write!(f, "标识符格式无效：{}", msg),
            Self::DuplicateSandbox(id) => write!(f, "沙箱实例已存在，禁止重复注册：{}", id),
            Self::SandboxNotFound(id) => write!(f, "未找到指定的沙箱实例：{}", id),
            Self::DuplicatePlugin(id) => write!(f, "插件实例已挂载，禁止重复绑定：{}", id),
            Self::PluginNotFound(id) => write!(f, "未找到指定的插件实例：{}", id),
            Self::TimeRegression {
                current_ms,
                provided_ms,
            } => write!(
                f,
                "单调时钟发生回退：当前 {} 毫秒，输入 {} 毫秒",
                current_ms, provided_ms
            ),
            Self::InvalidHeartbeatSequence {
                sandbox_id,
                last_seq,
                received_seq,
            } => write!(
                f,
                "沙箱 {} 心跳序号非法：上次序号 {}，收到序号 {}",
                sandbox_id, last_seq, received_seq
            ),
            Self::InvalidStateTransition {
                sandbox_id,
                from,
                to,
            } => write!(
                f,
                "沙箱 {} 状态迁移非法：不能从「{}」直接切换至「{}」",
                sandbox_id,
                from.label_zh(),
                to.label_zh()
            ),
            Self::CapacityExceeded { kind, limit } => {
                write!(f, "{}数量已达到上限 {}", kind, limit)
            }
        }
    }
}

impl Error for SandboxSpecError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeartbeatMonitorConfig {
    pub heartbeat_interval_ms: u64,
    pub heartbeat_timeout_ms: u64,
    pub degraded_rtt_threshold_ms: u64,
    pub max_missed_heartbeats: u32,
    pub healthy_recovery_beats: u32,
    pub max_consecutive_audio_overruns: u32,
    pub rtt_window_capacity: usize,
}

impl HeartbeatMonitorConfig {
    pub fn validate(&self) -> Result<(), SandboxSpecError> {
        if self.heartbeat_interval_ms == 0 {
            return Err(SandboxSpecError::InvalidConfig(String::from(
                "心跳采样间隔必须大于 0 毫秒",
            )));
        }
        if self.heartbeat_timeout_ms < self.heartbeat_interval_ms {
            return Err(SandboxSpecError::InvalidConfig(String::from(
                "单次心跳超时阈值不能小于心跳采样间隔",
            )));
        }
        if self.degraded_rtt_threshold_ms == 0
            || self.degraded_rtt_threshold_ms >= self.heartbeat_timeout_ms
        {
            return Err(SandboxSpecError::InvalidConfig(String::from(
                "降级往返延迟阈值必须大于 0 且小于心跳超时阈值",
            )));
        }
        if self.max_missed_heartbeats == 0 {
            return Err(SandboxSpecError::InvalidConfig(String::from(
                "允许连续丢失心跳次数上限必须至少为 1",
            )));
        }
        if self.healthy_recovery_beats == 0 {
            return Err(SandboxSpecError::InvalidConfig(String::from(
                "健康恢复所需连续正常心跳次数必须至少为 1",
            )));
        }
        if self.max_consecutive_audio_overruns == 0 {
            return Err(SandboxSpecError::InvalidConfig(String::from(
                "音频回调连续超时触发阈值必须至少为 1",
            )));
        }
        if self.rtt_window_capacity == 0 || self.rtt_window_capacity > 256 {
            return Err(SandboxSpecError::InvalidConfig(String::from(
                "往返延迟滑窗容量必须在 1 至 256 之间",
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BypassDegradationConfig {
    pub effect_bypass_mode: BypassMode,
    pub instrument_bypass_mode: BypassMode,
    pub auto_bypass_on_unresponsive: bool,
    pub auto_bypass_on_crash: bool,
    pub auto_restore_after_recovery: bool,
    pub restore_stability_window_ms: u64,
    pub preserve_plugin_state_snapshot: bool,
}

impl BypassDegradationConfig {
    pub fn validate(&self) -> Result<(), SandboxSpecError> {
        validate_bypass_mode(self.effect_bypass_mode, "效果器旁路模式")?;
        validate_bypass_mode(self.instrument_bypass_mode, "虚拟乐器旁路模式")?;
        if self.auto_restore_after_recovery && self.restore_stability_window_ms == 0 {
            return Err(SandboxSpecError::InvalidConfig(String::from(
                "启用自动恢复时稳定观察窗口必须大于 0 毫秒",
            )));
        }
        Ok(())
    }

    pub fn mode_for_plugin(&self, is_instrument: bool) -> BypassMode {
        if is_instrument {
            self.instrument_bypass_mode
        } else {
            self.effect_bypass_mode
        }
    }
}

fn validate_bypass_mode(mode: BypassMode, label: &str) -> Result<(), SandboxSpecError> {
    match mode {
        BypassMode::HardBypassDryPassThrough | BypassMode::SilentMute => Ok(()),
        BypassMode::SoftCrossfadeBypass { fade_ms } => {
            if fade_ms == 0 || fade_ms > 5_000 {
                return Err(SandboxSpecError::InvalidConfig(format!(
                    "{}的交叉淡变时长必须在 1 至 5000 毫秒之间",
                    label
                )));
            }
            Ok(())
        }
        BypassMode::HoldLastCleanTail { hold_ms } => {
            if hold_ms == 0 || hold_ms > 10_000 {
                return Err(SandboxSpecError::InvalidConfig(format!(
                    "{}的尾音保持时长必须在 1 至 10000 毫秒之间",
                    label
                )));
            }
            Ok(())
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestartRateLimitConfig {
    pub sliding_window_ms: u64,
    pub max_restarts_in_window: u32,
    pub initial_backoff_ms: u64,
    pub max_backoff_ms: u64,
    pub backoff_multiplier_num: u32,
    pub backoff_multiplier_den: u32,
    pub quarantine_cooldown_ms: u64,
    pub stable_uptime_reset_ms: u64,
    pub max_global_concurrent_restarts: usize,
}

impl RestartRateLimitConfig {
    pub fn validate(&self) -> Result<(), SandboxSpecError> {
        if self.sliding_window_ms == 0 {
            return Err(SandboxSpecError::InvalidConfig(String::from(
                "崩溃限流滑动窗口时长必须大于 0 毫秒",
            )));
        }
        if self.max_restarts_in_window == 0 {
            return Err(SandboxSpecError::InvalidConfig(String::from(
                "滑动窗口内最大允许重启次数必须至少为 1",
            )));
        }
        if self.initial_backoff_ms == 0 {
            return Err(SandboxSpecError::InvalidConfig(String::from(
                "初始重启退避时长必须大于 0 毫秒",
            )));
        }
        if self.max_backoff_ms < self.initial_backoff_ms {
            return Err(SandboxSpecError::InvalidConfig(String::from(
                "最大重启退避时长不能小于初始退避时长",
            )));
        }
        if self.backoff_multiplier_den == 0
            || self.backoff_multiplier_num < self.backoff_multiplier_den
        {
            return Err(SandboxSpecError::InvalidConfig(String::from(
                "退避倍率分母必须大于 0 且倍率不能小于 1",
            )));
        }
        if self.quarantine_cooldown_ms == 0 {
            return Err(SandboxSpecError::InvalidConfig(String::from(
                "限流隔离冷却时长必须大于 0 毫秒",
            )));
        }
        if self.stable_uptime_reset_ms == 0 {
            return Err(SandboxSpecError::InvalidConfig(String::from(
                "稳定运行计数清零窗口必须大于 0 毫秒",
            )));
        }
        if self.max_global_concurrent_restarts == 0 {
            return Err(SandboxSpecError::InvalidConfig(String::from(
                "全局最大并发重启沙箱数量必须至少为 1",
            )));
        }
        Ok(())
    }

    pub fn compute_backoff_ms(&self, consecutive_crashes: u32) -> u64 {
        let exponent = consecutive_crashes.saturating_sub(1).min(24);
        let mut current = self.initial_backoff_ms as u128;
        let cap = self.max_backoff_ms as u128;
        let num = self.backoff_multiplier_num as u128;
        let den = self.backoff_multiplier_den as u128;
        for _ in 0..exponent {
            current = current.saturating_mul(num) / den;
            if current >= cap {
                return self.max_backoff_ms;
            }
        }
        if current > cap {
            self.max_backoff_ms
        } else {
            current as u64
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SandboxSupervisorConfig {
    pub heartbeat: HeartbeatMonitorConfig,
    pub bypass: BypassDegradationConfig,
    pub restart: RestartRateLimitConfig,
    pub max_sandboxes: usize,
    pub max_plugins_per_sandbox: usize,
    pub max_audit_events: usize,
}

impl SandboxSupervisorConfig {
    pub fn studio_realtime_default() -> Self {
        Self {
            heartbeat: HeartbeatMonitorConfig {
                heartbeat_interval_ms: 250,
                heartbeat_timeout_ms: 1_000,
                degraded_rtt_threshold_ms: 40,
                max_missed_heartbeats: 3,
                healthy_recovery_beats: 4,
                max_consecutive_audio_overruns: 5,
                rtt_window_capacity: 16,
            },
            bypass: BypassDegradationConfig {
                effect_bypass_mode: BypassMode::SoftCrossfadeBypass { fade_ms: 15 },
                instrument_bypass_mode: BypassMode::SilentMute,
                auto_bypass_on_unresponsive: true,
                auto_bypass_on_crash: true,
                auto_restore_after_recovery: true,
                restore_stability_window_ms: 2_000,
                preserve_plugin_state_snapshot: true,
            },
            restart: RestartRateLimitConfig {
                sliding_window_ms: 60_000,
                max_restarts_in_window: 3,
                initial_backoff_ms: 500,
                max_backoff_ms: 16_000,
                backoff_multiplier_num: 2,
                backoff_multiplier_den: 1,
                quarantine_cooldown_ms: 300_000,
                stable_uptime_reset_ms: 30_000,
                max_global_concurrent_restarts: 4,
            },
            max_sandboxes: 128,
            max_plugins_per_sandbox: 64,
            max_audit_events: 512,
        }
    }

    pub fn live_performance_strict() -> Self {
        Self {
            heartbeat: HeartbeatMonitorConfig {
                heartbeat_interval_ms: 100,
                heartbeat_timeout_ms: 400,
                degraded_rtt_threshold_ms: 15,
                max_missed_heartbeats: 2,
                healthy_recovery_beats: 6,
                max_consecutive_audio_overruns: 2,
                rtt_window_capacity: 32,
            },
            bypass: BypassDegradationConfig {
                effect_bypass_mode: BypassMode::HardBypassDryPassThrough,
                instrument_bypass_mode: BypassMode::SilentMute,
                auto_bypass_on_unresponsive: true,
                auto_bypass_on_crash: true,
                auto_restore_after_recovery: false,
                restore_stability_window_ms: 5_000,
                preserve_plugin_state_snapshot: true,
            },
            restart: RestartRateLimitConfig {
                sliding_window_ms: 120_000,
                max_restarts_in_window: 2,
                initial_backoff_ms: 1_000,
                max_backoff_ms: 30_000,
                backoff_multiplier_num: 3,
                backoff_multiplier_den: 1,
                quarantine_cooldown_ms: 600_000,
                stable_uptime_reset_ms: 60_000,
                max_global_concurrent_restarts: 2,
            },
            max_sandboxes: 64,
            max_plugins_per_sandbox: 32,
            max_audit_events: 1_024,
        }
    }

    pub fn batch_offline_tolerant() -> Self {
        Self {
            heartbeat: HeartbeatMonitorConfig {
                heartbeat_interval_ms: 500,
                heartbeat_timeout_ms: 3_000,
                degraded_rtt_threshold_ms: 200,
                max_missed_heartbeats: 4,
                healthy_recovery_beats: 2,
                max_consecutive_audio_overruns: 10,
                rtt_window_capacity: 16,
            },
            bypass: BypassDegradationConfig {
                effect_bypass_mode: BypassMode::HoldLastCleanTail { hold_ms: 120 },
                instrument_bypass_mode: BypassMode::SilentMute,
                auto_bypass_on_unresponsive: true,
                auto_bypass_on_crash: true,
                auto_restore_after_recovery: true,
                restore_stability_window_ms: 1_000,
                preserve_plugin_state_snapshot: true,
            },
            restart: RestartRateLimitConfig {
                sliding_window_ms: 180_000,
                max_restarts_in_window: 5,
                initial_backoff_ms: 250,
                max_backoff_ms: 10_000,
                backoff_multiplier_num: 2,
                backoff_multiplier_den: 1,
                quarantine_cooldown_ms: 120_000,
                stable_uptime_reset_ms: 20_000,
                max_global_concurrent_restarts: 8,
            },
            max_sandboxes: 256,
            max_plugins_per_sandbox: 128,
            max_audit_events: 1_024,
        }
    }

    pub fn validate(&self) -> Result<(), SandboxSpecError> {
        self.heartbeat.validate()?;
        self.bypass.validate()?;
        self.restart.validate()?;
        if self.max_sandboxes == 0 {
            return Err(SandboxSpecError::InvalidConfig(String::from(
                "最大沙箱实例数必须至少为 1",
            )));
        }
        if self.max_plugins_per_sandbox == 0 {
            return Err(SandboxSpecError::InvalidConfig(String::from(
                "单沙箱最大插件挂载数必须至少为 1",
            )));
        }
        if self.max_audit_events == 0 {
            return Err(SandboxSpecError::InvalidConfig(String::from(
                "审计日志容量上限必须至少为 1",
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginDescriptor {
    pub plugin_id: String,
    pub display_name: String,
    pub vendor: String,
    pub format: PluginFormat,
    pub is_instrument: bool,
    pub track_id: String,
    pub has_state_snapshot: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginRuntimeRecord {
    pub descriptor: PluginDescriptor,
    pub status: PluginHealthStatus,
    pub active_bypass_mode: Option<BypassMode>,
    pub bypass_count: u32,
    pub last_state_change_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeartbeatSample {
    pub sandbox_id: String,
    pub sequence: u64,
    pub sent_at_ms: u64,
    pub received_at_ms: u64,
    pub audio_callback_overruns: u32,
    pub cpu_load_permille: u16,
    pub memory_rss_kib: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SandboxHealthTelemetry {
    pub last_sequence: u64,
    pub last_heartbeat_ms: u64,
    pub missed_heartbeats: u32,
    pub consecutive_healthy_beats: u32,
    pub consecutive_overruns: u32,
    pub last_rtt_ms: u64,
    pub avg_rtt_ms: u64,
    pub max_rtt_ms: u64,
    pub p95_rtt_ms: u64,
    pub cpu_load_permille: u16,
    pub memory_rss_kib: u64,
    pub rtt_history: Vec<u64>,
}

impl SandboxHealthTelemetry {
    fn new(now_ms: u64) -> Self {
        Self {
            last_sequence: 0,
            last_heartbeat_ms: now_ms,
            missed_heartbeats: 0,
            consecutive_healthy_beats: 0,
            consecutive_overruns: 0,
            last_rtt_ms: 0,
            avg_rtt_ms: 0,
            max_rtt_ms: 0,
            p95_rtt_ms: 0,
            cpu_load_permille: 0,
            memory_rss_kib: 0,
            rtt_history: Vec::new(),
        }
    }

    fn record_rtt(&mut self, rtt_ms: u64, capacity: usize) {
        self.last_rtt_ms = rtt_ms;
        if self.rtt_history.len() >= capacity && !self.rtt_history.is_empty() {
            self.rtt_history.remove(0);
        }
        self.rtt_history.push(rtt_ms);
        let mut sorted = self.rtt_history.clone();
        sorted.sort_unstable();
        let sum: u128 = sorted.iter().map(|v| *v as u128).sum();
        let count = sorted.len() as u128;
        self.avg_rtt_ms = if count > 0 { (sum / count) as u64 } else { 0 };
        self.max_rtt_ms = match sorted.last() {
            Some(v) => *v,
            None => 0,
        };
        if sorted.is_empty() {
            self.p95_rtt_ms = 0;
        } else {
            let idx = ((sorted.len() * 95).saturating_sub(1)) / 100;
            self.p95_rtt_ms = sorted[idx.min(sorted.len() - 1)];
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestartQuotaSnapshot {
    pub sandbox_id: String,
    pub crashes_in_window: u32,
    pub remaining_quota: u32,
    pub consecutive_crashes: u32,
    pub next_allowed_restart_ms: u64,
    pub quarantine_until_ms: Option<u64>,
    pub total_restarts: u32,
    pub total_crashes: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SandboxProcessRecord {
    pub sandbox_id: String,
    pub isolation_policy: IsolationPolicy,
    pub pid: u32,
    pub process_epoch: u64,
    pub state: SandboxLifecycleState,
    pub created_at_ms: u64,
    pub last_state_change_ms: u64,
    pub healthy_since_ms: Option<u64>,
    pub plugins: BTreeMap<String, PluginRuntimeRecord>,
    pub telemetry: SandboxHealthTelemetry,
    pub crash_timestamps_ms: Vec<u64>,
    pub consecutive_crashes: u32,
    pub total_crashes: u32,
    pub total_restarts: u32,
    pub next_allowed_restart_ms: u64,
    pub quarantine_until_ms: Option<u64>,
    pub pending_auto_restore: bool,
    pub last_crash_reason: Option<CrashReason>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SupervisorAction {
    BypassPlugin {
        sandbox_id: String,
        plugin_id: String,
        mode: BypassMode,
        reason: String,
    },
    RestorePlugin {
        sandbox_id: String,
        plugin_id: String,
        restore_snapshot: bool,
    },
    ScheduleRestart {
        sandbox_id: String,
        next_epoch: u64,
        earliest_at_ms: u64,
        backoff_ms: u64,
    },
    LaunchRestart {
        sandbox_id: String,
        new_epoch: u64,
    },
    EnterQuarantine {
        sandbox_id: String,
        until_ms: u64,
        crashes_in_window: u32,
    },
    EmitWarning {
        sandbox_id: String,
        message: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuditEventKind {
    SandboxRegistered,
    SandboxReady,
    PluginAttached,
    PluginDetached,
    HeartbeatDegraded,
    HeartbeatRecovered,
    HeartbeatMissed,
    AutoBypassTriggered,
    PluginRestored,
    CrashDetected,
    RestartScheduled,
    RestartLaunched,
    QuarantineEntered,
    QuarantineReleased,
    ManualBypassChanged,
    SandboxTerminated,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditEvent {
    pub event_id: u64,
    pub timestamp_ms: u64,
    pub sandbox_id: String,
    pub kind: AuditEventKind,
    pub detail_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SupervisorSummary {
    pub total_sandboxes: usize,
    pub healthy_sandboxes: usize,
    pub degraded_sandboxes: usize,
    pub unresponsive_sandboxes: usize,
    pub bypassed_sandboxes: usize,
    pub restarting_sandboxes: usize,
    pub quarantined_sandboxes: usize,
    pub terminated_sandboxes: usize,
    pub active_plugins: usize,
    pub bypassed_plugins: usize,
    pub quarantined_plugins: usize,
    pub total_crashes: u32,
    pub total_restarts: u32,
    pub fingerprint: String,
}

#[derive(Debug, Clone)]
pub struct OutOfProcSandboxSupervisor {
    config: SandboxSupervisorConfig,
    sandboxes: BTreeMap<String, SandboxProcessRecord>,
    plugin_to_sandbox: BTreeMap<String, String>,
    last_clock_ms: u64,
    next_audit_id: u64,
    audit_log: Vec<AuditEvent>,
}

impl OutOfProcSandboxSupervisor {
    pub fn new(config: SandboxSupervisorConfig) -> Result<Self, SandboxSpecError> {
        config.validate()?;
        Ok(Self {
            config,
            sandboxes: BTreeMap::new(),
            plugin_to_sandbox: BTreeMap::new(),
            last_clock_ms: 0,
            next_audit_id: 1,
            audit_log: Vec::new(),
        })
    }

    pub fn config(&self) -> &SandboxSupervisorConfig {
        &self.config
    }

    pub fn last_clock_ms(&self) -> u64 {
        self.last_clock_ms
    }

    pub fn sandbox(&self, sandbox_id: &str) -> Option<&SandboxProcessRecord> {
        self.sandboxes.get(sandbox_id)
    }

    pub fn sandboxes(&self) -> &BTreeMap<String, SandboxProcessRecord> {
        &self.sandboxes
    }

    pub fn audit_log(&self) -> &[AuditEvent] {
        &self.audit_log
    }

    pub fn register_sandbox(
        &mut self,
        sandbox_id: &str,
        isolation_policy: IsolationPolicy,
        pid: u32,
        now_ms: u64,
    ) -> Result<(), SandboxSpecError> {
        validate_identifier(sandbox_id, "沙箱标识")?;
        self.advance_clock(now_ms)?;
        if pid == 0 {
            return Err(SandboxSpecError::InvalidConfig(String::from(
                "沙箱操作系统进程编号必须大于 0",
            )));
        }
        if self.sandboxes.contains_key(sandbox_id) {
            return Err(SandboxSpecError::DuplicateSandbox(String::from(sandbox_id)));
        }
        if self.sandboxes.len() >= self.config.max_sandboxes {
            return Err(SandboxSpecError::CapacityExceeded {
                kind: String::from("沙箱进程实例"),
                limit: self.config.max_sandboxes,
            });
        }
        let record = SandboxProcessRecord {
            sandbox_id: String::from(sandbox_id),
            isolation_policy,
            pid,
            process_epoch: 1,
            state: SandboxLifecycleState::Starting,
            created_at_ms: now_ms,
            last_state_change_ms: now_ms,
            healthy_since_ms: None,
            plugins: BTreeMap::new(),
            telemetry: SandboxHealthTelemetry::new(now_ms),
            crash_timestamps_ms: Vec::new(),
            consecutive_crashes: 0,
            total_crashes: 0,
            total_restarts: 0,
            next_allowed_restart_ms: 0,
            quarantine_until_ms: None,
            pending_auto_restore: false,
            last_crash_reason: None,
        };
        self.sandboxes.insert(String::from(sandbox_id), record);
        self.push_audit(
            now_ms,
            sandbox_id,
            AuditEventKind::SandboxRegistered,
            format!("已注册进程外沙箱（进程号 {}，初始代次 1）", pid),
        );
        Ok(())
    }

    pub fn attach_plugin(
        &mut self,
        sandbox_id: &str,
        descriptor: PluginDescriptor,
        now_ms: u64,
    ) -> Result<(), SandboxSpecError> {
        validate_identifier(sandbox_id, "沙箱标识")?;
        validate_identifier(&descriptor.plugin_id, "插件标识")?;
        validate_identifier(&descriptor.track_id, "轨道标识")?;
        if descriptor.display_name.trim().is_empty() {
            return Err(SandboxSpecError::InvalidIdentifier(String::from(
                "插件显示名称不能为空",
            )));
        }
        self.advance_clock(now_ms)?;
        if self.plugin_to_sandbox.contains_key(&descriptor.plugin_id) {
            return Err(SandboxSpecError::DuplicatePlugin(descriptor.plugin_id));
        }
        let Some(sandbox) = self.sandboxes.get_mut(sandbox_id) else {
            return Err(SandboxSpecError::SandboxNotFound(String::from(sandbox_id)));
        };
        if sandbox.state == SandboxLifecycleState::Terminated {
            return Err(SandboxSpecError::InvalidStateTransition {
                sandbox_id: String::from(sandbox_id),
                from: sandbox.state,
                to: SandboxLifecycleState::Healthy,
            });
        }
        if sandbox.plugins.len() >= self.config.max_plugins_per_sandbox {
            return Err(SandboxSpecError::CapacityExceeded {
                kind: String::from("单沙箱插件实例"),
                limit: self.config.max_plugins_per_sandbox,
            });
        }
        let plugin_id = descriptor.plugin_id.clone();
        let initial_status = match sandbox.state {
            SandboxLifecycleState::Quarantined => PluginHealthStatus::Quarantined,
            SandboxLifecycleState::Bypassed
            | SandboxLifecycleState::Unresponsive
            | SandboxLifecycleState::Restarting => PluginHealthStatus::BypassedAuto,
            _ => PluginHealthStatus::Active,
        };
        let active_bypass_mode = match initial_status {
            PluginHealthStatus::BypassedAuto | PluginHealthStatus::Quarantined => {
                Some(self.config.bypass.mode_for_plugin(descriptor.is_instrument))
            }
            _ => None,
        };
        let runtime = PluginRuntimeRecord {
            descriptor,
            status: initial_status,
            active_bypass_mode,
            bypass_count: if active_bypass_mode.is_some() { 1 } else { 0 },
            last_state_change_ms: now_ms,
        };
        sandbox.plugins.insert(plugin_id.clone(), runtime);
        self.plugin_to_sandbox
            .insert(plugin_id.clone(), String::from(sandbox_id));
        self.push_audit(
            now_ms,
            sandbox_id,
            AuditEventKind::PluginAttached,
            format!("已挂载插件实例 {}", plugin_id),
        );
        Ok(())
    }

    pub fn detach_plugin(
        &mut self,
        sandbox_id: &str,
        plugin_id: &str,
        now_ms: u64,
    ) -> Result<PluginRuntimeRecord, SandboxSpecError> {
        self.advance_clock(now_ms)?;
        let Some(sandbox) = self.sandboxes.get_mut(sandbox_id) else {
            return Err(SandboxSpecError::SandboxNotFound(String::from(sandbox_id)));
        };
        let Some(removed) = sandbox.plugins.remove(plugin_id) else {
            return Err(SandboxSpecError::PluginNotFound(String::from(plugin_id)));
        };
        self.plugin_to_sandbox.remove(plugin_id);
        self.push_audit(
            now_ms,
            sandbox_id,
            AuditEventKind::PluginDetached,
            format!("已卸载插件实例 {}", plugin_id),
        );
        Ok(removed)
    }

    pub fn mark_sandbox_ready(
        &mut self,
        sandbox_id: &str,
        pid: u32,
        now_ms: u64,
    ) -> Result<Vec<SupervisorAction>, SandboxSpecError> {
        self.advance_clock(now_ms)?;
        if pid == 0 {
            return Err(SandboxSpecError::InvalidConfig(String::from(
                "就绪沙箱的进程编号必须大于 0",
            )));
        }
        let Some(sandbox) = self.sandboxes.get_mut(sandbox_id) else {
            return Err(SandboxSpecError::SandboxNotFound(String::from(sandbox_id)));
        };
        match sandbox.state {
            SandboxLifecycleState::Starting | SandboxLifecycleState::Restarting => {}
            other => {
                return Err(SandboxSpecError::InvalidStateTransition {
                    sandbox_id: String::from(sandbox_id),
                    from: other,
                    to: SandboxLifecycleState::Healthy,
                });
            }
        }
        let was_restarting = sandbox.state == SandboxLifecycleState::Restarting;
        sandbox.pid = pid;
        sandbox.state = SandboxLifecycleState::Healthy;
        sandbox.last_state_change_ms = now_ms;
        sandbox.healthy_since_ms = Some(now_ms);
        sandbox.telemetry.last_heartbeat_ms = now_ms;
        sandbox.telemetry.missed_heartbeats = 0;
        sandbox.telemetry.consecutive_healthy_beats = 0;
        sandbox.telemetry.consecutive_overruns = 0;
        sandbox.telemetry.last_sequence = 0;
        sandbox.quarantine_until_ms = None;

        let mut has_auto_bypassed = false;
        for plugin in sandbox.plugins.values_mut() {
            if plugin.status == PluginHealthStatus::BypassedAuto
                || plugin.status == PluginHealthStatus::Quarantined
            {
                if was_restarting {
                    plugin.status = PluginHealthStatus::Recovering;
                    plugin.last_state_change_ms = now_ms;
                    has_auto_bypassed = true;
                } else {
                    plugin.status = PluginHealthStatus::Active;
                    plugin.active_bypass_mode = None;
                    plugin.last_state_change_ms = now_ms;
                }
            }
        }
        sandbox.pending_auto_restore =
            was_restarting && has_auto_bypassed && self.config.bypass.auto_restore_after_recovery;
        let epoch = sandbox.process_epoch;
        self.push_audit(
            now_ms,
            sandbox_id,
            AuditEventKind::SandboxReady,
            format!("沙箱进程已就绪进入健康态（进程号 {}，代次 {}）", pid, epoch),
        );
        Ok(Vec::new())
    }

    pub fn record_heartbeat(
        &mut self,
        sample: HeartbeatSample,
    ) -> Result<Vec<SupervisorAction>, SandboxSpecError> {
        if sample.received_at_ms < sample.sent_at_ms {
            return Err(SandboxSpecError::InvalidConfig(String::from(
                "心跳接收时间不能早于发送时间",
            )));
        }
        self.advance_clock(sample.received_at_ms)?;
        let Some(sandbox) = self.sandboxes.get(&sample.sandbox_id) else {
            return Err(SandboxSpecError::SandboxNotFound(sample.sandbox_id));
        };
        match sandbox.state {
            SandboxLifecycleState::Healthy
            | SandboxLifecycleState::Degraded
            | SandboxLifecycleState::Unresponsive => {}
            other => {
                return Err(SandboxSpecError::InvalidStateTransition {
                    sandbox_id: sample.sandbox_id,
                    from: other,
                    to: SandboxLifecycleState::Healthy,
                });
            }
        }
        if sample.sequence <= sandbox.telemetry.last_sequence {
            return Err(SandboxSpecError::InvalidHeartbeatSequence {
                sandbox_id: sample.sandbox_id,
                last_seq: sandbox.telemetry.last_sequence,
                received_seq: sample.sequence,
            });
        }

        let rtt_ms = sample.received_at_ms.saturating_sub(sample.sent_at_ms);
        let rtt_cap = self.config.heartbeat.rtt_window_capacity;
        let degraded_rtt = self.config.heartbeat.degraded_rtt_threshold_ms;
        let recovery_beats = self.config.heartbeat.healthy_recovery_beats;
        let max_overruns = self.config.heartbeat.max_consecutive_audio_overruns;

        let mut actions = Vec::new();
        let mut audit_entries: Vec<(AuditEventKind, String)> = Vec::new();
        let mut trigger_overrun_crash: Option<u32> = None;

        if let Some(record) = self.sandboxes.get_mut(&sample.sandbox_id) {
            record.telemetry.last_sequence = sample.sequence;
            record.telemetry.last_heartbeat_ms = sample.received_at_ms;
            record.telemetry.missed_heartbeats = 0;
            record.telemetry.cpu_load_permille = sample.cpu_load_permille;
            record.telemetry.memory_rss_kib = sample.memory_rss_kib;
            record.telemetry.record_rtt(rtt_ms, rtt_cap);

            if sample.audio_callback_overruns > 0 {
                record.telemetry.consecutive_overruns = record
                    .telemetry
                    .consecutive_overruns
                    .saturating_add(sample.audio_callback_overruns);
            } else {
                record.telemetry.consecutive_overruns = 0;
            }

            if record.telemetry.consecutive_overruns >= max_overruns {
                trigger_overrun_crash = Some(record.telemetry.consecutive_overruns);
            } else if rtt_ms >= degraded_rtt {
                record.telemetry.consecutive_healthy_beats = 0;
                if record.state != SandboxLifecycleState::Degraded {
                    record.state = SandboxLifecycleState::Degraded;
                    record.last_state_change_ms = sample.received_at_ms;
                    record.healthy_since_ms = None;
                    let msg = format!(
                        "沙箱心跳往返延迟过高（{} 毫秒 >= 阈值 {} 毫秒），已标记为性能降级",
                        rtt_ms, degraded_rtt
                    );
                    audit_entries.push((AuditEventKind::HeartbeatDegraded, msg.clone()));
                    actions.push(SupervisorAction::EmitWarning {
                        sandbox_id: sample.sandbox_id.clone(),
                        message: msg,
                    });
                }
            } else {
                record.telemetry.consecutive_healthy_beats =
                    record.telemetry.consecutive_healthy_beats.saturating_add(1);
                if record.state == SandboxLifecycleState::Unresponsive {
                    record.state = SandboxLifecycleState::Degraded;
                    record.last_state_change_ms = sample.received_at_ms;
                    record.telemetry.consecutive_healthy_beats = 1;
                    audit_entries.push((
                        AuditEventKind::HeartbeatRecovered,
                        String::from("无响应沙箱恢复心跳响应，转入降级观察状态"),
                    ));
                } else if record.state == SandboxLifecycleState::Degraded
                    && record.telemetry.consecutive_healthy_beats >= recovery_beats
                {
                    record.state = SandboxLifecycleState::Healthy;
                    record.last_state_change_ms = sample.received_at_ms;
                    record.healthy_since_ms = Some(sample.received_at_ms);
                    audit_entries.push((
                        AuditEventKind::HeartbeatRecovered,
                        format!(
                            "连续 {} 次心跳正常（往返延迟 {} 毫秒），沙箱恢复健康运行",
                            recovery_beats, rtt_ms
                        ),
                    ));
                }
            }
        }

        for (kind, detail) in audit_entries {
            self.push_audit(sample.received_at_ms, &sample.sandbox_id, kind, detail);
        }

        if let Some(overruns) = trigger_overrun_crash {
            let crash_actions = self.report_crash(
                &sample.sandbox_id,
                CrashReason::AudioDeadlineOverrunBurst {
                    consecutive_overruns: overruns,
                },
                sample.received_at_ms,
            )?;
            actions.extend(crash_actions);
        }

        Ok(actions)
    }

    pub fn report_crash(
        &mut self,
        sandbox_id: &str,
        reason: CrashReason,
        now_ms: u64,
    ) -> Result<Vec<SupervisorAction>, SandboxSpecError> {
        self.advance_clock(now_ms)?;
        let Some(current_state) = self.sandboxes.get(sandbox_id).map(|s| s.state) else {
            return Err(SandboxSpecError::SandboxNotFound(String::from(sandbox_id)));
        };
        if current_state == SandboxLifecycleState::Terminated {
            return Err(SandboxSpecError::InvalidStateTransition {
                sandbox_id: String::from(sandbox_id),
                from: current_state,
                to: SandboxLifecycleState::Bypassed,
            });
        }

        let reason_text = reason.description_zh();
        self.push_audit(
            now_ms,
            sandbox_id,
            AuditEventKind::CrashDetected,
            format!("检测到沙箱故障：{}", reason_text),
        );

        let mut actions = Vec::new();
        let window_start = now_ms.saturating_sub(self.config.restart.sliding_window_ms);
        let max_restarts = self.config.restart.max_restarts_in_window;
        let auto_bypass = self.config.bypass.auto_bypass_on_crash;
        let quarantine_cooldown = self.config.restart.quarantine_cooldown_ms;

        let mut bypass_audits: Vec<String> = Vec::new();
        let mut entered_quarantine: Option<(u64, u32)> = None;
        let mut scheduled_restart: Option<(u64, u64, u64)> = None;

        if let Some(sandbox) = self.sandboxes.get_mut(sandbox_id) {
            sandbox.crash_timestamps_ms.retain(|ts| *ts >= window_start);
            sandbox.crash_timestamps_ms.push(now_ms);
            sandbox.total_crashes = sandbox.total_crashes.saturating_add(1);
            sandbox.consecutive_crashes = sandbox.consecutive_crashes.saturating_add(1);
            sandbox.healthy_since_ms = None;
            sandbox.pending_auto_restore = false;
            sandbox.last_crash_reason = Some(reason);
            sandbox.last_state_change_ms = now_ms;

            let crashes_in_window = sandbox.crash_timestamps_ms.len() as u32;
            let over_limit = crashes_in_window > max_restarts;

            for (plugin_id, plugin) in sandbox.plugins.iter_mut() {
                if plugin.status == PluginHealthStatus::BypassedManual {
                    continue;
                }
                if over_limit {
                    let mode = self
                        .config
                        .bypass
                        .mode_for_plugin(plugin.descriptor.is_instrument);
                    plugin.status = PluginHealthStatus::Quarantined;
                    plugin.active_bypass_mode = Some(mode);
                    plugin.bypass_count = plugin.bypass_count.saturating_add(1);
                    plugin.last_state_change_ms = now_ms;
                    actions.push(SupervisorAction::BypassPlugin {
                        sandbox_id: String::from(sandbox_id),
                        plugin_id: plugin_id.clone(),
                        mode,
                        reason: format!("沙箱触发重启限流隔离：{}", reason_text),
                    });
                    bypass_audits.push(format!("插件 {} 已随沙箱隔离自动旁路", plugin_id));
                } else if auto_bypass && plugin.status != PluginHealthStatus::BypassedAuto {
                    let mode = self
                        .config
                        .bypass
                        .mode_for_plugin(plugin.descriptor.is_instrument);
                    plugin.status = PluginHealthStatus::BypassedAuto;
                    plugin.active_bypass_mode = Some(mode);
                    plugin.bypass_count = plugin.bypass_count.saturating_add(1);
                    plugin.last_state_change_ms = now_ms;
                    actions.push(SupervisorAction::BypassPlugin {
                        sandbox_id: String::from(sandbox_id),
                        plugin_id: plugin_id.clone(),
                        mode,
                        reason: reason_text.clone(),
                    });
                    bypass_audits.push(format!("插件 {} 已自动旁路降级", plugin_id));
                }
            }

            if over_limit {
                let until_ms = now_ms.saturating_add(quarantine_cooldown);
                sandbox.state = SandboxLifecycleState::Quarantined;
                sandbox.quarantine_until_ms = Some(until_ms);
                sandbox.next_allowed_restart_ms = until_ms;
                entered_quarantine = Some((until_ms, crashes_in_window));
            } else {
                let backoff_ms = self
                    .config
                    .restart
                    .compute_backoff_ms(sandbox.consecutive_crashes);
                let earliest_at_ms = now_ms.saturating_add(backoff_ms);
                sandbox.state = SandboxLifecycleState::Bypassed;
                sandbox.next_allowed_restart_ms = earliest_at_ms;
                scheduled_restart = Some((
                    sandbox.process_epoch.saturating_add(1),
                    earliest_at_ms,
                    backoff_ms,
                ));
            }
        }

        for msg in bypass_audits {
            self.push_audit(now_ms, sandbox_id, AuditEventKind::AutoBypassTriggered, msg);
        }

        if let Some((until_ms, crashes_in_window)) = entered_quarantine {
            self.push_audit(
                now_ms,
                sandbox_id,
                AuditEventKind::QuarantineEntered,
                format!(
                    "滑动窗口内崩溃 {} 次超过限流上限 {}，进入隔离冷却至 {} 毫秒",
                    crashes_in_window, max_restarts, until_ms
                ),
            );
            actions.push(SupervisorAction::EnterQuarantine {
                sandbox_id: String::from(sandbox_id),
                until_ms,
                crashes_in_window,
            });
        } else if let Some((next_epoch, earliest_at_ms, backoff_ms)) = scheduled_restart {
            self.push_audit(
                now_ms,
                sandbox_id,
                AuditEventKind::RestartScheduled,
                format!(
                    "已排期重启至代次 {}，退避 {} 毫秒（最早启动时刻 {} 毫秒）",
                    next_epoch, backoff_ms, earliest_at_ms
                ),
            );
            actions.push(SupervisorAction::ScheduleRestart {
                sandbox_id: String::from(sandbox_id),
                next_epoch,
                earliest_at_ms,
                backoff_ms,
            });
        }

        Ok(actions)
    }

    pub fn tick(&mut self, now_ms: u64) -> Result<Vec<SupervisorAction>, SandboxSpecError> {
        self.advance_clock(now_ms)?;
        let mut actions = Vec::new();
        let sandbox_ids: Vec<String> = self.sandboxes.keys().cloned().collect();

        let timeout_ms = self.config.heartbeat.heartbeat_timeout_ms;
        let max_missed = self.config.heartbeat.max_missed_heartbeats;
        let auto_bypass_unresp = self.config.bypass.auto_bypass_on_unresponsive;
        let stable_reset_ms = self.config.restart.stable_uptime_reset_ms;
        let restore_window_ms = self.config.bypass.restore_stability_window_ms;
        let preserve_snapshot = self.config.bypass.preserve_plugin_state_snapshot;

        let mut timed_out_crashes: Vec<(String, u32, u64)> = Vec::new();
        let mut due_restart_candidates: Vec<String> = Vec::new();
        let mut active_restarting_count: usize = self
            .sandboxes
            .values()
            .filter(|s| s.state == SandboxLifecycleState::Restarting)
            .count();

        for id in &sandbox_ids {
            let mut local_audits: Vec<(AuditEventKind, String)> = Vec::new();
            if let Some(sandbox) = self.sandboxes.get_mut(id) {
                match sandbox.state {
                    SandboxLifecycleState::Healthy
                    | SandboxLifecycleState::Degraded
                    | SandboxLifecycleState::Unresponsive => {
                        let silent_ms = now_ms.saturating_sub(sandbox.telemetry.last_heartbeat_ms);
                        if silent_ms >= timeout_ms {
                            let missed = (silent_ms / timeout_ms) as u32;
                            if missed > sandbox.telemetry.missed_heartbeats {
                                sandbox.telemetry.missed_heartbeats = missed;
                                sandbox.telemetry.consecutive_healthy_beats = 0;
                                local_audits.push((
                                    AuditEventKind::HeartbeatMissed,
                                    format!(
                                        "沙箱心跳丢失累计 {} 次（静默 {} 毫秒）",
                                        missed, silent_ms
                                    ),
                                ));
                            }
                            if missed >= max_missed {
                                timed_out_crashes.push((id.clone(), missed, silent_ms));
                            } else if sandbox.state != SandboxLifecycleState::Unresponsive {
                                sandbox.state = SandboxLifecycleState::Unresponsive;
                                sandbox.last_state_change_ms = now_ms;
                                sandbox.healthy_since_ms = None;
                                if auto_bypass_unresp {
                                    for (plugin_id, plugin) in sandbox.plugins.iter_mut() {
                                        if plugin.status == PluginHealthStatus::Active
                                            || plugin.status == PluginHealthStatus::Recovering
                                        {
                                            let mode = self
                                                .config
                                                .bypass
                                                .mode_for_plugin(plugin.descriptor.is_instrument);
                                            plugin.status = PluginHealthStatus::BypassedAuto;
                                            plugin.active_bypass_mode = Some(mode);
                                            plugin.bypass_count =
                                                plugin.bypass_count.saturating_add(1);
                                            plugin.last_state_change_ms = now_ms;
                                            actions.push(SupervisorAction::BypassPlugin {
                                                sandbox_id: id.clone(),
                                                plugin_id: plugin_id.clone(),
                                                mode,
                                                reason: format!(
                                                    "沙箱心跳超时无响应（静默 {} 毫秒）",
                                                    silent_ms
                                                ),
                                            });
                                            local_audits.push((
                                                AuditEventKind::AutoBypassTriggered,
                                                format!("插件 {} 因沙箱无响应自动旁路", plugin_id),
                                            ));
                                        }
                                    }
                                }
                            }
                        } else if sandbox.state == SandboxLifecycleState::Healthy
                            && let Some(healthy_since) = sandbox.healthy_since_ms
                        {
                            let uptime = now_ms.saturating_sub(healthy_since);
                            if sandbox.consecutive_crashes > 0 && uptime >= stable_reset_ms {
                                sandbox.consecutive_crashes = 0;
                            }
                            if sandbox.pending_auto_restore && uptime >= restore_window_ms {
                                let mut restored_any = false;
                                for (plugin_id, plugin) in sandbox.plugins.iter_mut() {
                                    if plugin.status == PluginHealthStatus::Recovering {
                                        plugin.status = PluginHealthStatus::Active;
                                        plugin.active_bypass_mode = None;
                                        plugin.last_state_change_ms = now_ms;
                                        let use_snapshot = preserve_snapshot
                                            && plugin.descriptor.has_state_snapshot;
                                        actions.push(SupervisorAction::RestorePlugin {
                                            sandbox_id: id.clone(),
                                            plugin_id: plugin_id.clone(),
                                            restore_snapshot: use_snapshot,
                                        });
                                        local_audits.push((
                                            AuditEventKind::PluginRestored,
                                            format!(
                                                "稳定运行 {} 毫秒后自动恢复插件 {}",
                                                uptime, plugin_id
                                            ),
                                        ));
                                        restored_any = true;
                                    }
                                }
                                if restored_any {
                                    sandbox.pending_auto_restore = false;
                                }
                            }
                        }
                    }
                    SandboxLifecycleState::Bypassed => {
                        if now_ms >= sandbox.next_allowed_restart_ms {
                            due_restart_candidates.push(id.clone());
                        }
                    }
                    SandboxLifecycleState::Quarantined => {
                        if let Some(until_ms) = sandbox.quarantine_until_ms
                            && now_ms >= until_ms
                        {
                            sandbox.quarantine_until_ms = None;
                            sandbox.crash_timestamps_ms.clear();
                            sandbox.consecutive_crashes = 0;
                            sandbox.state = SandboxLifecycleState::Bypassed;
                            sandbox.last_state_change_ms = now_ms;
                            sandbox.next_allowed_restart_ms = now_ms;
                            local_audits.push((
                                AuditEventKind::QuarantineReleased,
                                String::from("隔离冷却窗口期满，沙箱已解除限流并排队重启"),
                            ));
                            due_restart_candidates.push(id.clone());
                        }
                    }
                    SandboxLifecycleState::Starting
                    | SandboxLifecycleState::Restarting
                    | SandboxLifecycleState::Terminated => {}
                }
            }
            for (kind, detail) in local_audits {
                self.push_audit(now_ms, id, kind, detail);
            }
        }

        for (id, missed, silent_ms) in timed_out_crashes {
            let crash_actions = self.report_crash(
                &id,
                CrashReason::HeartbeatTimeout {
                    missed_beats: missed,
                    silent_ms,
                },
                now_ms,
            )?;
            actions.extend(crash_actions);
        }

        let max_concurrent = self.config.restart.max_global_concurrent_restarts;
        for id in due_restart_candidates {
            if active_restarting_count >= max_concurrent {
                actions.push(SupervisorAction::EmitWarning {
                    sandbox_id: id.clone(),
                    message: format!(
                        "全局并发重启槽位已满（上限 {}），沙箱 {} 延后至下一周期启动",
                        max_concurrent, id
                    ),
                });
                continue;
            }
            let mut launched_epoch: Option<u64> = None;
            if let Some(sandbox) = self.sandboxes.get_mut(&id)
                && sandbox.state == SandboxLifecycleState::Bypassed
            {
                sandbox.process_epoch = sandbox.process_epoch.saturating_add(1);
                sandbox.total_restarts = sandbox.total_restarts.saturating_add(1);
                sandbox.state = SandboxLifecycleState::Restarting;
                sandbox.last_state_change_ms = now_ms;
                sandbox.telemetry.missed_heartbeats = 0;
                sandbox.telemetry.consecutive_healthy_beats = 0;
                sandbox.telemetry.consecutive_overruns = 0;
                launched_epoch = Some(sandbox.process_epoch);
                active_restarting_count += 1;
            }
            if let Some(new_epoch) = launched_epoch {
                self.push_audit(
                    now_ms,
                    &id,
                    AuditEventKind::RestartLaunched,
                    format!("已触发沙箱进程重启（新代次 {}）", new_epoch),
                );
                actions.push(SupervisorAction::LaunchRestart {
                    sandbox_id: id,
                    new_epoch,
                });
            }
        }

        Ok(actions)
    }

    pub fn manual_bypass_plugin(
        &mut self,
        sandbox_id: &str,
        plugin_id: &str,
        mode: BypassMode,
        now_ms: u64,
    ) -> Result<SupervisorAction, SandboxSpecError> {
        validate_bypass_mode(mode, "手动旁路模式")?;
        self.advance_clock(now_ms)?;
        let Some(sandbox) = self.sandboxes.get_mut(sandbox_id) else {
            return Err(SandboxSpecError::SandboxNotFound(String::from(sandbox_id)));
        };
        let Some(plugin) = sandbox.plugins.get_mut(plugin_id) else {
            return Err(SandboxSpecError::PluginNotFound(String::from(plugin_id)));
        };
        plugin.status = PluginHealthStatus::BypassedManual;
        plugin.active_bypass_mode = Some(mode);
        plugin.bypass_count = plugin.bypass_count.saturating_add(1);
        plugin.last_state_change_ms = now_ms;
        self.push_audit(
            now_ms,
            sandbox_id,
            AuditEventKind::ManualBypassChanged,
            format!("用户手动旁路插件 {}", plugin_id),
        );
        Ok(SupervisorAction::BypassPlugin {
            sandbox_id: String::from(sandbox_id),
            plugin_id: String::from(plugin_id),
            mode,
            reason: String::from("用户手动旁路"),
        })
    }

    pub fn manual_restore_plugin(
        &mut self,
        sandbox_id: &str,
        plugin_id: &str,
        now_ms: u64,
    ) -> Result<SupervisorAction, SandboxSpecError> {
        self.advance_clock(now_ms)?;
        let Some(sandbox) = self.sandboxes.get_mut(sandbox_id) else {
            return Err(SandboxSpecError::SandboxNotFound(String::from(sandbox_id)));
        };
        if sandbox.state != SandboxLifecycleState::Healthy
            && sandbox.state != SandboxLifecycleState::Degraded
        {
            return Err(SandboxSpecError::InvalidStateTransition {
                sandbox_id: String::from(sandbox_id),
                from: sandbox.state,
                to: SandboxLifecycleState::Healthy,
            });
        }
        let Some(plugin) = sandbox.plugins.get_mut(plugin_id) else {
            return Err(SandboxSpecError::PluginNotFound(String::from(plugin_id)));
        };
        plugin.status = PluginHealthStatus::Active;
        plugin.active_bypass_mode = None;
        plugin.last_state_change_ms = now_ms;
        let restore_snapshot = self.config.bypass.preserve_plugin_state_snapshot
            && plugin.descriptor.has_state_snapshot;
        self.push_audit(
            now_ms,
            sandbox_id,
            AuditEventKind::ManualBypassChanged,
            format!("用户手动恢复插件 {}", plugin_id),
        );
        Ok(SupervisorAction::RestorePlugin {
            sandbox_id: String::from(sandbox_id),
            plugin_id: String::from(plugin_id),
            restore_snapshot,
        })
    }

    pub fn manual_unquarantine_and_restart(
        &mut self,
        sandbox_id: &str,
        now_ms: u64,
    ) -> Result<Vec<SupervisorAction>, SandboxSpecError> {
        self.advance_clock(now_ms)?;
        let active_restarting = self
            .sandboxes
            .values()
            .filter(|s| s.state == SandboxLifecycleState::Restarting)
            .count();
        let Some(sandbox) = self.sandboxes.get_mut(sandbox_id) else {
            return Err(SandboxSpecError::SandboxNotFound(String::from(sandbox_id)));
        };
        if sandbox.state != SandboxLifecycleState::Quarantined {
            return Err(SandboxSpecError::InvalidStateTransition {
                sandbox_id: String::from(sandbox_id),
                from: sandbox.state,
                to: SandboxLifecycleState::Restarting,
            });
        }
        sandbox.quarantine_until_ms = None;
        sandbox.crash_timestamps_ms.clear();
        sandbox.consecutive_crashes = 0;
        sandbox.last_state_change_ms = now_ms;
        let mut actions = Vec::new();
        if active_restarting < self.config.restart.max_global_concurrent_restarts {
            sandbox.process_epoch = sandbox.process_epoch.saturating_add(1);
            sandbox.total_restarts = sandbox.total_restarts.saturating_add(1);
            sandbox.state = SandboxLifecycleState::Restarting;
            let new_epoch = sandbox.process_epoch;
            self.push_audit(
                now_ms,
                sandbox_id,
                AuditEventKind::QuarantineReleased,
                format!("人工解除限流隔离并立即重启至代次 {}", new_epoch),
            );
            actions.push(SupervisorAction::LaunchRestart {
                sandbox_id: String::from(sandbox_id),
                new_epoch,
            });
        } else {
            sandbox.state = SandboxLifecycleState::Bypassed;
            sandbox.next_allowed_restart_ms = now_ms;
            let next_epoch = sandbox.process_epoch.saturating_add(1);
            self.push_audit(
                now_ms,
                sandbox_id,
                AuditEventKind::QuarantineReleased,
                String::from("人工解除限流隔离，因并发槽位已满暂入队等待重启"),
            );
            actions.push(SupervisorAction::ScheduleRestart {
                sandbox_id: String::from(sandbox_id),
                next_epoch,
                earliest_at_ms: now_ms,
                backoff_ms: 0,
            });
        }
        Ok(actions)
    }

    pub fn terminate_sandbox(
        &mut self,
        sandbox_id: &str,
        now_ms: u64,
    ) -> Result<(), SandboxSpecError> {
        self.advance_clock(now_ms)?;
        let Some(sandbox) = self.sandboxes.get_mut(sandbox_id) else {
            return Err(SandboxSpecError::SandboxNotFound(String::from(sandbox_id)));
        };
        sandbox.state = SandboxLifecycleState::Terminated;
        sandbox.last_state_change_ms = now_ms;
        sandbox.healthy_since_ms = None;
        sandbox.pending_auto_restore = false;
        let plugin_ids: Vec<String> = sandbox.plugins.keys().cloned().collect();
        for pid in &plugin_ids {
            self.plugin_to_sandbox.remove(pid);
        }
        sandbox.plugins.clear();
        self.push_audit(
            now_ms,
            sandbox_id,
            AuditEventKind::SandboxTerminated,
            String::from("沙箱进程已安全终止并释放全部绑定插件"),
        );
        Ok(())
    }

    pub fn restart_quota_snapshot(
        &self,
        sandbox_id: &str,
        now_ms: u64,
    ) -> Result<RestartQuotaSnapshot, SandboxSpecError> {
        let Some(sandbox) = self.sandboxes.get(sandbox_id) else {
            return Err(SandboxSpecError::SandboxNotFound(String::from(sandbox_id)));
        };
        let window_start = now_ms.saturating_sub(self.config.restart.sliding_window_ms);
        let crashes_in_window = sandbox
            .crash_timestamps_ms
            .iter()
            .filter(|ts| **ts >= window_start)
            .count() as u32;
        let remaining_quota = self
            .config
            .restart
            .max_restarts_in_window
            .saturating_sub(crashes_in_window);
        Ok(RestartQuotaSnapshot {
            sandbox_id: sandbox.sandbox_id.clone(),
            crashes_in_window,
            remaining_quota,
            consecutive_crashes: sandbox.consecutive_crashes,
            next_allowed_restart_ms: sandbox.next_allowed_restart_ms,
            quarantine_until_ms: sandbox.quarantine_until_ms,
            total_restarts: sandbox.total_restarts,
            total_crashes: sandbox.total_crashes,
        })
    }

    pub fn affected_tracks(&self) -> BTreeSet<String> {
        let mut tracks = BTreeSet::new();
        for sandbox in self.sandboxes.values() {
            for plugin in sandbox.plugins.values() {
                if plugin.status != PluginHealthStatus::Active {
                    tracks.insert(plugin.descriptor.track_id.clone());
                }
            }
        }
        tracks
    }

    pub fn state_fingerprint(&self) -> String {
        let mut hash: u64 = 0xcbf29ce484222325;
        fnv1a_update(&mut hash, &self.last_clock_ms.to_le_bytes());
        for (id, sandbox) in &self.sandboxes {
            fnv1a_update(&mut hash, id.as_bytes());
            fnv1a_update(&mut hash, &[sandbox.state as u8]);
            fnv1a_update(&mut hash, &sandbox.process_epoch.to_le_bytes());
            fnv1a_update(&mut hash, &sandbox.total_crashes.to_le_bytes());
            fnv1a_update(&mut hash, &sandbox.total_restarts.to_le_bytes());
            for (pid, plugin) in &sandbox.plugins {
                fnv1a_update(&mut hash, pid.as_bytes());
                fnv1a_update(&mut hash, &[plugin.status as u8]);
                fnv1a_update(&mut hash, &plugin.bypass_count.to_le_bytes());
            }
        }
        format!("oop-hb-v1:{:016x}", hash)
    }

    pub fn summary(&self) -> SupervisorSummary {
        let mut healthy = 0;
        let mut degraded = 0;
        let mut unresponsive = 0;
        let mut bypassed = 0;
        let mut restarting = 0;
        let mut quarantined = 0;
        let mut terminated = 0;
        let mut active_plugins = 0;
        let mut bypassed_plugins = 0;
        let mut quarantined_plugins = 0;
        let mut total_crashes: u32 = 0;
        let mut total_restarts: u32 = 0;

        for sandbox in self.sandboxes.values() {
            match sandbox.state {
                SandboxLifecycleState::Healthy => healthy += 1,
                SandboxLifecycleState::Degraded => degraded += 1,
                SandboxLifecycleState::Unresponsive => unresponsive += 1,
                SandboxLifecycleState::Bypassed => bypassed += 1,
                SandboxLifecycleState::Restarting => restarting += 1,
                SandboxLifecycleState::Quarantined => quarantined += 1,
                SandboxLifecycleState::Terminated => terminated += 1,
                SandboxLifecycleState::Starting => {}
            }
            total_crashes = total_crashes.saturating_add(sandbox.total_crashes);
            total_restarts = total_restarts.saturating_add(sandbox.total_restarts);
            for plugin in sandbox.plugins.values() {
                match plugin.status {
                    PluginHealthStatus::Active => active_plugins += 1,
                    PluginHealthStatus::BypassedAuto
                    | PluginHealthStatus::BypassedManual
                    | PluginHealthStatus::Recovering => bypassed_plugins += 1,
                    PluginHealthStatus::Quarantined => quarantined_plugins += 1,
                }
            }
        }

        SupervisorSummary {
            total_sandboxes: self.sandboxes.len(),
            healthy_sandboxes: healthy,
            degraded_sandboxes: degraded,
            unresponsive_sandboxes: unresponsive,
            bypassed_sandboxes: bypassed,
            restarting_sandboxes: restarting,
            quarantined_sandboxes: quarantined,
            terminated_sandboxes: terminated,
            active_plugins,
            bypassed_plugins,
            quarantined_plugins,
            total_crashes,
            total_restarts,
            fingerprint: self.state_fingerprint(),
        }
    }

    fn advance_clock(&mut self, now_ms: u64) -> Result<(), SandboxSpecError> {
        if now_ms < self.last_clock_ms {
            return Err(SandboxSpecError::TimeRegression {
                current_ms: self.last_clock_ms,
                provided_ms: now_ms,
            });
        }
        self.last_clock_ms = now_ms;
        Ok(())
    }

    fn push_audit(
        &mut self,
        timestamp_ms: u64,
        sandbox_id: &str,
        kind: AuditEventKind,
        detail_zh: String,
    ) {
        if self.audit_log.len() >= self.config.max_audit_events && !self.audit_log.is_empty() {
            self.audit_log.remove(0);
        }
        let event = AuditEvent {
            event_id: self.next_audit_id,
            timestamp_ms,
            sandbox_id: String::from(sandbox_id),
            kind,
            detail_zh,
        };
        self.next_audit_id = self.next_audit_id.saturating_add(1);
        self.audit_log.push(event);
    }
}

fn validate_identifier(id: &str, label: &str) -> Result<(), SandboxSpecError> {
    if id.is_empty() || id.len() > 128 {
        return Err(SandboxSpecError::InvalidIdentifier(format!(
            "{}长度必须在 1 至 128 字节之间",
            label
        )));
    }
    if !id
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.' || b == b':')
    {
        return Err(SandboxSpecError::InvalidIdentifier(format!(
            "{}仅允许 ASCII 字母、数字及 - _ . : 字符：{}",
            label, id
        )));
    }
    Ok(())
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= b as u64;
        *hash = hash.wrapping_mul(0x100000001b3);
    }
}

#[cfg(test)]
mod tests;

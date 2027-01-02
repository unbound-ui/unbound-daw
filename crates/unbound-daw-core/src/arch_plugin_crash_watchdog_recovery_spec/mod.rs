use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::f64::consts::PI;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginHealthState {
    Healthy,
    Degraded,
    Unresponsive,
    Crashed,
    Quarantined,
}

impl PluginHealthState {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Healthy => "健康运行",
            Self::Degraded => "性能降级",
            Self::Unresponsive => "无响应",
            Self::Crashed => "已崩溃",
            Self::Quarantined => "永久隔离",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrashFaultKind {
    ProcessAbort,
    SignalFault,
    HeartbeatTimeout,
    AudioCallbackDeadlock,
    StateRestoreFailure,
    InvalidAudioOutput,
}

impl CrashFaultKind {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::ProcessAbort => "进程异常终止",
            Self::SignalFault => "非法信号故障",
            Self::HeartbeatTimeout => "心跳持续超时",
            Self::AudioCallbackDeadlock => "音频处理回调死锁",
            Self::StateRestoreFailure => "状态快照恢复失败",
            Self::InvalidAudioOutput => "非法浮点音频输出",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FadeCurveKind {
    Linear,
    RaisedCosine,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WatchdogError {
    InvalidConfig {
        field: &'static str,
        detail: String,
    },
    EmptyPluginId,
    PluginAlreadyRegistered {
        plugin_id: String,
    },
    PluginNotFound {
        plugin_id: String,
    },
    PluginBlacklisted {
        plugin_id: String,
        reason: String,
    },
    TimestampRegression {
        plugin_id: String,
        last_ms: u64,
        given_ms: u64,
    },
    InvalidParameterValue {
        param_key: String,
    },
    SnapshotRejectedWhileUnhealthy {
        plugin_id: String,
        state: PluginHealthState,
    },
    NoValidSnapshotAvailable {
        plugin_id: String,
    },
    RestartNotScheduled {
        plugin_id: String,
    },
    RestartBackoffNotElapsed {
        plugin_id: String,
        now_ms: u64,
        scheduled_at_ms: u64,
    },
    EmptyAudioBlock,
}

impl fmt::Display for WatchdogError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig { field, detail } => {
                write!(f, "看门狗配置非法（字段 {field}）：{detail}")
            }
            Self::EmptyPluginId => write!(f, "插件标识不能为空"),
            Self::PluginAlreadyRegistered { plugin_id } => {
                write!(f, "插件已注册，无法重复登记：{plugin_id}")
            }
            Self::PluginNotFound { plugin_id } => {
                write!(f, "未找到已登记的插件：{plugin_id}")
            }
            Self::PluginBlacklisted { plugin_id, reason } => {
                write!(
                    f,
                    "插件已被永久隔离列入黑名单，禁止自动加载或重启（{plugin_id}）：{reason}"
                )
            }
            Self::TimestampRegression {
                plugin_id,
                last_ms,
                given_ms,
            } => write!(
                f,
                "插件 {plugin_id} 时间戳回退：上次记录 {last_ms} 毫秒，当前传入 {given_ms} 毫秒"
            ),
            Self::InvalidParameterValue { param_key } => {
                write!(f, "插件参数值非法（包含非有限浮点数）：{param_key}")
            }
            Self::SnapshotRejectedWhileUnhealthy { plugin_id, state } => write!(
                f,
                "插件 {plugin_id} 当前处于{}状态，拒绝采集已知良好状态快照",
                state.label_zh()
            ),
            Self::NoValidSnapshotAvailable { plugin_id } => {
                write!(f, "插件 {plugin_id} 缺少完整可用的最近已知良好状态快照")
            }
            Self::RestartNotScheduled { plugin_id } => {
                write!(f, "插件 {plugin_id} 当前没有待执行的自动重启计划")
            }
            Self::RestartBackoffNotElapsed {
                plugin_id,
                now_ms,
                scheduled_at_ms,
            } => write!(
                f,
                "插件 {plugin_id} 尚处于指数退避冷却期：当前 {now_ms} 毫秒，计划重启时间 {scheduled_at_ms} 毫秒"
            ),
            Self::EmptyAudioBlock => write!(f, "淡入保护音频缓冲区不能为空"),
        }
    }
}

impl Error for WatchdogError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatchdogConfig {
    pub degraded_heartbeat_ms: u64,
    pub heartbeat_timeout_ms: u64,
    pub max_missed_heartbeats: u32,
    pub degraded_process_us: u64,
    pub process_timeout_us: u64,
    pub max_consecutive_process_timeouts: u32,
    pub crash_window_ms: u64,
    pub quarantine_crash_threshold: u32,
    pub base_backoff_ms: u64,
    pub max_backoff_ms: u64,
    pub backoff_multiplier: u32,
    pub max_restart_attempts: u32,
    pub max_snapshot_history: usize,
    pub fade_in_duration_ms: u32,
    pub sample_rate_hz: u32,
    pub fade_curve: FadeCurveKind,
}

impl WatchdogConfig {
    pub fn default_studio() -> Self {
        Self {
            degraded_heartbeat_ms: 250,
            heartbeat_timeout_ms: 1_000,
            max_missed_heartbeats: 3,
            degraded_process_us: 4_000,
            process_timeout_us: 12_000,
            max_consecutive_process_timeouts: 3,
            crash_window_ms: 60_000,
            quarantine_crash_threshold: 3,
            base_backoff_ms: 500,
            max_backoff_ms: 8_000,
            backoff_multiplier: 2,
            max_restart_attempts: 4,
            max_snapshot_history: 8,
            fade_in_duration_ms: 20,
            sample_rate_hz: 48_000,
            fade_curve: FadeCurveKind::RaisedCosine,
        }
    }

    pub fn validate(&self) -> Result<(), WatchdogError> {
        if self.degraded_heartbeat_ms == 0 {
            return Err(WatchdogError::InvalidConfig {
                field: "degraded_heartbeat_ms",
                detail: String::from("心跳降级阈值必须大于零"),
            });
        }
        if self.heartbeat_timeout_ms <= self.degraded_heartbeat_ms {
            return Err(WatchdogError::InvalidConfig {
                field: "heartbeat_timeout_ms",
                detail: String::from("心跳超时阈值必须严格大于心跳降级阈值"),
            });
        }
        if self.max_missed_heartbeats == 0 {
            return Err(WatchdogError::InvalidConfig {
                field: "max_missed_heartbeats",
                detail: String::from("允许连续丢失心跳次数必须大于零"),
            });
        }
        if self.degraded_process_us == 0 {
            return Err(WatchdogError::InvalidConfig {
                field: "degraded_process_us",
                detail: String::from("音频处理降级耗时阈值必须大于零"),
            });
        }
        if self.process_timeout_us <= self.degraded_process_us {
            return Err(WatchdogError::InvalidConfig {
                field: "process_timeout_us",
                detail: String::from("音频处理超时阈值必须严格大于降级耗时阈值"),
            });
        }
        if self.max_consecutive_process_timeouts == 0 {
            return Err(WatchdogError::InvalidConfig {
                field: "max_consecutive_process_timeouts",
                detail: String::from("允许连续处理超时次数必须大于零"),
            });
        }
        if self.crash_window_ms == 0 {
            return Err(WatchdogError::InvalidConfig {
                field: "crash_window_ms",
                detail: String::from("滑动崩溃统计窗口时长必须大于零"),
            });
        }
        if self.quarantine_crash_threshold == 0 {
            return Err(WatchdogError::InvalidConfig {
                field: "quarantine_crash_threshold",
                detail: String::from("永久隔离崩溃次数阈值必须大于零"),
            });
        }
        if self.base_backoff_ms == 0 {
            return Err(WatchdogError::InvalidConfig {
                field: "base_backoff_ms",
                detail: String::from("基础指数退避时长必须大于零"),
            });
        }
        if self.max_backoff_ms < self.base_backoff_ms {
            return Err(WatchdogError::InvalidConfig {
                field: "max_backoff_ms",
                detail: String::from("最大退避时长不能小于基础退避时长"),
            });
        }
        if self.backoff_multiplier < 2 {
            return Err(WatchdogError::InvalidConfig {
                field: "backoff_multiplier",
                detail: String::from("指数退避倍率必须至少为二"),
            });
        }
        if self.max_restart_attempts == 0 {
            return Err(WatchdogError::InvalidConfig {
                field: "max_restart_attempts",
                detail: String::from("最大自动重启尝试次数必须大于零"),
            });
        }
        if self.max_snapshot_history == 0 {
            return Err(WatchdogError::InvalidConfig {
                field: "max_snapshot_history",
                detail: String::from("状态快照历史容量必须大于零"),
            });
        }
        if self.fade_in_duration_ms == 0 {
            return Err(WatchdogError::InvalidConfig {
                field: "fade_in_duration_ms",
                detail: String::from("静音平滑淡入防爆音时长必须大于零"),
            });
        }
        if self.sample_rate_hz == 0 {
            return Err(WatchdogError::InvalidConfig {
                field: "sample_rate_hz",
                detail: String::from("音频采样率必须大于零"),
            });
        }
        Ok(())
    }

    pub fn compute_backoff_delay_ms(&self, attempt: u32) -> u64 {
        let exponent = attempt.saturating_sub(1);
        let mut delay = self.base_backoff_ms;
        let mult = u64::from(self.backoff_multiplier);
        for _ in 0..exponent {
            delay = delay.saturating_mul(mult);
            if delay >= self.max_backoff_ms {
                return self.max_backoff_ms;
            }
        }
        delay.min(self.max_backoff_ms)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginDescriptor {
    pub plugin_id: String,
    pub plugin_name: String,
    pub vendor: String,
    pub version: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HealthTransitionRecord {
    pub timestamp_ms: u64,
    pub from_state: PluginHealthState,
    pub to_state: PluginHealthState,
    pub reason_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrashEventRecord {
    pub timestamp_ms: u64,
    pub fault_kind: CrashFaultKind,
    pub detail_zh: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RestartSchedule {
    pub attempt: u32,
    pub scheduled_at_ms: u64,
    pub delay_ms: u64,
}

impl RestartSchedule {
    pub fn is_ready(&self, now_ms: u64) -> bool {
        now_ms >= self.scheduled_at_ms
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParameterSnapshot {
    pub snapshot_id: u64,
    pub captured_at_ms: u64,
    pub preset_name: String,
    pub parameters: BTreeMap<String, f64>,
    pub bypass: bool,
    pub checksum: u64,
}

impl ParameterSnapshot {
    pub fn compute_checksum(
        preset_name: &str,
        parameters: &BTreeMap<String, f64>,
        bypass: bool,
    ) -> u64 {
        let mut hash: u64 = 0xcbf29ce484222325;
        let prime: u64 = 0x100000001b3;
        for byte in preset_name.as_bytes() {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(prime);
        }
        hash ^= u64::from(u8::from(bypass));
        hash = hash.wrapping_mul(prime);
        for (key, value) in parameters {
            for byte in key.as_bytes() {
                hash ^= u64::from(*byte);
                hash = hash.wrapping_mul(prime);
            }
            for byte in value.to_bits().to_le_bytes() {
                hash ^= u64::from(byte);
                hash = hash.wrapping_mul(prime);
            }
        }
        hash
    }

    pub fn verify_integrity(&self) -> bool {
        if self.parameters.values().any(|v| !v.is_finite()) {
            return false;
        }
        Self::compute_checksum(&self.preset_name, &self.parameters, self.bypass) == self.checksum
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FadeBlockResult {
    pub start_gain: f32,
    pub end_gain: f32,
    pub samples_processed: usize,
    pub sanitized_non_finite: usize,
    pub fade_completed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FadeInProtectionState {
    pub active: bool,
    pub curve: FadeCurveKind,
    pub total_samples: u64,
    pub elapsed_samples: u64,
}

impl FadeInProtectionState {
    pub fn inactive(curve: FadeCurveKind) -> Self {
        Self {
            active: false,
            curve,
            total_samples: 0,
            elapsed_samples: 0,
        }
    }

    pub fn armed(duration_ms: u32, sample_rate_hz: u32, curve: FadeCurveKind) -> Self {
        let computed = (u64::from(duration_ms).saturating_mul(u64::from(sample_rate_hz))) / 1_000;
        let total_samples = computed.max(1);
        Self {
            active: true,
            curve,
            total_samples,
            elapsed_samples: 0,
        }
    }

    pub fn current_gain(&self) -> f32 {
        if !self.active || self.total_samples == 0 {
            return 1.0;
        }
        if self.elapsed_samples >= self.total_samples {
            return 1.0;
        }
        let ratio = (self.elapsed_samples as f64) / (self.total_samples as f64);
        let shaped = match self.curve {
            FadeCurveKind::Linear => ratio,
            FadeCurveKind::RaisedCosine => 0.5 * (1.0 - (PI * ratio).cos()),
        };
        shaped.clamp(0.0, 1.0) as f32
    }

    pub fn apply_to_buffer(
        &mut self,
        samples: &mut [f32],
    ) -> Result<FadeBlockResult, WatchdogError> {
        if samples.is_empty() {
            return Err(WatchdogError::EmptyAudioBlock);
        }
        let start_gain = self.current_gain();
        let mut sanitized_non_finite = 0usize;
        let mut end_gain = start_gain;

        for sample in samples.iter_mut() {
            if !sample.is_finite() {
                *sample = 0.0;
                sanitized_non_finite += 1;
            }
            let gain = self.current_gain();
            *sample *= gain;
            end_gain = gain;
            if self.active {
                self.elapsed_samples = self.elapsed_samples.saturating_add(1);
                if self.elapsed_samples >= self.total_samples {
                    self.active = false;
                }
            }
        }

        if !self.active {
            end_gain = 1.0;
        }

        Ok(FadeBlockResult {
            start_gain,
            end_gain,
            samples_processed: samples.len(),
            sanitized_non_finite,
            fade_completed: !self.active,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlacklistEntry {
    pub plugin_id: String,
    pub plugin_name: String,
    pub vendor: String,
    pub quarantined_at_ms: u64,
    pub crashes_in_window: u32,
    pub total_crashes: u32,
    pub reason_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RestoreOutcome {
    pub plugin_id: String,
    pub attempt: u32,
    pub restored_snapshot_id: Option<u64>,
    pub restored_parameters: BTreeMap<String, f64>,
    pub bypass: bool,
    pub skipped_corrupted_snapshots: usize,
    pub fade_in_armed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FaultDiagnosticReport {
    pub plugin_id: String,
    pub plugin_name: String,
    pub vendor: String,
    pub current_state: PluginHealthState,
    pub is_blacklisted: bool,
    pub crashes_in_window: u32,
    pub total_crashes: u32,
    pub consecutive_restart_failures: u32,
    pub missed_heartbeats: u32,
    pub consecutive_process_timeouts: u32,
    pub last_heartbeat_at_ms: u64,
    pub max_observed_process_us: u64,
    pub last_known_good_snapshot_id: Option<u64>,
    pub pending_restart: Option<RestartSchedule>,
    pub fade_in_active: bool,
    pub transition_history: Vec<HealthTransitionRecord>,
    pub recent_faults: Vec<CrashEventRecord>,
    pub summary_zh: String,
}

#[derive(Debug, Clone)]
struct PluginWatchdogEntry {
    descriptor: PluginDescriptor,
    state: PluginHealthState,
    last_event_ms: u64,
    last_heartbeat_at_ms: u64,
    missed_heartbeats: u32,
    consecutive_process_timeouts: u32,
    max_observed_process_us: u64,
    total_crashes: u32,
    consecutive_restart_failures: u32,
    crash_events: Vec<CrashEventRecord>,
    snapshots: Vec<ParameterSnapshot>,
    pending_restart: Option<RestartSchedule>,
    fade_in: FadeInProtectionState,
    transitions: Vec<HealthTransitionRecord>,
}

impl PluginWatchdogEntry {
    fn check_timestamp(&self, now_ms: u64) -> Result<(), WatchdogError> {
        if now_ms < self.last_event_ms {
            return Err(WatchdogError::TimestampRegression {
                plugin_id: self.descriptor.plugin_id.clone(),
                last_ms: self.last_event_ms,
                given_ms: now_ms,
            });
        }
        Ok(())
    }

    fn transition_to(&mut self, now_ms: u64, next: PluginHealthState, reason_zh: String) {
        if self.state != next {
            self.transitions.push(HealthTransitionRecord {
                timestamp_ms: now_ms,
                from_state: self.state,
                to_state: next,
                reason_zh,
            });
            self.state = next;
        }
    }

    fn prune_crash_window(&mut self, now_ms: u64, window_ms: u64) -> u32 {
        let cutoff = now_ms.saturating_sub(window_ms);
        self.crash_events.retain(|ev| ev.timestamp_ms >= cutoff);
        self.crash_events.len() as u32
    }

    fn count_crashes_in_window(&self, now_ms: u64, window_ms: u64) -> u32 {
        let cutoff = now_ms.saturating_sub(window_ms);
        self.crash_events
            .iter()
            .filter(|ev| ev.timestamp_ms >= cutoff)
            .count() as u32
    }

    fn latest_valid_snapshot_id(&self) -> Option<u64> {
        self.snapshots
            .iter()
            .rev()
            .find(|snap| snap.verify_integrity())
            .map(|snap| snap.snapshot_id)
    }
}

#[derive(Debug, Clone)]
pub struct PluginCrashWatchdog {
    config: WatchdogConfig,
    plugins: BTreeMap<String, PluginWatchdogEntry>,
    blacklist: BTreeMap<String, BlacklistEntry>,
    quarantined_ids: BTreeSet<String>,
    next_snapshot_id: u64,
}

impl PluginCrashWatchdog {
    pub fn new(config: WatchdogConfig) -> Result<Self, WatchdogError> {
        config.validate()?;
        Ok(Self {
            config,
            plugins: BTreeMap::new(),
            blacklist: BTreeMap::new(),
            quarantined_ids: BTreeSet::new(),
            next_snapshot_id: 1,
        })
    }

    pub fn config(&self) -> &WatchdogConfig {
        &self.config
    }

    pub fn register_plugin(
        &mut self,
        descriptor: PluginDescriptor,
        now_ms: u64,
    ) -> Result<(), WatchdogError> {
        if descriptor.plugin_id.trim().is_empty() {
            return Err(WatchdogError::EmptyPluginId);
        }
        if let Some(entry) = self.blacklist.get(&descriptor.plugin_id) {
            return Err(WatchdogError::PluginBlacklisted {
                plugin_id: descriptor.plugin_id,
                reason: entry.reason_zh.clone(),
            });
        }
        if self.plugins.contains_key(&descriptor.plugin_id) {
            return Err(WatchdogError::PluginAlreadyRegistered {
                plugin_id: descriptor.plugin_id,
            });
        }
        let plugin_id = descriptor.plugin_id.clone();
        let entry = PluginWatchdogEntry {
            descriptor,
            state: PluginHealthState::Healthy,
            last_event_ms: now_ms,
            last_heartbeat_at_ms: now_ms,
            missed_heartbeats: 0,
            consecutive_process_timeouts: 0,
            max_observed_process_us: 0,
            total_crashes: 0,
            consecutive_restart_failures: 0,
            crash_events: Vec::new(),
            snapshots: Vec::new(),
            pending_restart: None,
            fade_in: FadeInProtectionState::inactive(self.config.fade_curve),
            transitions: Vec::new(),
        };
        self.plugins.insert(plugin_id, entry);
        Ok(())
    }

    pub fn record_heartbeat(
        &mut self,
        plugin_id: &str,
        now_ms: u64,
        heartbeat_rtt_ms: u64,
    ) -> Result<PluginHealthState, WatchdogError> {
        self.ensure_not_blacklisted(plugin_id)?;
        let entry =
            self.plugins
                .get_mut(plugin_id)
                .ok_or_else(|| WatchdogError::PluginNotFound {
                    plugin_id: plugin_id.to_string(),
                })?;
        entry.check_timestamp(now_ms)?;
        entry.last_event_ms = now_ms;
        entry.last_heartbeat_at_ms = now_ms;

        if entry.state == PluginHealthState::Crashed
            || entry.state == PluginHealthState::Quarantined
        {
            return Ok(entry.state);
        }

        if heartbeat_rtt_ms >= self.config.heartbeat_timeout_ms {
            entry.missed_heartbeats = entry.missed_heartbeats.saturating_add(1);
            if entry.missed_heartbeats >= self.config.max_missed_heartbeats {
                return self.report_crash(
                    plugin_id,
                    now_ms,
                    CrashFaultKind::HeartbeatTimeout,
                    format!("心跳往返延迟 {heartbeat_rtt_ms} 毫秒且连续超时达到上限"),
                );
            }
            entry.transition_to(
                now_ms,
                PluginHealthState::Unresponsive,
                format!("心跳往返延迟达到 {heartbeat_rtt_ms} 毫秒，判定为无响应"),
            );
        } else if heartbeat_rtt_ms >= self.config.degraded_heartbeat_ms {
            entry.missed_heartbeats = 0;
            entry.transition_to(
                now_ms,
                PluginHealthState::Degraded,
                format!("心跳往返延迟 {heartbeat_rtt_ms} 毫秒，进入性能降级状态"),
            );
        } else {
            entry.missed_heartbeats = 0;
            if entry.consecutive_process_timeouts == 0 {
                entry.transition_to(
                    now_ms,
                    PluginHealthState::Healthy,
                    String::from("心跳与处理延迟均恢复正常"),
                );
            }
        }

        Ok(entry.state)
    }

    pub fn record_process_block(
        &mut self,
        plugin_id: &str,
        now_ms: u64,
        process_duration_us: u64,
    ) -> Result<PluginHealthState, WatchdogError> {
        self.ensure_not_blacklisted(plugin_id)?;
        let entry =
            self.plugins
                .get_mut(plugin_id)
                .ok_or_else(|| WatchdogError::PluginNotFound {
                    plugin_id: plugin_id.to_string(),
                })?;
        entry.check_timestamp(now_ms)?;
        entry.last_event_ms = now_ms;
        if process_duration_us > entry.max_observed_process_us {
            entry.max_observed_process_us = process_duration_us;
        }

        if entry.state == PluginHealthState::Crashed
            || entry.state == PluginHealthState::Quarantined
        {
            return Ok(entry.state);
        }

        if process_duration_us >= self.config.process_timeout_us {
            entry.consecutive_process_timeouts =
                entry.consecutive_process_timeouts.saturating_add(1);
            let timeout_count = entry.consecutive_process_timeouts;
            if timeout_count >= self.config.max_consecutive_process_timeouts {
                return self.report_crash(
                    plugin_id,
                    now_ms,
                    CrashFaultKind::AudioCallbackDeadlock,
                    format!(
                        "音频处理回调耗时 {process_duration_us} 微秒且连续超时 {timeout_count} 次"
                    ),
                );
            }
            entry.transition_to(
                now_ms,
                PluginHealthState::Unresponsive,
                format!("音频处理回调超时 {process_duration_us} 微秒，进入无响应状态"),
            );
        } else if process_duration_us >= self.config.degraded_process_us {
            entry.consecutive_process_timeouts = 0;
            entry.transition_to(
                now_ms,
                PluginHealthState::Degraded,
                format!("音频处理回调耗时 {process_duration_us} 微秒，进入性能降级状态"),
            );
        } else {
            entry.consecutive_process_timeouts = 0;
            if entry.missed_heartbeats == 0 {
                entry.transition_to(
                    now_ms,
                    PluginHealthState::Healthy,
                    String::from("音频处理耗时恢复至健康范围"),
                );
            }
        }

        Ok(entry.state)
    }

    pub fn evaluate_timeouts(
        &mut self,
        plugin_id: &str,
        now_ms: u64,
    ) -> Result<PluginHealthState, WatchdogError> {
        self.ensure_not_blacklisted(plugin_id)?;
        let entry =
            self.plugins
                .get_mut(plugin_id)
                .ok_or_else(|| WatchdogError::PluginNotFound {
                    plugin_id: plugin_id.to_string(),
                })?;
        entry.check_timestamp(now_ms)?;
        entry.last_event_ms = now_ms;

        if entry.state == PluginHealthState::Crashed
            || entry.state == PluginHealthState::Quarantined
        {
            return Ok(entry.state);
        }

        let silent_ms = now_ms.saturating_sub(entry.last_heartbeat_at_ms);
        if silent_ms >= self.config.heartbeat_timeout_ms {
            let missed = (silent_ms / self.config.heartbeat_timeout_ms).max(1) as u32;
            entry.missed_heartbeats = entry.missed_heartbeats.max(missed);
            if entry.missed_heartbeats >= self.config.max_missed_heartbeats {
                return self.report_crash(
                    plugin_id,
                    now_ms,
                    CrashFaultKind::HeartbeatTimeout,
                    format!("插件失联 {silent_ms} 毫秒，连续丢失心跳达阈值"),
                );
            }
            entry.transition_to(
                now_ms,
                PluginHealthState::Unresponsive,
                format!("插件已失联 {silent_ms} 毫秒，标记为无响应"),
            );
        } else if silent_ms >= self.config.degraded_heartbeat_ms {
            entry.transition_to(
                now_ms,
                PluginHealthState::Degraded,
                format!("心跳静默 {silent_ms} 毫秒，标记为性能降级"),
            );
        }

        Ok(entry.state)
    }

    pub fn capture_snapshot(
        &mut self,
        plugin_id: &str,
        now_ms: u64,
        preset_name: String,
        parameters: BTreeMap<String, f64>,
        bypass: bool,
    ) -> Result<u64, WatchdogError> {
        self.ensure_not_blacklisted(plugin_id)?;
        for (key, value) in &parameters {
            if !value.is_finite() {
                return Err(WatchdogError::InvalidParameterValue {
                    param_key: key.clone(),
                });
            }
        }
        let entry =
            self.plugins
                .get_mut(plugin_id)
                .ok_or_else(|| WatchdogError::PluginNotFound {
                    plugin_id: plugin_id.to_string(),
                })?;
        entry.check_timestamp(now_ms)?;
        if entry.state != PluginHealthState::Healthy {
            return Err(WatchdogError::SnapshotRejectedWhileUnhealthy {
                plugin_id: plugin_id.to_string(),
                state: entry.state,
            });
        }
        entry.last_event_ms = now_ms;
        let snapshot_id = self.next_snapshot_id;
        self.next_snapshot_id = self.next_snapshot_id.saturating_add(1);
        let checksum = ParameterSnapshot::compute_checksum(&preset_name, &parameters, bypass);
        entry.snapshots.push(ParameterSnapshot {
            snapshot_id,
            captured_at_ms: now_ms,
            preset_name,
            parameters,
            bypass,
            checksum,
        });
        while entry.snapshots.len() > self.config.max_snapshot_history {
            entry.snapshots.remove(0);
        }
        Ok(snapshot_id)
    }

    pub fn report_crash(
        &mut self,
        plugin_id: &str,
        now_ms: u64,
        fault_kind: CrashFaultKind,
        detail_zh: String,
    ) -> Result<PluginHealthState, WatchdogError> {
        self.ensure_not_blacklisted(plugin_id)?;
        let window_ms = self.config.crash_window_ms;
        let quarantine_threshold = self.config.quarantine_crash_threshold;
        let max_restarts = self.config.max_restart_attempts;

        let entry =
            self.plugins
                .get_mut(plugin_id)
                .ok_or_else(|| WatchdogError::PluginNotFound {
                    plugin_id: plugin_id.to_string(),
                })?;
        entry.check_timestamp(now_ms)?;
        entry.last_event_ms = now_ms;
        entry.total_crashes = entry.total_crashes.saturating_add(1);
        entry.crash_events.push(CrashEventRecord {
            timestamp_ms: now_ms,
            fault_kind,
            detail_zh: detail_zh.clone(),
        });
        let crashes_in_window = entry.prune_crash_window(now_ms, window_ms);
        entry.fade_in = FadeInProtectionState::inactive(self.config.fade_curve);

        if crashes_in_window >= quarantine_threshold {
            let reason = format!(
                "滑动窗口内崩溃达到 {crashes_in_window} 次（阈值 {quarantine_threshold} 次），最后故障：{}（{detail_zh}）",
                fault_kind.label_zh()
            );
            entry.pending_restart = None;
            entry.transition_to(now_ms, PluginHealthState::Quarantined, reason.clone());
            let blacklist_entry = BlacklistEntry {
                plugin_id: entry.descriptor.plugin_id.clone(),
                plugin_name: entry.descriptor.plugin_name.clone(),
                vendor: entry.descriptor.vendor.clone(),
                quarantined_at_ms: now_ms,
                crashes_in_window,
                total_crashes: entry.total_crashes,
                reason_zh: reason,
            };
            self.quarantined_ids
                .insert(entry.descriptor.plugin_id.clone());
            self.blacklist
                .insert(entry.descriptor.plugin_id.clone(), blacklist_entry);
            return Ok(PluginHealthState::Quarantined);
        }

        let next_attempt = entry.consecutive_restart_failures.saturating_add(1);
        if next_attempt > max_restarts {
            let reason = format!(
                "连续自动重启失败已达上限 {max_restarts} 次，升级为永久隔离（{detail_zh}）"
            );
            entry.pending_restart = None;
            entry.transition_to(now_ms, PluginHealthState::Quarantined, reason.clone());
            let blacklist_entry = BlacklistEntry {
                plugin_id: entry.descriptor.plugin_id.clone(),
                plugin_name: entry.descriptor.plugin_name.clone(),
                vendor: entry.descriptor.vendor.clone(),
                quarantined_at_ms: now_ms,
                crashes_in_window,
                total_crashes: entry.total_crashes,
                reason_zh: reason,
            };
            self.quarantined_ids
                .insert(entry.descriptor.plugin_id.clone());
            self.blacklist
                .insert(entry.descriptor.plugin_id.clone(), blacklist_entry);
            return Ok(PluginHealthState::Quarantined);
        }

        let delay_ms = self.config.compute_backoff_delay_ms(next_attempt);
        let scheduled_at_ms = now_ms.saturating_add(delay_ms);
        entry.pending_restart = Some(RestartSchedule {
            attempt: next_attempt,
            scheduled_at_ms,
            delay_ms,
        });
        entry.transition_to(
            now_ms,
            PluginHealthState::Crashed,
            format!(
                "发生{}（{detail_zh}），已安排第 {next_attempt} 次指数退避重启，等待 {delay_ms} 毫秒",
                fault_kind.label_zh()
            ),
        );
        Ok(PluginHealthState::Crashed)
    }

    pub fn execute_scheduled_restart(
        &mut self,
        plugin_id: &str,
        now_ms: u64,
        require_snapshot: bool,
    ) -> Result<RestoreOutcome, WatchdogError> {
        self.ensure_not_blacklisted(plugin_id)?;
        let schedule = {
            let entry =
                self.plugins
                    .get(plugin_id)
                    .ok_or_else(|| WatchdogError::PluginNotFound {
                        plugin_id: plugin_id.to_string(),
                    })?;
            entry.check_timestamp(now_ms)?;
            let sched =
                entry
                    .pending_restart
                    .ok_or_else(|| WatchdogError::RestartNotScheduled {
                        plugin_id: plugin_id.to_string(),
                    })?;
            if !sched.is_ready(now_ms) {
                return Err(WatchdogError::RestartBackoffNotElapsed {
                    plugin_id: plugin_id.to_string(),
                    now_ms,
                    scheduled_at_ms: sched.scheduled_at_ms,
                });
            }
            sched
        };

        let mut skipped_corrupted = 0usize;
        let selected_snapshot = {
            let entry =
                self.plugins
                    .get(plugin_id)
                    .ok_or_else(|| WatchdogError::PluginNotFound {
                        plugin_id: plugin_id.to_string(),
                    })?;
            let mut found = None;
            for snap in entry.snapshots.iter().rev() {
                if snap.verify_integrity() {
                    found = Some(snap.clone());
                    break;
                }
                skipped_corrupted += 1;
            }
            found
        };

        if require_snapshot && selected_snapshot.is_none() {
            if let Some(entry) = self.plugins.get_mut(plugin_id) {
                entry.consecutive_restart_failures =
                    entry.consecutive_restart_failures.saturating_add(1);
                entry.pending_restart = None;
            }
            let _ = self.report_crash(
                plugin_id,
                now_ms,
                CrashFaultKind::StateRestoreFailure,
                String::from("重启时未找到校验通过的最近已知良好状态快照"),
            );
            return Err(WatchdogError::NoValidSnapshotAvailable {
                plugin_id: plugin_id.to_string(),
            });
        }

        let entry =
            self.plugins
                .get_mut(plugin_id)
                .ok_or_else(|| WatchdogError::PluginNotFound {
                    plugin_id: plugin_id.to_string(),
                })?;
        entry.last_event_ms = now_ms;
        entry.last_heartbeat_at_ms = now_ms;
        entry.missed_heartbeats = 0;
        entry.consecutive_process_timeouts = 0;
        entry.pending_restart = None;
        entry.consecutive_restart_failures = 0;
        entry.fade_in = FadeInProtectionState::armed(
            self.config.fade_in_duration_ms,
            self.config.sample_rate_hz,
            self.config.fade_curve,
        );

        let (restored_snapshot_id, restored_parameters, bypass) = match selected_snapshot {
            Some(snap) => (Some(snap.snapshot_id), snap.parameters, snap.bypass),
            None => (None, BTreeMap::new(), false),
        };

        entry.transition_to(
            now_ms,
            PluginHealthState::Healthy,
            match restored_snapshot_id {
                Some(id) => format!(
                    "第 {} 次重启完成，已回放快照 #{id} 并启用静音平滑淡入防爆音保护",
                    schedule.attempt
                ),
                None => format!(
                    "第 {} 次重启完成（使用默认参数），已启用静音平滑淡入防爆音保护",
                    schedule.attempt
                ),
            },
        );

        Ok(RestoreOutcome {
            plugin_id: plugin_id.to_string(),
            attempt: schedule.attempt,
            restored_snapshot_id,
            restored_parameters,
            bypass,
            skipped_corrupted_snapshots: skipped_corrupted,
            fade_in_armed: entry.fade_in.active,
        })
    }

    pub fn apply_fade_in(
        &mut self,
        plugin_id: &str,
        samples: &mut [f32],
    ) -> Result<FadeBlockResult, WatchdogError> {
        let entry =
            self.plugins
                .get_mut(plugin_id)
                .ok_or_else(|| WatchdogError::PluginNotFound {
                    plugin_id: plugin_id.to_string(),
                })?;
        entry.fade_in.apply_to_buffer(samples)
    }

    pub fn is_blacklisted(&self, plugin_id: &str) -> bool {
        self.blacklist.contains_key(plugin_id)
    }

    pub fn blacklist_entries(&self) -> &BTreeMap<String, BlacklistEntry> {
        &self.blacklist
    }

    pub fn quarantined_plugin_ids(&self) -> &BTreeSet<String> {
        &self.quarantined_ids
    }

    pub fn release_from_blacklist(
        &mut self,
        plugin_id: &str,
        now_ms: u64,
        operator_note_zh: String,
    ) -> Result<(), WatchdogError> {
        self.blacklist.remove(plugin_id);
        self.quarantined_ids.remove(plugin_id);
        if let Some(entry) = self.plugins.get_mut(plugin_id) {
            entry.check_timestamp(now_ms)?;
            entry.last_event_ms = now_ms;
            entry.last_heartbeat_at_ms = now_ms;
            entry.missed_heartbeats = 0;
            entry.consecutive_process_timeouts = 0;
            entry.consecutive_restart_failures = 0;
            entry.crash_events.clear();
            entry.pending_restart = None;
            entry.transition_to(
                now_ms,
                PluginHealthState::Healthy,
                format!("人工解除永久隔离黑名单：{operator_note_zh}"),
            );
        }
        Ok(())
    }

    pub fn build_diagnostic_report(
        &self,
        plugin_id: &str,
        now_ms: u64,
    ) -> Result<FaultDiagnosticReport, WatchdogError> {
        let entry = self
            .plugins
            .get(plugin_id)
            .ok_or_else(|| WatchdogError::PluginNotFound {
                plugin_id: plugin_id.to_string(),
            })?;
        let crashes_in_window = entry.count_crashes_in_window(now_ms, self.config.crash_window_ms);
        let is_blacklisted = self.is_blacklisted(plugin_id);
        let last_known_good_snapshot_id = entry.latest_valid_snapshot_id();
        let summary_zh = format!(
            "插件 {}（{}）当前状态：{}；窗口内崩溃 {} 次，累计崩溃 {} 次；黑名单隔离：{}；最近有效快照：{}。",
            entry.descriptor.plugin_name,
            entry.descriptor.plugin_id,
            entry.state.label_zh(),
            crashes_in_window,
            entry.total_crashes,
            if is_blacklisted { "是" } else { "否" },
            match last_known_good_snapshot_id {
                Some(id) => format!("#{id}"),
                None => String::from("无"),
            }
        );

        Ok(FaultDiagnosticReport {
            plugin_id: entry.descriptor.plugin_id.clone(),
            plugin_name: entry.descriptor.plugin_name.clone(),
            vendor: entry.descriptor.vendor.clone(),
            current_state: entry.state,
            is_blacklisted,
            crashes_in_window,
            total_crashes: entry.total_crashes,
            consecutive_restart_failures: entry.consecutive_restart_failures,
            missed_heartbeats: entry.missed_heartbeats,
            consecutive_process_timeouts: entry.consecutive_process_timeouts,
            last_heartbeat_at_ms: entry.last_heartbeat_at_ms,
            max_observed_process_us: entry.max_observed_process_us,
            last_known_good_snapshot_id,
            pending_restart: entry.pending_restart,
            fade_in_active: entry.fade_in.active,
            transition_history: entry.transitions.clone(),
            recent_faults: entry.crash_events.clone(),
            summary_zh,
        })
    }

    pub fn build_all_diagnostic_reports(&self, now_ms: u64) -> Vec<FaultDiagnosticReport> {
        let mut reports = Vec::with_capacity(self.plugins.len());
        for plugin_id in self.plugins.keys() {
            if let Ok(report) = self.build_diagnostic_report(plugin_id, now_ms) {
                reports.push(report);
            }
        }
        reports
    }

    fn ensure_not_blacklisted(&self, plugin_id: &str) -> Result<(), WatchdogError> {
        if let Some(entry) = self.blacklist.get(plugin_id) {
            return Err(WatchdogError::PluginBlacklisted {
                plugin_id: plugin_id.to_string(),
                reason: entry.reason_zh.clone(),
            });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;

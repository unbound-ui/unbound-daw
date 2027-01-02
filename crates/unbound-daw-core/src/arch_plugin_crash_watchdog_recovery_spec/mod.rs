use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::error::Error;
use std::f64::consts::FRAC_PI_2;
use std::fmt;

const FNV1A_64_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_64_PRIME: u64 = 0x0000_0100_0000_01b3;
const MAX_TRANSITION_HISTORY: usize = 256;
const MAX_SNAPSHOTS_PER_PLUGIN: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PluginHealthState {
    Healthy,
    SlowWarning,
    TimedOut,
    Crashed,
    Quarantined,
    Recovering,
}

impl PluginHealthState {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Healthy => "健康运行",
            Self::SlowWarning => "响应缓慢告警",
            Self::TimedOut => "处理超时",
            Self::Crashed => "进程崩溃",
            Self::Quarantined => "已隔离熔断",
            Self::Recovering => "正在恢复校验",
        }
    }

    pub fn requires_bypass(&self) -> bool {
        matches!(
            self,
            Self::TimedOut | Self::Crashed | Self::Quarantined | Self::Recovering
        )
    }

    pub fn is_operational(&self) -> bool {
        matches!(self, Self::Healthy | Self::SlowWarning)
    }

    pub fn can_transition_to(&self, next: Self) -> bool {
        if *self == next {
            return true;
        }
        match self {
            Self::Healthy => matches!(
                next,
                Self::SlowWarning | Self::TimedOut | Self::Crashed | Self::Quarantined
            ),
            Self::SlowWarning => matches!(
                next,
                Self::Healthy | Self::TimedOut | Self::Crashed | Self::Quarantined
            ),
            Self::TimedOut => matches!(
                next,
                Self::Healthy
                    | Self::SlowWarning
                    | Self::Crashed
                    | Self::Quarantined
                    | Self::Recovering
            ),
            Self::Crashed => matches!(next, Self::Quarantined | Self::Recovering),
            Self::Quarantined => matches!(next, Self::Recovering | Self::Healthy),
            Self::Recovering => matches!(
                next,
                Self::Healthy | Self::Crashed | Self::Quarantined | Self::TimedOut
            ),
        }
    }

    fn code_byte(&self) -> u8 {
        match self {
            Self::Healthy => 1,
            Self::SlowWarning => 2,
            Self::TimedOut => 3,
            Self::Crashed => 4,
            Self::Quarantined => 5,
            Self::Recovering => 6,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CrashKind {
    Segfault,
    AbortSignal,
    IpcChannelBroken,
    WatchdogKillTimeout,
    OutOfMemory,
    UnexpectedExitCode(i32),
}

impl CrashKind {
    pub fn label_zh(&self) -> String {
        match self {
            Self::Segfault => "段错误（非法内存访问）".to_string(),
            Self::AbortSignal => "异常中止信号".to_string(),
            Self::IpcChannelBroken => "进程间通信通道断开".to_string(),
            Self::WatchdogKillTimeout => "看门狗超时强制终止".to_string(),
            Self::OutOfMemory => "插件进程内存耗尽".to_string(),
            Self::UnexpectedExitCode(code) => format!("异常退出码（{code}）"),
        }
    }

    fn hash_into(&self, hasher: &mut Fnv1a64) {
        match self {
            Self::Segfault => hasher.write_u8(1),
            Self::AbortSignal => hasher.write_u8(2),
            Self::IpcChannelBroken => hasher.write_u8(3),
            Self::WatchdogKillTimeout => hasher.write_u8(4),
            Self::OutOfMemory => hasher.write_u8(5),
            Self::UnexpectedExitCode(code) => {
                hasher.write_u8(6);
                hasher.write_i32(*code);
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WatchdogRecoveryError {
    InvalidConfiguration {
        field: String,
        reason: String,
    },
    PluginAlreadyRegistered {
        plugin_id: String,
    },
    PluginNotFound {
        plugin_id: String,
    },
    NonMonotonicTimestamp {
        plugin_id: String,
        last_ms: u64,
        provided_ms: u64,
    },
    InvalidStateTransition {
        plugin_id: String,
        from: PluginHealthState,
        to: PluginHealthState,
        reason: String,
    },
    PluginQuarantined {
        plugin_id: String,
        cooldown_until_ms: Option<u64>,
    },
    RestartBackoffActive {
        plugin_id: String,
        earliest_restart_ms: u64,
        current_ms: u64,
    },
    RestartBudgetExhausted {
        plugin_id: String,
        max_attempts: u32,
    },
    InvalidAudioBuffer {
        reason: String,
    },
    SnapshotCorrupted {
        plugin_id: String,
        expected_checksum: u64,
        actual_checksum: u64,
    },
    SnapshotVersionIncompatible {
        plugin_id: String,
        snapshot_schema: u32,
        current_schema: u32,
    },
    SnapshotPayloadEmpty {
        plugin_id: String,
    },
    SnapshotNotFound {
        plugin_id: String,
    },
}

impl WatchdogRecoveryError {
    pub fn error_code(&self) -> u32 {
        match self {
            Self::InvalidConfiguration { .. } => 7501,
            Self::PluginAlreadyRegistered { .. } => 7502,
            Self::PluginNotFound { .. } => 7503,
            Self::NonMonotonicTimestamp { .. } => 7504,
            Self::InvalidStateTransition { .. } => 7505,
            Self::PluginQuarantined { .. } => 7506,
            Self::RestartBackoffActive { .. } => 7507,
            Self::RestartBudgetExhausted { .. } => 7508,
            Self::InvalidAudioBuffer { .. } => 7509,
            Self::SnapshotCorrupted { .. } => 7510,
            Self::SnapshotVersionIncompatible { .. } => 7511,
            Self::SnapshotPayloadEmpty { .. } => 7512,
            Self::SnapshotNotFound { .. } => 7513,
        }
    }
}

impl fmt::Display for WatchdogRecoveryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfiguration { field, reason } => {
                write!(f, "看门狗配置参数“{field}”非法：{reason}")
            }
            Self::PluginAlreadyRegistered { plugin_id } => {
                write!(f, "插件实例“{plugin_id}”已注册，禁止重复注册")
            }
            Self::PluginNotFound { plugin_id } => {
                write!(f, "未找到插件实例“{plugin_id}”的看门狗监管记录")
            }
            Self::NonMonotonicTimestamp {
                plugin_id,
                last_ms,
                provided_ms,
            } => write!(
                f,
                "插件实例“{plugin_id}”时间戳倒退：上次为 {last_ms} 毫秒，本次传入 {provided_ms} 毫秒"
            ),
            Self::InvalidStateTransition {
                plugin_id,
                from,
                to,
                reason,
            } => write!(
                f,
                "插件实例“{plugin_id}”禁止从“{}”迁移至“{}”：{reason}",
                from.label_zh(),
                to.label_zh()
            ),
            Self::PluginQuarantined {
                plugin_id,
                cooldown_until_ms,
            } => match cooldown_until_ms {
                Some(until) => write!(
                    f,
                    "插件实例“{plugin_id}”当前处于熔断隔离状态，最早可于 {until} 毫秒后尝试探测恢复"
                ),
                None => write!(
                    f,
                    "插件实例“{plugin_id}”当前处于永久熔断隔离状态，需要人工解除隔离"
                ),
            },
            Self::RestartBackoffActive {
                plugin_id,
                earliest_restart_ms,
                current_ms,
            } => write!(
                f,
                "插件实例“{plugin_id}”仍处于指数退避冷却期：当前 {current_ms} 毫秒，最早可重启时间为 {earliest_restart_ms} 毫秒"
            ),
            Self::RestartBudgetExhausted {
                plugin_id,
                max_attempts,
            } => write!(
                f,
                "插件实例“{plugin_id}”连续重启次数已达上限（{max_attempts} 次），已转入熔断隔离"
            ),
            Self::InvalidAudioBuffer { reason } => {
                write!(f, "旁路平滑音频缓冲区非法：{reason}")
            }
            Self::SnapshotCorrupted {
                plugin_id,
                expected_checksum,
                actual_checksum,
            } => write!(
                f,
                "插件实例“{plugin_id}”状态快照校验失败：期望校验和 0x{expected_checksum:016x}，实际为 0x{actual_checksum:016x}"
            ),
            Self::SnapshotVersionIncompatible {
                plugin_id,
                snapshot_schema,
                current_schema,
            } => write!(
                f,
                "插件实例“{plugin_id}”状态快照架构版本不兼容：快照版本 v{snapshot_schema}，当前插件版本 v{current_schema}"
            ),
            Self::SnapshotPayloadEmpty { plugin_id } => {
                write!(
                    f,
                    "插件实例“{plugin_id}”状态快照既无参数映射也无二进制状态块，拒绝保存"
                )
            }
            Self::SnapshotNotFound { plugin_id } => {
                write!(f, "插件实例“{plugin_id}”不存在可供恢复的有效状态快照")
            }
        }
    }
}

impl Error for WatchdogRecoveryError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HealthTransitionRecord {
    pub seq: u64,
    pub timestamp_ms: u64,
    pub from: PluginHealthState,
    pub to: PluginHealthState,
    pub reason_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatchdogConfig {
    pub slow_warning_threshold_us: u64,
    pub hard_timeout_us: u64,
    pub consecutive_slow_limit: u32,
    pub consecutive_timeout_limit: u32,
    pub heartbeat_grace_ms: u64,
    pub healthy_confirm_blocks: u32,
}

impl Default for WatchdogConfig {
    fn default() -> Self {
        Self {
            slow_warning_threshold_us: 3_500,
            hard_timeout_us: 5_000,
            consecutive_slow_limit: 3,
            consecutive_timeout_limit: 2,
            heartbeat_grace_ms: 1_500,
            healthy_confirm_blocks: 4,
        }
    }
}

impl WatchdogConfig {
    pub fn validate(&self) -> Result<(), WatchdogRecoveryError> {
        if self.slow_warning_threshold_us == 0 {
            return Err(WatchdogRecoveryError::InvalidConfiguration {
                field: "slow_warning_threshold_us".to_string(),
                reason: "缓慢告警阈值必须大于 0 微秒".to_string(),
            });
        }
        if self.hard_timeout_us <= self.slow_warning_threshold_us {
            return Err(WatchdogRecoveryError::InvalidConfiguration {
                field: "hard_timeout_us".to_string(),
                reason: "硬超时阈值必须严格大于缓慢告警阈值".to_string(),
            });
        }
        if self.consecutive_slow_limit == 0 {
            return Err(WatchdogRecoveryError::InvalidConfiguration {
                field: "consecutive_slow_limit".to_string(),
                reason: "连续缓慢次数阈值至少为 1".to_string(),
            });
        }
        if self.consecutive_timeout_limit == 0 {
            return Err(WatchdogRecoveryError::InvalidConfiguration {
                field: "consecutive_timeout_limit".to_string(),
                reason: "连续超时强杀阈值至少为 1".to_string(),
            });
        }
        if self.heartbeat_grace_ms == 0 {
            return Err(WatchdogRecoveryError::InvalidConfiguration {
                field: "heartbeat_grace_ms".to_string(),
                reason: "心跳宽限时长必须大于 0 毫秒".to_string(),
            });
        }
        if self.healthy_confirm_blocks == 0 {
            return Err(WatchdogRecoveryError::InvalidConfiguration {
                field: "healthy_confirm_blocks".to_string(),
                reason: "恢复确认音频块数量至少为 1".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CircuitBreakerConfig {
    pub sliding_window_ms: u64,
    pub max_crashes_in_window: u32,
    pub quarantine_cooldown_ms: Option<u64>,
    pub half_open_probe_blocks: u32,
}

impl Default for CircuitBreakerConfig {
    fn default() -> Self {
        Self {
            sliding_window_ms: 60_000,
            max_crashes_in_window: 3,
            quarantine_cooldown_ms: Some(30_000),
            half_open_probe_blocks: 4,
        }
    }
}

impl CircuitBreakerConfig {
    pub fn validate(&self) -> Result<(), WatchdogRecoveryError> {
        if self.sliding_window_ms == 0 {
            return Err(WatchdogRecoveryError::InvalidConfiguration {
                field: "sliding_window_ms".to_string(),
                reason: "滑动时间窗长度必须大于 0 毫秒".to_string(),
            });
        }
        if self.max_crashes_in_window == 0 {
            return Err(WatchdogRecoveryError::InvalidConfiguration {
                field: "max_crashes_in_window".to_string(),
                reason: "时间窗内崩溃熔断阈值至少为 1".to_string(),
            });
        }
        if let Some(cooldown) = self.quarantine_cooldown_ms
            && cooldown == 0
        {
            return Err(WatchdogRecoveryError::InvalidConfiguration {
                field: "quarantine_cooldown_ms".to_string(),
                reason: "隔离冷却时长若启用则必须大于 0 毫秒".to_string(),
            });
        }
        if self.half_open_probe_blocks == 0 {
            return Err(WatchdogRecoveryError::InvalidConfiguration {
                field: "half_open_probe_blocks".to_string(),
                reason: "半开探测所需的健康音频块数至少为 1".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExponentialBackoffConfig {
    pub initial_delay_ms: u64,
    pub max_delay_ms: u64,
    pub multiplier_num: u32,
    pub multiplier_den: u32,
    pub jitter_ratio_permille: u32,
    pub max_consecutive_restarts: u32,
    pub reset_after_healthy_ms: u64,
}

impl Default for ExponentialBackoffConfig {
    fn default() -> Self {
        Self {
            initial_delay_ms: 250,
            max_delay_ms: 16_000,
            multiplier_num: 2,
            multiplier_den: 1,
            jitter_ratio_permille: 100,
            max_consecutive_restarts: 5,
            reset_after_healthy_ms: 30_000,
        }
    }
}

impl ExponentialBackoffConfig {
    pub fn validate(&self) -> Result<(), WatchdogRecoveryError> {
        if self.initial_delay_ms == 0 {
            return Err(WatchdogRecoveryError::InvalidConfiguration {
                field: "initial_delay_ms".to_string(),
                reason: "初始重启退避时长必须大于 0 毫秒".to_string(),
            });
        }
        if self.max_delay_ms < self.initial_delay_ms {
            return Err(WatchdogRecoveryError::InvalidConfiguration {
                field: "max_delay_ms".to_string(),
                reason: "最大重启退避时长不得小于初始退避时长".to_string(),
            });
        }
        if self.multiplier_den == 0 || self.multiplier_num <= self.multiplier_den {
            return Err(WatchdogRecoveryError::InvalidConfiguration {
                field: "multiplier_num".to_string(),
                reason: "指数退避倍率必须严格大于 1 且分母非零".to_string(),
            });
        }
        if self.jitter_ratio_permille > 500 {
            return Err(WatchdogRecoveryError::InvalidConfiguration {
                field: "jitter_ratio_permille".to_string(),
                reason: "抖动比例不得超过千分之 500".to_string(),
            });
        }
        if self.max_consecutive_restarts == 0 {
            return Err(WatchdogRecoveryError::InvalidConfiguration {
                field: "max_consecutive_restarts".to_string(),
                reason: "最大连续重启次数至少为 1".to_string(),
            });
        }
        if self.reset_after_healthy_ms == 0 {
            return Err(WatchdogRecoveryError::InvalidConfiguration {
                field: "reset_after_healthy_ms".to_string(),
                reason: "健康驻留复位时长必须大于 0 毫秒".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossfadeCurve {
    Linear,
    EqualPowerCosine,
    SmoothStep,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BypassFallbackMode {
    DryPassthrough,
    SilentMute,
    AttenuatedDry { gain_linear: f64 },
}

#[derive(Debug, Clone, PartialEq)]
pub struct AntiClickBypassConfig {
    pub sample_rate_hz: u32,
    pub crossfade_ms: f64,
    pub curve: CrossfadeCurve,
    pub fallback_mode: BypassFallbackMode,
    pub dc_offset_clamp_limit: f64,
}

impl Default for AntiClickBypassConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000,
            crossfade_ms: 5.0,
            curve: CrossfadeCurve::EqualPowerCosine,
            fallback_mode: BypassFallbackMode::DryPassthrough,
            dc_offset_clamp_limit: 4.0,
        }
    }
}

impl AntiClickBypassConfig {
    pub fn validate(&self) -> Result<(), WatchdogRecoveryError> {
        if self.sample_rate_hz < 8_000 || self.sample_rate_hz > 384_000 {
            return Err(WatchdogRecoveryError::InvalidConfiguration {
                field: "sample_rate_hz".to_string(),
                reason: "采样率必须位于 8000 至 384000 赫兹之间".to_string(),
            });
        }
        if !self.crossfade_ms.is_finite() || self.crossfade_ms <= 0.0 || self.crossfade_ms > 500.0 {
            return Err(WatchdogRecoveryError::InvalidConfiguration {
                field: "crossfade_ms".to_string(),
                reason: "无声旁路淡变时长必须为有限正数且不超过 500 毫秒".to_string(),
            });
        }
        if let BypassFallbackMode::AttenuatedDry { gain_linear } = self.fallback_mode
            && (!gain_linear.is_finite() || !(0.0..=1.0).contains(&gain_linear))
        {
            return Err(WatchdogRecoveryError::InvalidConfiguration {
                field: "fallback_mode".to_string(),
                reason: "衰减直通增益必须位于 0.0 至 1.0 之间".to_string(),
            });
        }
        if !self.dc_offset_clamp_limit.is_finite() || self.dc_offset_clamp_limit <= 0.0 {
            return Err(WatchdogRecoveryError::InvalidConfiguration {
                field: "dc_offset_clamp_limit".to_string(),
                reason: "湿信号异常幅值钳制上限必须为有限正数".to_string(),
            });
        }
        Ok(())
    }

    pub fn crossfade_samples(&self) -> usize {
        let raw = (f64::from(self.sample_rate_hz) * self.crossfade_ms / 1_000.0).ceil();
        if raw < 1.0 { 1 } else { raw as usize }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PluginWatchdogPolicy {
    pub watchdog: WatchdogConfig,
    pub circuit_breaker: CircuitBreakerConfig,
    pub backoff: ExponentialBackoffConfig,
    pub bypass: AntiClickBypassConfig,
}

impl Default for PluginWatchdogPolicy {
    fn default() -> Self {
        Self {
            watchdog: WatchdogConfig::default(),
            circuit_breaker: CircuitBreakerConfig::default(),
            backoff: ExponentialBackoffConfig::default(),
            bypass: AntiClickBypassConfig::default(),
        }
    }
}

impl PluginWatchdogPolicy {
    pub fn validate(&self) -> Result<(), WatchdogRecoveryError> {
        self.watchdog.validate()?;
        self.circuit_breaker.validate()?;
        self.backoff.validate()?;
        self.bypass.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrashEvent {
    pub timestamp_ms: u64,
    pub kind: CrashKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CircuitBreakerState {
    Closed,
    Open {
        tripped_at_ms: u64,
        cooldown_until_ms: Option<u64>,
    },
    HalfOpen {
        probe_started_ms: u64,
        clean_blocks: u32,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CircuitTripOutcome {
    pub crashes_in_window: usize,
    pub tripped_quarantine: bool,
    pub breaker_state: CircuitBreakerState,
}

#[derive(Debug, Clone)]
pub struct SlidingWindowCircuitBreaker {
    config: CircuitBreakerConfig,
    events: VecDeque<CrashEvent>,
    state: CircuitBreakerState,
    total_crashes: u64,
    total_trips: u64,
}

impl SlidingWindowCircuitBreaker {
    pub fn new(config: CircuitBreakerConfig) -> Result<Self, WatchdogRecoveryError> {
        config.validate()?;
        Ok(Self {
            config,
            events: VecDeque::new(),
            state: CircuitBreakerState::Closed,
            total_crashes: 0,
            total_trips: 0,
        })
    }

    pub fn state(&self) -> CircuitBreakerState {
        self.state
    }

    pub fn total_crashes(&self) -> u64 {
        self.total_crashes
    }

    pub fn total_trips(&self) -> u64 {
        self.total_trips
    }

    pub fn crashes_in_window(&mut self, now_ms: u64) -> usize {
        self.prune_expired(now_ms);
        self.events.len()
    }

    fn prune_expired(&mut self, now_ms: u64) {
        let cutoff = now_ms.saturating_sub(self.config.sliding_window_ms);
        while let Some(front) = self.events.front() {
            if front.timestamp_ms < cutoff {
                self.events.pop_front();
            } else {
                break;
            }
        }
    }

    pub fn record_crash(&mut self, now_ms: u64, kind: CrashKind) -> CircuitTripOutcome {
        self.prune_expired(now_ms);
        self.events.push_back(CrashEvent {
            timestamp_ms: now_ms,
            kind,
        });
        self.total_crashes = self.total_crashes.saturating_add(1);
        let in_window = self.events.len();
        let should_trip = matches!(self.state, CircuitBreakerState::HalfOpen { .. })
            || in_window >= self.config.max_crashes_in_window as usize;
        if should_trip {
            let cooldown_until_ms = self
                .config
                .quarantine_cooldown_ms
                .map(|ms| now_ms.saturating_add(ms));
            self.state = CircuitBreakerState::Open {
                tripped_at_ms: now_ms,
                cooldown_until_ms,
            };
            self.total_trips = self.total_trips.saturating_add(1);
        }
        CircuitTripOutcome {
            crashes_in_window: in_window,
            tripped_quarantine: should_trip,
            breaker_state: self.state,
        }
    }

    pub fn evaluate_cooldown(&mut self, now_ms: u64) -> CircuitBreakerState {
        self.prune_expired(now_ms);
        if let CircuitBreakerState::Open {
            cooldown_until_ms: Some(until_ms),
            ..
        } = self.state
            && now_ms >= until_ms
        {
            self.state = CircuitBreakerState::HalfOpen {
                probe_started_ms: now_ms,
                clean_blocks: 0,
            };
        }
        self.state
    }

    pub fn record_healthy_block(&mut self, now_ms: u64) -> CircuitBreakerState {
        self.prune_expired(now_ms);
        if let CircuitBreakerState::HalfOpen {
            probe_started_ms,
            clean_blocks,
        } = self.state
        {
            let next_clean = clean_blocks.saturating_add(1);
            if next_clean >= self.config.half_open_probe_blocks {
                self.state = CircuitBreakerState::Closed;
                self.events.clear();
            } else {
                self.state = CircuitBreakerState::HalfOpen {
                    probe_started_ms,
                    clean_blocks: next_clean,
                };
            }
        }
        self.state
    }

    pub fn force_open(&mut self, now_ms: u64) {
        let cooldown_until_ms = self
            .config
            .quarantine_cooldown_ms
            .map(|ms| now_ms.saturating_add(ms));
        self.state = CircuitBreakerState::Open {
            tripped_at_ms: now_ms,
            cooldown_until_ms,
        };
        self.total_trips = self.total_trips.saturating_add(1);
    }

    pub fn manual_reset(&mut self) {
        self.events.clear();
        self.state = CircuitBreakerState::Closed;
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestartPlan {
    pub attempt_index: u32,
    pub base_delay_ms: u64,
    pub jitter_signed_ms: i64,
    pub effective_delay_ms: u64,
    pub earliest_restart_ms: u64,
}

#[derive(Debug, Clone)]
pub struct ExponentialBackoffController {
    config: ExponentialBackoffConfig,
    consecutive_attempts: u32,
    next_allowed_restart_ms: u64,
    healthy_since_ms: Option<u64>,
    total_restarts: u64,
}

impl ExponentialBackoffController {
    pub fn new(config: ExponentialBackoffConfig) -> Result<Self, WatchdogRecoveryError> {
        config.validate()?;
        Ok(Self {
            config,
            consecutive_attempts: 0,
            next_allowed_restart_ms: 0,
            healthy_since_ms: None,
            total_restarts: 0,
        })
    }

    pub fn consecutive_attempts(&self) -> u32 {
        self.consecutive_attempts
    }

    pub fn next_allowed_restart_ms(&self) -> u64 {
        self.next_allowed_restart_ms
    }

    pub fn total_restarts(&self) -> u64 {
        self.total_restarts
    }

    pub fn compute_base_delay_ms(&self, attempt_index: u32) -> u64 {
        let mut delay = u128::from(self.config.initial_delay_ms);
        let max_delay = u128::from(self.config.max_delay_ms);
        let num = u128::from(self.config.multiplier_num);
        let den = u128::from(self.config.multiplier_den);
        for _ in 0..attempt_index {
            let scaled = delay.saturating_mul(num) / den;
            if scaled >= max_delay {
                return self.config.max_delay_ms;
            }
            delay = if scaled <= delay {
                delay.saturating_add(1)
            } else {
                scaled
            };
        }
        if delay >= max_delay {
            self.config.max_delay_ms
        } else {
            delay as u64
        }
    }

    pub fn schedule_next_restart(
        &mut self,
        plugin_id: &str,
        now_ms: u64,
    ) -> Result<RestartPlan, WatchdogRecoveryError> {
        if self.consecutive_attempts >= self.config.max_consecutive_restarts {
            return Err(WatchdogRecoveryError::RestartBudgetExhausted {
                plugin_id: plugin_id.to_string(),
                max_attempts: self.config.max_consecutive_restarts,
            });
        }
        self.healthy_since_ms = None;
        let attempt_index = self.consecutive_attempts;
        let base_delay_ms = self.compute_base_delay_ms(attempt_index);
        let max_jitter = (u128::from(base_delay_ms) * u128::from(self.config.jitter_ratio_permille)
            / 1_000) as u64;
        let jitter_signed_ms = if max_jitter == 0 {
            0
        } else {
            let mut hasher = Fnv1a64::new();
            hasher.write_str(plugin_id);
            hasher.write_u32(attempt_index);
            hasher.write_u64(now_ms);
            let span = max_jitter.saturating_mul(2).saturating_add(1);
            let raw = hasher.finish() % span;
            (raw as i64) - (max_jitter as i64)
        };
        let adjusted = if jitter_signed_ms >= 0 {
            base_delay_ms.saturating_add(jitter_signed_ms as u64)
        } else {
            base_delay_ms.saturating_sub(jitter_signed_ms.unsigned_abs())
        };
        let effective_delay_ms =
            adjusted.clamp(self.config.initial_delay_ms, self.config.max_delay_ms);
        let earliest_restart_ms = now_ms.saturating_add(effective_delay_ms);
        self.consecutive_attempts = self.consecutive_attempts.saturating_add(1);
        self.next_allowed_restart_ms = earliest_restart_ms;
        Ok(RestartPlan {
            attempt_index,
            base_delay_ms,
            jitter_signed_ms,
            effective_delay_ms,
            earliest_restart_ms,
        })
    }

    pub fn verify_restart_allowed(
        &self,
        plugin_id: &str,
        now_ms: u64,
    ) -> Result<(), WatchdogRecoveryError> {
        if now_ms < self.next_allowed_restart_ms {
            return Err(WatchdogRecoveryError::RestartBackoffActive {
                plugin_id: plugin_id.to_string(),
                earliest_restart_ms: self.next_allowed_restart_ms,
                current_ms: now_ms,
            });
        }
        Ok(())
    }

    pub fn mark_restart_executed(&mut self) {
        self.total_restarts = self.total_restarts.saturating_add(1);
    }

    pub fn record_healthy_tick(&mut self, now_ms: u64) -> bool {
        match self.healthy_since_ms {
            None => {
                self.healthy_since_ms = Some(now_ms);
                false
            }
            Some(since_ms) => {
                if now_ms.saturating_sub(since_ms) >= self.config.reset_after_healthy_ms
                    && self.consecutive_attempts > 0
                {
                    self.consecutive_attempts = 0;
                    self.next_allowed_restart_ms = 0;
                    true
                } else {
                    false
                }
            }
        }
    }

    pub fn manual_reset(&mut self) {
        self.consecutive_attempts = 0;
        self.next_allowed_restart_ms = 0;
        self.healthy_since_ms = None;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BypassTarget {
    WetActive,
    Bypassed,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BypassMixStats {
    pub frames_processed: usize,
    pub sanitized_wet_samples: usize,
    pub start_bypass_progress: f64,
    pub end_bypass_progress: f64,
    pub max_sample_delta: f32,
    pub target: BypassTarget,
}

#[derive(Debug, Clone)]
pub struct AntiClickBypassSmoother {
    config: AntiClickBypassConfig,
    target: BypassTarget,
    bypass_progress: f64,
    step_per_sample: f64,
    last_output_sample: Option<f32>,
    total_sanitized_samples: u64,
}

impl AntiClickBypassSmoother {
    pub fn new(config: AntiClickBypassConfig) -> Result<Self, WatchdogRecoveryError> {
        config.validate()?;
        let samples = config.crossfade_samples();
        Ok(Self {
            config,
            target: BypassTarget::WetActive,
            bypass_progress: 0.0,
            step_per_sample: 1.0 / (samples as f64),
            last_output_sample: None,
            total_sanitized_samples: 0,
        })
    }

    pub fn set_target(&mut self, target: BypassTarget) {
        self.target = target;
    }

    pub fn target(&self) -> BypassTarget {
        self.target
    }

    pub fn bypass_progress(&self) -> f64 {
        self.bypass_progress
    }

    pub fn total_sanitized_samples(&self) -> u64 {
        self.total_sanitized_samples
    }

    pub fn is_fully_bypassed(&self) -> bool {
        self.target == BypassTarget::Bypassed && (self.bypass_progress - 1.0).abs() <= 1e-9
    }

    pub fn is_fully_wet(&self) -> bool {
        self.target == BypassTarget::WetActive && self.bypass_progress.abs() <= 1e-9
    }

    pub fn compute_gains(&self, progress: f64) -> (f64, f64) {
        let t = progress.clamp(0.0, 1.0);
        let (wet, dry_raw) = match self.config.curve {
            CrossfadeCurve::Linear => (1.0 - t, t),
            CrossfadeCurve::EqualPowerCosine => {
                let angle = t * FRAC_PI_2;
                (angle.cos(), angle.sin())
            }
            CrossfadeCurve::SmoothStep => {
                let s = t * t * (3.0 - 2.0 * t);
                (1.0 - s, s)
            }
        };
        let fallback_scale = match self.config.fallback_mode {
            BypassFallbackMode::DryPassthrough => 1.0,
            BypassFallbackMode::SilentMute => 0.0,
            BypassFallbackMode::AttenuatedDry { gain_linear } => gain_linear,
        };
        (wet, dry_raw * fallback_scale)
    }

    pub fn process_block(
        &mut self,
        dry_in: &[f32],
        wet_in: Option<&[f32]>,
        out: &mut [f32],
    ) -> Result<BypassMixStats, WatchdogRecoveryError> {
        if dry_in.len() != out.len() {
            return Err(WatchdogRecoveryError::InvalidAudioBuffer {
                reason: format!(
                    "干信号长度（{}）与输出缓冲区长度（{}）不一致",
                    dry_in.len(),
                    out.len()
                ),
            });
        }
        if let Some(wet) = wet_in
            && wet.len() != out.len()
        {
            return Err(WatchdogRecoveryError::InvalidAudioBuffer {
                reason: format!(
                    "湿信号长度（{}）与输出缓冲区长度（{}）不一致",
                    wet.len(),
                    out.len()
                ),
            });
        }
        let start_progress = self.bypass_progress;
        let mut sanitized = 0usize;
        let mut max_delta = 0.0f32;
        let clamp_limit = self.config.dc_offset_clamp_limit as f32;

        for (idx, dst) in out.iter_mut().enumerate() {
            match self.target {
                BypassTarget::Bypassed => {
                    self.bypass_progress = (self.bypass_progress + self.step_per_sample).min(1.0);
                }
                BypassTarget::WetActive => {
                    self.bypass_progress = (self.bypass_progress - self.step_per_sample).max(0.0);
                }
            }
            let (wet_gain, dry_gain) = self.compute_gains(self.bypass_progress);
            let dry_raw = dry_in[idx];
            let dry_sample = if dry_raw.is_finite() { dry_raw } else { 0.0 };
            let wet_sample = match wet_in {
                Some(wet_buf) => {
                    let w = wet_buf[idx];
                    if !w.is_finite() || w.abs() > clamp_limit {
                        sanitized = sanitized.saturating_add(1);
                        self.total_sanitized_samples =
                            self.total_sanitized_samples.saturating_add(1);
                        0.0
                    } else {
                        w
                    }
                }
                None => 0.0,
            };
            let mixed =
                (f64::from(wet_sample) * wet_gain + f64::from(dry_sample) * dry_gain) as f32;
            if let Some(prev) = self.last_output_sample {
                let delta = (mixed - prev).abs();
                if delta > max_delta {
                    max_delta = delta;
                }
            }
            self.last_output_sample = Some(mixed);
            *dst = mixed;
        }

        Ok(BypassMixStats {
            frames_processed: out.len(),
            sanitized_wet_samples: sanitized,
            start_bypass_progress: start_progress,
            end_bypass_progress: self.bypass_progress,
            max_sample_delta: max_delta,
            target: self.target,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PluginStateSnapshot {
    pub plugin_id: String,
    pub schema_version: u32,
    pub revision: u64,
    pub captured_at_ms: u64,
    pub parameter_values: BTreeMap<u32, f64>,
    pub opaque_blob: Vec<u8>,
    pub checksum_fnv1a64: u64,
}

impl PluginStateSnapshot {
    pub fn build(
        plugin_id: String,
        schema_version: u32,
        revision: u64,
        captured_at_ms: u64,
        parameter_values: BTreeMap<u32, f64>,
        opaque_blob: Vec<u8>,
    ) -> Result<Self, WatchdogRecoveryError> {
        if parameter_values.is_empty() && opaque_blob.is_empty() {
            return Err(WatchdogRecoveryError::SnapshotPayloadEmpty { plugin_id });
        }
        for (param_id, val) in &parameter_values {
            if !val.is_finite() {
                return Err(WatchdogRecoveryError::InvalidConfiguration {
                    field: format!("parameter_values[{param_id}]"),
                    reason: "插件状态快照参数值必须为有限浮点数".to_string(),
                });
            }
        }
        let checksum_fnv1a64 = compute_snapshot_checksum(
            &plugin_id,
            schema_version,
            revision,
            &parameter_values,
            &opaque_blob,
        );
        Ok(Self {
            plugin_id,
            schema_version,
            revision,
            captured_at_ms,
            parameter_values,
            opaque_blob,
            checksum_fnv1a64,
        })
    }

    pub fn verify_integrity(
        &self,
        expected_schema_version: u32,
    ) -> Result<(), WatchdogRecoveryError> {
        if self.schema_version != expected_schema_version {
            return Err(WatchdogRecoveryError::SnapshotVersionIncompatible {
                plugin_id: self.plugin_id.clone(),
                snapshot_schema: self.schema_version,
                current_schema: expected_schema_version,
            });
        }
        let actual = compute_snapshot_checksum(
            &self.plugin_id,
            self.schema_version,
            self.revision,
            &self.parameter_values,
            &self.opaque_blob,
        );
        if actual != self.checksum_fnv1a64 {
            return Err(WatchdogRecoveryError::SnapshotCorrupted {
                plugin_id: self.plugin_id.clone(),
                expected_checksum: self.checksum_fnv1a64,
                actual_checksum: actual,
            });
        }
        Ok(())
    }
}

pub fn compute_snapshot_checksum(
    plugin_id: &str,
    schema_version: u32,
    revision: u64,
    parameter_values: &BTreeMap<u32, f64>,
    opaque_blob: &[u8],
) -> u64 {
    let mut hasher = Fnv1a64::new();
    hasher.write_str(plugin_id);
    hasher.write_u32(schema_version);
    hasher.write_u64(revision);
    hasher.write_u64(parameter_values.len() as u64);
    for (param_id, value) in parameter_values {
        hasher.write_u32(*param_id);
        let canonical = if *value == 0.0 { 0.0f64 } else { *value };
        hasher.write_u64(canonical.to_bits());
    }
    hasher.write_u64(opaque_blob.len() as u64);
    hasher.write_bytes(opaque_blob);
    hasher.finish()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotRestoreReport {
    pub plugin_id: String,
    pub restored_revision: u64,
    pub parameter_count: usize,
    pub blob_bytes: usize,
    pub skipped_corrupted_count: usize,
    pub checksum_verified: bool,
    pub summary_zh: String,
}

#[derive(Debug, Clone)]
pub struct SnapshotVault {
    max_per_plugin: usize,
    buckets: BTreeMap<String, Vec<PluginStateSnapshot>>,
    next_revisions: BTreeMap<String, u64>,
}

impl Default for SnapshotVault {
    fn default() -> Self {
        Self {
            max_per_plugin: MAX_SNAPSHOTS_PER_PLUGIN,
            buckets: BTreeMap::new(),
            next_revisions: BTreeMap::new(),
        }
    }
}

impl SnapshotVault {
    pub fn with_capacity(max_per_plugin: usize) -> Result<Self, WatchdogRecoveryError> {
        if max_per_plugin == 0 {
            return Err(WatchdogRecoveryError::InvalidConfiguration {
                field: "max_per_plugin".to_string(),
                reason: "单插件快照保留上限至少为 1".to_string(),
            });
        }
        Ok(Self {
            max_per_plugin,
            buckets: BTreeMap::new(),
            next_revisions: BTreeMap::new(),
        })
    }

    pub fn save_snapshot(
        &mut self,
        plugin_id: &str,
        schema_version: u32,
        captured_at_ms: u64,
        parameter_values: BTreeMap<u32, f64>,
        opaque_blob: Vec<u8>,
    ) -> Result<PluginStateSnapshot, WatchdogRecoveryError> {
        let revision = self
            .next_revisions
            .get(plugin_id)
            .map_or(0, |v| *v)
            .saturating_add(1);
        let snapshot = PluginStateSnapshot::build(
            plugin_id.to_string(),
            schema_version,
            revision,
            captured_at_ms,
            parameter_values,
            opaque_blob,
        )?;
        self.next_revisions.insert(plugin_id.to_string(), revision);
        let list = self.buckets.entry(plugin_id.to_string()).or_default();
        list.push(snapshot.clone());
        while list.len() > self.max_per_plugin {
            list.remove(0);
        }
        Ok(snapshot)
    }

    pub fn corrupt_latest_for_verification(
        &mut self,
        plugin_id: &str,
        byte_xor_mask: u8,
    ) -> Result<(), WatchdogRecoveryError> {
        let list = self.buckets.get_mut(plugin_id).ok_or_else(|| {
            WatchdogRecoveryError::SnapshotNotFound {
                plugin_id: plugin_id.to_string(),
            }
        })?;
        let latest = list
            .last_mut()
            .ok_or_else(|| WatchdogRecoveryError::SnapshotNotFound {
                plugin_id: plugin_id.to_string(),
            })?;
        if let Some(first) = latest.opaque_blob.first_mut() {
            *first ^= byte_xor_mask;
        } else {
            latest.checksum_fnv1a64 ^= u64::from(byte_xor_mask).max(1);
        }
        Ok(())
    }

    pub fn snapshot_count(&self, plugin_id: &str) -> usize {
        self.buckets.get(plugin_id).map_or(0, Vec::len)
    }

    pub fn restore_latest_valid(
        &self,
        plugin_id: &str,
        expected_schema_version: u32,
    ) -> Result<(PluginStateSnapshot, SnapshotRestoreReport), WatchdogRecoveryError> {
        let list =
            self.buckets
                .get(plugin_id)
                .ok_or_else(|| WatchdogRecoveryError::SnapshotNotFound {
                    plugin_id: plugin_id.to_string(),
                })?;
        if list.is_empty() {
            return Err(WatchdogRecoveryError::SnapshotNotFound {
                plugin_id: plugin_id.to_string(),
            });
        }
        let mut skipped_corrupted = 0usize;
        let mut last_error: Option<WatchdogRecoveryError> = None;
        for snap in list.iter().rev() {
            match snap.verify_integrity(expected_schema_version) {
                Ok(()) => {
                    let report = SnapshotRestoreReport {
                        plugin_id: plugin_id.to_string(),
                        restored_revision: snap.revision,
                        parameter_count: snap.parameter_values.len(),
                        blob_bytes: snap.opaque_blob.len(),
                        skipped_corrupted_count: skipped_corrupted,
                        checksum_verified: true,
                        summary_zh: format!(
                            "已通过 FNV-1a 校验恢复插件“{plugin_id}”修订版 #{}（参数 {} 项，状态块 {} 字节，跳过损坏快照 {} 份）",
                            snap.revision,
                            snap.parameter_values.len(),
                            snap.opaque_blob.len(),
                            skipped_corrupted
                        ),
                    };
                    return Ok((snap.clone(), report));
                }
                Err(err) => {
                    skipped_corrupted = skipped_corrupted.saturating_add(1);
                    last_error = Some(err);
                }
            }
        }
        match last_error {
            Some(err) => Err(err),
            None => Err(WatchdogRecoveryError::SnapshotNotFound {
                plugin_id: plugin_id.to_string(),
            }),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallbackEvaluation {
    pub state: PluginHealthState,
    pub bypass_target: BypassTarget,
    pub escalated_crash: bool,
    pub backoff_reset: bool,
    pub note_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrashHandlingOutcome {
    pub state: PluginHealthState,
    pub bypass_target: BypassTarget,
    pub circuit_outcome: CircuitTripOutcome,
    pub restart_plan: Option<RestartPlan>,
    pub note_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RecoveryAttemptOutcome {
    pub state: PluginHealthState,
    pub bypass_target: BypassTarget,
    pub restored_snapshot: Option<SnapshotRestoreReport>,
    pub note_zh: String,
}

#[derive(Debug, Clone)]
pub struct PluginInstanceRecord {
    plugin_id: String,
    schema_version: u32,
    policy: PluginWatchdogPolicy,
    state: PluginHealthState,
    last_timestamp_ms: u64,
    last_heartbeat_ms: u64,
    consecutive_slow_blocks: u32,
    consecutive_timeout_blocks: u32,
    recovering_clean_blocks: u32,
    breaker: SlidingWindowCircuitBreaker,
    backoff: ExponentialBackoffController,
    bypass: AntiClickBypassSmoother,
    transition_seq: u64,
    transitions: VecDeque<HealthTransitionRecord>,
}

impl PluginInstanceRecord {
    fn new(
        plugin_id: String,
        schema_version: u32,
        policy: PluginWatchdogPolicy,
        now_ms: u64,
    ) -> Result<Self, WatchdogRecoveryError> {
        policy.validate()?;
        let breaker = SlidingWindowCircuitBreaker::new(policy.circuit_breaker.clone())?;
        let backoff = ExponentialBackoffController::new(policy.backoff.clone())?;
        let bypass = AntiClickBypassSmoother::new(policy.bypass.clone())?;
        Ok(Self {
            plugin_id,
            schema_version,
            policy,
            state: PluginHealthState::Healthy,
            last_timestamp_ms: now_ms,
            last_heartbeat_ms: now_ms,
            consecutive_slow_blocks: 0,
            consecutive_timeout_blocks: 0,
            recovering_clean_blocks: 0,
            breaker,
            backoff,
            bypass,
            transition_seq: 0,
            transitions: VecDeque::new(),
        })
    }

    pub fn health_state(&self) -> PluginHealthState {
        self.state
    }

    pub fn schema_version(&self) -> u32 {
        self.schema_version
    }

    pub fn breaker_state(&self) -> CircuitBreakerState {
        self.breaker.state()
    }

    pub fn bypass_smoother(&self) -> &AntiClickBypassSmoother {
        &self.bypass
    }

    pub fn backoff_controller(&self) -> &ExponentialBackoffController {
        &self.backoff
    }

    pub fn transitions(&self) -> &VecDeque<HealthTransitionRecord> {
        &self.transitions
    }

    fn verify_monotonic_time(&mut self, now_ms: u64) -> Result<(), WatchdogRecoveryError> {
        if now_ms < self.last_timestamp_ms {
            return Err(WatchdogRecoveryError::NonMonotonicTimestamp {
                plugin_id: self.plugin_id.clone(),
                last_ms: self.last_timestamp_ms,
                provided_ms: now_ms,
            });
        }
        self.last_timestamp_ms = now_ms;
        Ok(())
    }

    fn transition_to(
        &mut self,
        next: PluginHealthState,
        now_ms: u64,
        reason_zh: String,
    ) -> Result<(), WatchdogRecoveryError> {
        if !self.state.can_transition_to(next) {
            return Err(WatchdogRecoveryError::InvalidStateTransition {
                plugin_id: self.plugin_id.clone(),
                from: self.state,
                to: next,
                reason: reason_zh,
            });
        }
        if self.state != next {
            self.transition_seq = self.transition_seq.saturating_add(1);
            let record = HealthTransitionRecord {
                seq: self.transition_seq,
                timestamp_ms: now_ms,
                from: self.state,
                to: next,
                reason_zh,
            };
            self.transitions.push_back(record);
            while self.transitions.len() > MAX_TRANSITION_HISTORY {
                self.transitions.pop_front();
            }
            self.state = next;
        }
        if self.state.requires_bypass() {
            self.bypass.set_target(BypassTarget::Bypassed);
        } else {
            self.bypass.set_target(BypassTarget::WetActive);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SupervisorDiagnosticReport {
    pub evaluated_at_ms: u64,
    pub total_plugins: usize,
    pub state_counts: BTreeMap<PluginHealthState, usize>,
    pub quarantined_plugins: BTreeSet<String>,
    pub total_crashes: u64,
    pub total_restarts: u64,
    pub total_sanitized_wet_samples: u64,
    pub state_fingerprint_fnv1a64: u64,
    pub summary_zh: String,
}

#[derive(Debug, Clone)]
pub struct PluginWatchdogSupervisor {
    plugins: BTreeMap<String, PluginInstanceRecord>,
    snapshots: SnapshotVault,
}

impl Default for PluginWatchdogSupervisor {
    fn default() -> Self {
        Self::new()
    }
}

impl PluginWatchdogSupervisor {
    pub fn new() -> Self {
        Self {
            plugins: BTreeMap::new(),
            snapshots: SnapshotVault::default(),
        }
    }

    pub fn with_snapshot_capacity(max_per_plugin: usize) -> Result<Self, WatchdogRecoveryError> {
        Ok(Self {
            plugins: BTreeMap::new(),
            snapshots: SnapshotVault::with_capacity(max_per_plugin)?,
        })
    }

    pub fn register_plugin(
        &mut self,
        plugin_id: &str,
        schema_version: u32,
        policy: PluginWatchdogPolicy,
        now_ms: u64,
    ) -> Result<(), WatchdogRecoveryError> {
        if plugin_id.trim().is_empty() {
            return Err(WatchdogRecoveryError::InvalidConfiguration {
                field: "plugin_id".to_string(),
                reason: "插件实例标识不得为空".to_string(),
            });
        }
        if self.plugins.contains_key(plugin_id) {
            return Err(WatchdogRecoveryError::PluginAlreadyRegistered {
                plugin_id: plugin_id.to_string(),
            });
        }
        let record =
            PluginInstanceRecord::new(plugin_id.to_string(), schema_version, policy, now_ms)?;
        self.plugins.insert(plugin_id.to_string(), record);
        Ok(())
    }

    pub fn plugin_record(
        &self,
        plugin_id: &str,
    ) -> Result<&PluginInstanceRecord, WatchdogRecoveryError> {
        self.plugins
            .get(plugin_id)
            .ok_or_else(|| WatchdogRecoveryError::PluginNotFound {
                plugin_id: plugin_id.to_string(),
            })
    }

    pub fn snapshot_vault(&self) -> &SnapshotVault {
        &self.snapshots
    }

    pub fn snapshot_vault_mut(&mut self) -> &mut SnapshotVault {
        &mut self.snapshots
    }

    pub fn save_plugin_snapshot(
        &mut self,
        plugin_id: &str,
        parameter_values: BTreeMap<u32, f64>,
        opaque_blob: Vec<u8>,
        now_ms: u64,
    ) -> Result<PluginStateSnapshot, WatchdogRecoveryError> {
        let schema_version = {
            let rec = self.plugins.get_mut(plugin_id).ok_or_else(|| {
                WatchdogRecoveryError::PluginNotFound {
                    plugin_id: plugin_id.to_string(),
                }
            })?;
            rec.verify_monotonic_time(now_ms)?;
            rec.schema_version
        };
        self.snapshots.save_snapshot(
            plugin_id,
            schema_version,
            now_ms,
            parameter_values,
            opaque_blob,
        )
    }

    pub fn report_heartbeat(
        &mut self,
        plugin_id: &str,
        now_ms: u64,
    ) -> Result<PluginHealthState, WatchdogRecoveryError> {
        let rec = self.plugins.get_mut(plugin_id).ok_or_else(|| {
            WatchdogRecoveryError::PluginNotFound {
                plugin_id: plugin_id.to_string(),
            }
        })?;
        rec.verify_monotonic_time(now_ms)?;
        rec.last_heartbeat_ms = now_ms;
        Ok(rec.state)
    }

    pub fn poll_heartbeat_timeouts(
        &mut self,
        now_ms: u64,
    ) -> Result<BTreeSet<String>, WatchdogRecoveryError> {
        let mut timed_out_ids = BTreeSet::new();
        for (id, rec) in &mut self.plugins {
            if now_ms < rec.last_timestamp_ms {
                return Err(WatchdogRecoveryError::NonMonotonicTimestamp {
                    plugin_id: id.clone(),
                    last_ms: rec.last_timestamp_ms,
                    provided_ms: now_ms,
                });
            }
            rec.last_timestamp_ms = now_ms;
            if rec.state.is_operational()
                && now_ms.saturating_sub(rec.last_heartbeat_ms)
                    > rec.policy.watchdog.heartbeat_grace_ms
            {
                rec.transition_to(
                    PluginHealthState::TimedOut,
                    now_ms,
                    format!(
                        "心跳静默超过宽限期（{} 毫秒），自动切入无声旁路",
                        rec.policy.watchdog.heartbeat_grace_ms
                    ),
                )?;
                timed_out_ids.insert(id.clone());
            }
        }
        Ok(timed_out_ids)
    }

    pub fn report_audio_callback(
        &mut self,
        plugin_id: &str,
        elapsed_us: u64,
        now_ms: u64,
    ) -> Result<CallbackEvaluation, WatchdogRecoveryError> {
        let rec = self.plugins.get_mut(plugin_id).ok_or_else(|| {
            WatchdogRecoveryError::PluginNotFound {
                plugin_id: plugin_id.to_string(),
            }
        })?;
        rec.verify_monotonic_time(now_ms)?;
        rec.last_heartbeat_ms = now_ms;

        if matches!(
            rec.state,
            PluginHealthState::Crashed | PluginHealthState::Quarantined
        ) {
            return Err(WatchdogRecoveryError::InvalidStateTransition {
                plugin_id: plugin_id.to_string(),
                from: rec.state,
                to: PluginHealthState::Healthy,
                reason: "插件处于崩溃或隔离熔断状态，必须先执行受控重启恢复".to_string(),
            });
        }

        if elapsed_us >= rec.policy.watchdog.hard_timeout_us {
            rec.consecutive_timeout_blocks = rec.consecutive_timeout_blocks.saturating_add(1);
            rec.consecutive_slow_blocks = 0;
            rec.recovering_clean_blocks = 0;
            if rec.consecutive_timeout_blocks >= rec.policy.watchdog.consecutive_timeout_limit {
                rec.consecutive_timeout_blocks = 0;
                let crash_out =
                    self.report_process_crash(plugin_id, CrashKind::WatchdogKillTimeout, now_ms)?;
                return Ok(CallbackEvaluation {
                    state: crash_out.state,
                    bypass_target: crash_out.bypass_target,
                    escalated_crash: true,
                    backoff_reset: false,
                    note_zh: format!("连续音频回调硬超时触发看门狗强杀：{}", crash_out.note_zh),
                });
            }
            rec.transition_to(
                PluginHealthState::TimedOut,
                now_ms,
                format!("单块音频回调耗时 {elapsed_us} 微秒，超过硬超时阈值"),
            )?;
            return Ok(CallbackEvaluation {
                state: rec.state,
                bypass_target: rec.bypass.target(),
                escalated_crash: false,
                backoff_reset: false,
                note_zh: "检测到处理超时，已触发平滑无声旁路保护".to_string(),
            });
        }

        rec.consecutive_timeout_blocks = 0;
        if elapsed_us >= rec.policy.watchdog.slow_warning_threshold_us {
            rec.consecutive_slow_blocks = rec.consecutive_slow_blocks.saturating_add(1);
            if rec.state == PluginHealthState::Recovering {
                rec.recovering_clean_blocks = 0;
                return Ok(CallbackEvaluation {
                    state: rec.state,
                    bypass_target: rec.bypass.target(),
                    escalated_crash: false,
                    backoff_reset: false,
                    note_zh: "恢复校验阶段出现响应缓慢，重置连续健康块计数".to_string(),
                });
            }
            if rec.consecutive_slow_blocks >= rec.policy.watchdog.consecutive_slow_limit {
                rec.transition_to(
                    PluginHealthState::SlowWarning,
                    now_ms,
                    format!(
                        "连续 {} 块回调超过缓慢告警阈值",
                        rec.consecutive_slow_blocks
                    ),
                )?;
            }
            return Ok(CallbackEvaluation {
                state: rec.state,
                bypass_target: rec.bypass.target(),
                escalated_crash: false,
                backoff_reset: false,
                note_zh: format!("回调耗时 {elapsed_us} 微秒，进入响应缓慢观测"),
            });
        }

        rec.consecutive_slow_blocks = 0;
        if rec.state == PluginHealthState::Recovering {
            rec.recovering_clean_blocks = rec.recovering_clean_blocks.saturating_add(1);
            rec.breaker.record_healthy_block(now_ms);
            if rec.recovering_clean_blocks >= rec.policy.watchdog.healthy_confirm_blocks {
                rec.recovering_clean_blocks = 0;
                rec.transition_to(
                    PluginHealthState::Healthy,
                    now_ms,
                    "恢复校验阶段连续健康块达标，平滑切回湿信号".to_string(),
                )?;
                let reset = rec.backoff.record_healthy_tick(now_ms);
                return Ok(CallbackEvaluation {
                    state: rec.state,
                    bypass_target: rec.bypass.target(),
                    escalated_crash: false,
                    backoff_reset: reset,
                    note_zh: "插件恢复校验通过，已重新切入湿信号通道".to_string(),
                });
            }
            return Ok(CallbackEvaluation {
                state: rec.state,
                bypass_target: rec.bypass.target(),
                escalated_crash: false,
                backoff_reset: false,
                note_zh: format!(
                    "恢复校验进度 {}/{}",
                    rec.recovering_clean_blocks, rec.policy.watchdog.healthy_confirm_blocks
                ),
            });
        }

        if rec.state != PluginHealthState::Healthy {
            rec.transition_to(
                PluginHealthState::Healthy,
                now_ms,
                "音频回调恢复正常耗时".to_string(),
            )?;
        }
        let backoff_reset = rec.backoff.record_healthy_tick(now_ms);
        Ok(CallbackEvaluation {
            state: rec.state,
            bypass_target: rec.bypass.target(),
            escalated_crash: false,
            backoff_reset,
            note_zh: "音频回调健康".to_string(),
        })
    }

    pub fn report_process_crash(
        &mut self,
        plugin_id: &str,
        kind: CrashKind,
        now_ms: u64,
    ) -> Result<CrashHandlingOutcome, WatchdogRecoveryError> {
        let rec = self.plugins.get_mut(plugin_id).ok_or_else(|| {
            WatchdogRecoveryError::PluginNotFound {
                plugin_id: plugin_id.to_string(),
            }
        })?;
        rec.verify_monotonic_time(now_ms)?;
        rec.consecutive_slow_blocks = 0;
        rec.consecutive_timeout_blocks = 0;
        rec.recovering_clean_blocks = 0;

        let circuit_outcome = rec.breaker.record_crash(now_ms, kind);
        if circuit_outcome.tripped_quarantine {
            rec.transition_to(
                PluginHealthState::Quarantined,
                now_ms,
                format!(
                    "滑动时间窗内累计崩溃 {} 次（原因：{}），触发熔断隔离",
                    circuit_outcome.crashes_in_window,
                    kind.label_zh()
                ),
            )?;
            return Ok(CrashHandlingOutcome {
                state: rec.state,
                bypass_target: rec.bypass.target(),
                circuit_outcome,
                restart_plan: None,
                note_zh: "已触发滑动时间窗崩溃熔断器，插件被自动隔离并维持无声旁路".to_string(),
            });
        }

        match rec.backoff.schedule_next_restart(plugin_id, now_ms) {
            Ok(plan) => {
                rec.transition_to(
                    PluginHealthState::Crashed,
                    now_ms,
                    format!(
                        "进程崩溃（{}），已排程第 {} 次退避重启（延迟 {} 毫秒）",
                        kind.label_zh(),
                        plan.attempt_index.saturating_add(1),
                        plan.effective_delay_ms
                    ),
                )?;
                Ok(CrashHandlingOutcome {
                    state: rec.state,
                    bypass_target: rec.bypass.target(),
                    circuit_outcome,
                    restart_plan: Some(plan),
                    note_zh: "已捕获外部插件进程崩溃，切入平滑旁路并生成指数退避重启计划"
                        .to_string(),
                })
            }
            Err(WatchdogRecoveryError::RestartBudgetExhausted { max_attempts, .. }) => {
                rec.breaker.force_open(now_ms);
                rec.transition_to(
                    PluginHealthState::Quarantined,
                    now_ms,
                    format!("连续重启次数达到上限（{max_attempts} 次），强制升级为熔断隔离"),
                )?;
                let updated_outcome = CircuitTripOutcome {
                    crashes_in_window: circuit_outcome.crashes_in_window,
                    tripped_quarantine: true,
                    breaker_state: rec.breaker.state(),
                };
                Ok(CrashHandlingOutcome {
                    state: rec.state,
                    bypass_target: rec.bypass.target(),
                    circuit_outcome: updated_outcome,
                    restart_plan: None,
                    note_zh: "连续重启预算耗尽，已强制进入熔断隔离状态".to_string(),
                })
            }
            Err(err) => Err(err),
        }
    }

    pub fn attempt_restart_and_recover(
        &mut self,
        plugin_id: &str,
        current_schema_version: u32,
        require_snapshot: bool,
        now_ms: u64,
    ) -> Result<RecoveryAttemptOutcome, WatchdogRecoveryError> {
        let rec = self.plugins.get_mut(plugin_id).ok_or_else(|| {
            WatchdogRecoveryError::PluginNotFound {
                plugin_id: plugin_id.to_string(),
            }
        })?;
        rec.verify_monotonic_time(now_ms)?;

        if rec.state == PluginHealthState::Quarantined {
            let evaluated = rec.breaker.evaluate_cooldown(now_ms);
            if let CircuitBreakerState::Open {
                cooldown_until_ms, ..
            } = evaluated
            {
                return Err(WatchdogRecoveryError::PluginQuarantined {
                    plugin_id: plugin_id.to_string(),
                    cooldown_until_ms,
                });
            }
        } else if !matches!(
            rec.state,
            PluginHealthState::Crashed | PluginHealthState::TimedOut
        ) {
            return Err(WatchdogRecoveryError::InvalidStateTransition {
                plugin_id: plugin_id.to_string(),
                from: rec.state,
                to: PluginHealthState::Recovering,
                reason: "仅允许从崩溃、超时或冷却期满的隔离状态发起恢复".to_string(),
            });
        }

        rec.backoff.verify_restart_allowed(plugin_id, now_ms)?;

        let restored_snapshot = match self
            .snapshots
            .restore_latest_valid(plugin_id, current_schema_version)
        {
            Ok((_snap, report)) => Some(report),
            Err(WatchdogRecoveryError::SnapshotNotFound { .. }) if !require_snapshot => None,
            Err(err) => return Err(err),
        };

        rec.schema_version = current_schema_version;
        rec.backoff.mark_restart_executed();
        rec.last_heartbeat_ms = now_ms;
        rec.recovering_clean_blocks = 0;
        rec.transition_to(
            PluginHealthState::Recovering,
            now_ms,
            "受控重启完成并进入恢复校验阶段，继续保持旁路直至健康块达标".to_string(),
        )?;

        let note_zh = match &restored_snapshot {
            Some(rep) => format!("插件受控重启成功并已校验状态快照：{}", rep.summary_zh),
            None => "插件以干净初始状态受控重启，进入恢复校验阶段".to_string(),
        };
        Ok(RecoveryAttemptOutcome {
            state: rec.state,
            bypass_target: rec.bypass.target(),
            restored_snapshot,
            note_zh,
        })
    }

    pub fn manual_release_quarantine(
        &mut self,
        plugin_id: &str,
        now_ms: u64,
    ) -> Result<PluginHealthState, WatchdogRecoveryError> {
        let rec = self.plugins.get_mut(plugin_id).ok_or_else(|| {
            WatchdogRecoveryError::PluginNotFound {
                plugin_id: plugin_id.to_string(),
            }
        })?;
        rec.verify_monotonic_time(now_ms)?;
        if rec.state != PluginHealthState::Quarantined {
            return Err(WatchdogRecoveryError::InvalidStateTransition {
                plugin_id: plugin_id.to_string(),
                from: rec.state,
                to: PluginHealthState::Recovering,
                reason: "插件当前未处于隔离熔断状态，无需人工解除隔离".to_string(),
            });
        }
        rec.breaker.manual_reset();
        rec.backoff.manual_reset();
        rec.last_heartbeat_ms = now_ms;
        rec.recovering_clean_blocks = 0;
        rec.transition_to(
            PluginHealthState::Recovering,
            now_ms,
            "已人工解除熔断隔离并重置退避计数，进入恢复校验阶段".to_string(),
        )?;
        Ok(rec.state)
    }

    pub fn process_plugin_audio_block(
        &mut self,
        plugin_id: &str,
        dry_in: &[f32],
        wet_in: Option<&[f32]>,
        out: &mut [f32],
    ) -> Result<BypassMixStats, WatchdogRecoveryError> {
        let rec = self.plugins.get_mut(plugin_id).ok_or_else(|| {
            WatchdogRecoveryError::PluginNotFound {
                plugin_id: plugin_id.to_string(),
            }
        })?;
        rec.bypass.process_block(dry_in, wet_in, out)
    }

    pub fn diagnostic_report(&self, evaluated_at_ms: u64) -> SupervisorDiagnosticReport {
        let mut state_counts = BTreeMap::new();
        let mut quarantined_plugins = BTreeSet::new();
        let mut total_crashes = 0u64;
        let mut total_restarts = 0u64;
        let mut total_sanitized = 0u64;
        let mut hasher = Fnv1a64::new();
        hasher.write_u64(evaluated_at_ms);

        for (id, rec) in &self.plugins {
            *state_counts.entry(rec.state).or_insert(0) += 1;
            if rec.state == PluginHealthState::Quarantined {
                quarantined_plugins.insert(id.clone());
            }
            total_crashes = total_crashes.saturating_add(rec.breaker.total_crashes());
            total_restarts = total_restarts.saturating_add(rec.backoff.total_restarts());
            total_sanitized = total_sanitized.saturating_add(rec.bypass.total_sanitized_samples());

            hasher.write_str(id);
            hasher.write_u8(rec.state.code_byte());
            hasher.write_u64(rec.breaker.total_crashes());
            hasher.write_u64(rec.breaker.total_trips());
            hasher.write_u64(rec.backoff.total_restarts());
            hasher.write_u32(rec.backoff.consecutive_attempts());
            for ev in &rec.breaker.events {
                hasher.write_u64(ev.timestamp_ms);
                ev.kind.hash_into(&mut hasher);
            }
        }

        let summary_zh = format!(
            "监管插件总数 {}，隔离熔断 {} 个，累计崩溃 {} 次，受控重启 {} 次，拦截异常湿采样 {} 个",
            self.plugins.len(),
            quarantined_plugins.len(),
            total_crashes,
            total_restarts,
            total_sanitized
        );

        SupervisorDiagnosticReport {
            evaluated_at_ms,
            total_plugins: self.plugins.len(),
            state_counts,
            quarantined_plugins,
            total_crashes,
            total_restarts,
            total_sanitized_wet_samples: total_sanitized,
            state_fingerprint_fnv1a64: hasher.finish(),
            summary_zh,
        }
    }
}

struct Fnv1a64 {
    state: u64,
}

impl Fnv1a64 {
    fn new() -> Self {
        Self {
            state: FNV1A_64_OFFSET,
        }
    }

    fn write_bytes(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.state ^= u64::from(b);
            self.state = self.state.wrapping_mul(FNV1A_64_PRIME);
        }
    }

    fn write_u8(&mut self, v: u8) {
        self.write_bytes(&[v]);
    }

    fn write_u32(&mut self, v: u32) {
        self.write_bytes(&v.to_le_bytes());
    }

    fn write_i32(&mut self, v: i32) {
        self.write_bytes(&v.to_le_bytes());
    }

    fn write_u64(&mut self, v: u64) {
        self.write_bytes(&v.to_le_bytes());
    }

    fn write_str(&mut self, s: &str) {
        self.write_u64(s.len() as u64);
        self.write_bytes(s.as_bytes());
    }

    fn finish(&self) -> u64 {
        self.state
    }
}

#[cfg(test)]
mod tests;

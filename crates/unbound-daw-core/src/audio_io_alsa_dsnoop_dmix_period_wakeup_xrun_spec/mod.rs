use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AlsaPluginKind {
    Dmix,
    Dsnoop,
}

impl AlsaPluginKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Dmix => "dmix",
            Self::Dsnoop => "dsnoop",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WakeupSourceMode {
    TimerFd,
    PollInterrupt,
    HybridAdaptive,
}

impl WakeupSourceMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::TimerFd => "timerfd",
            Self::PollInterrupt => "poll_interrupt",
            Self::HybridAdaptive => "hybrid_adaptive",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum XrunKind {
    Underrun,
    Overrun,
    PipeBroken,
    DeviceSuspended,
    ClientStall,
}

impl XrunKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Underrun => "欠载",
            Self::Overrun => "溢出",
            Self::PipeBroken => "管道断开",
            Self::DeviceSuspended => "设备挂起",
            Self::ClientStall => "客户端停滞",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum XrunRecoveryAction {
    KeepRunning,
    RewindAndResync,
    PrepareAndRestart,
    DropAndReopen,
    SuspendAndAlert,
}

impl XrunRecoveryAction {
    pub fn label(self) -> &'static str {
        match self {
            Self::KeepRunning => "保持运行",
            Self::RewindAndResync => "回卷重同步",
            Self::PrepareAndRestart => "重备并重启",
            Self::DropAndReopen => "丢弃并重开",
            Self::SuspendAndAlert => "挂起并告警",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WakeupPhase {
    Idle,
    Armed,
    Triggered,
    Recovering,
    Suspended,
}

impl WakeupPhase {
    pub fn label(self) -> &'static str {
        match self {
            Self::Idle => "空闲",
            Self::Armed => "已布防",
            Self::Triggered => "已触发",
            Self::Recovering => "恢复中",
            Self::Suspended => "已挂起",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PolicyError {
    InvalidSampleRate(u32),
    InvalidPeriodFrames(u32),
    InvalidPeriodCount(u32),
    InvalidChannels(u16),
    InvalidTimerSlackUs(u64),
    InvalidBackoffBounds {
        min_us: u64,
        max_us: u64,
    },
    InvalidBackoffRatio {
        num: u64,
        den: u64,
    },
    InvalidRetryBudget(u32),
    InvalidAvailThreshold {
        threshold: u32,
        buffer_frames: u32,
    },
    InvalidJitterTolerancePct(u8),
    InvalidClientLimit(usize),
    InvalidClientId,
    DuplicateClient(String),
    ClientNotFound(String),
    ClientLimitExceeded {
        limit: usize,
    },
    InvalidDriftLimitUs(i64),
    InvalidStateTransition {
        from: &'static str,
        to: &'static str,
    },
    InvalidTimestampOrder {
        current_us: u64,
        previous_us: u64,
    },
    BackoffExhausted {
        client_id: String,
        attempts: u32,
    },
}

impl fmt::Display for PolicyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate(rate) => {
                write!(f, "采样率无效：{rate} Hz（允许范围 8000..=384000）")
            }
            Self::InvalidPeriodFrames(frames) => {
                write!(f, "周期帧数无效：{frames}（允许范围 16..=8192）")
            }
            Self::InvalidPeriodCount(count) => {
                write!(f, "周期数量无效：{count}（允许范围 2..=32）")
            }
            Self::InvalidChannels(channels) => {
                write!(f, "声道数无效：{channels}（允许范围 1..=128）")
            }
            Self::InvalidTimerSlackUs(slack) => {
                write!(f, "定时器松弛值无效：{slack} 微秒（不可超过单周期时长）")
            }
            Self::InvalidBackoffBounds { min_us, max_us } => {
                write!(
                    f,
                    "退避延迟边界无效：最小 {min_us} 微秒，最大 {max_us} 微秒"
                )
            }
            Self::InvalidBackoffRatio { num, den } => {
                write!(
                    f,
                    "退避倍率无效：{num}/{den}（需满足分母大于零且倍率不小于 1）"
                )
            }
            Self::InvalidRetryBudget(budget) => {
                write!(f, "最大连续重试次数无效：{budget}（至少为 1）")
            }
            Self::InvalidAvailThreshold {
                threshold,
                buffer_frames,
            } => {
                write!(
                    f,
                    "可用帧唤醒阈值无效：{threshold}（需位于 1..={buffer_frames}）"
                )
            }
            Self::InvalidJitterTolerancePct(pct) => {
                write!(f, "抖动容限百分比无效：{pct}%（允许范围 0..=50）")
            }
            Self::InvalidClientLimit(limit) => {
                write!(f, "客户端上限无效：{limit}（至少为 1）")
            }
            Self::InvalidClientId => write!(f, "客户端标识不能为空或仅包含空白字符"),
            Self::DuplicateClient(id) => write!(f, "客户端标识已存在：{id}"),
            Self::ClientNotFound(id) => write!(f, "未找到客户端：{id}"),
            Self::ClientLimitExceeded { limit } => {
                write!(f, "共享缓冲区客户端数量已达上限：{limit}")
            }
            Self::InvalidDriftLimitUs(drift) => {
                write!(f, "时钟漂移上限无效：{drift} 微秒（必须大于零）")
            }
            Self::InvalidStateTransition { from, to } => {
                write!(f, "非法状态转换：无法从「{from}」切换至「{to}」")
            }
            Self::InvalidTimestampOrder {
                current_us,
                previous_us,
            } => {
                write!(
                    f,
                    "时间戳逆序：当前 {current_us} 微秒早于上一次 {previous_us} 微秒"
                )
            }
            Self::BackoffExhausted {
                client_id,
                attempts,
            } => {
                write!(
                    f,
                    "客户端 {client_id} 的恢复退避预算已耗尽（连续尝试 {attempts} 次）"
                )
            }
        }
    }
}

impl std::error::Error for PolicyError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackoffPolicyConfig {
    pub base_delay_us: u64,
    pub max_delay_us: u64,
    pub multiplier_num: u64,
    pub multiplier_den: u64,
    pub jitter_tolerance_pct: u8,
    pub max_consecutive_retries: u32,
    pub cooldown_clean_periods: u32,
}

impl BackoffPolicyConfig {
    pub fn default_low_latency() -> Self {
        Self {
            base_delay_us: 250,
            max_delay_us: 16_000,
            multiplier_num: 2,
            multiplier_den: 1,
            jitter_tolerance_pct: 10,
            max_consecutive_retries: 6,
            cooldown_clean_periods: 8,
        }
    }

    pub fn validate(&self) -> Result<(), PolicyError> {
        if self.base_delay_us == 0 || self.max_delay_us < self.base_delay_us {
            return Err(PolicyError::InvalidBackoffBounds {
                min_us: self.base_delay_us,
                max_us: self.max_delay_us,
            });
        }
        if self.multiplier_den == 0 || self.multiplier_num < self.multiplier_den {
            return Err(PolicyError::InvalidBackoffRatio {
                num: self.multiplier_num,
                den: self.multiplier_den,
            });
        }
        if self.jitter_tolerance_pct > 50 {
            return Err(PolicyError::InvalidJitterTolerancePct(
                self.jitter_tolerance_pct,
            ));
        }
        if self.max_consecutive_retries == 0 {
            return Err(PolicyError::InvalidRetryBudget(
                self.max_consecutive_retries,
            ));
        }
        Ok(())
    }

    pub fn compute_delay_us(&self, attempt: u32, jitter_slot: u8) -> u64 {
        if attempt == 0 {
            return 0;
        }
        let mut delay = self.base_delay_us;
        let steps = attempt.saturating_sub(1);
        for _ in 0..steps {
            let scaled = delay
                .saturating_mul(self.multiplier_num)
                .checked_div(self.multiplier_den)
                .unwrap_or(self.max_delay_us);
            if scaled >= self.max_delay_us {
                delay = self.max_delay_us;
                break;
            }
            delay = scaled;
        }
        let bounded = delay.min(self.max_delay_us);
        if self.jitter_tolerance_pct == 0 {
            return bounded;
        }
        let span = bounded
            .saturating_mul(u64::from(self.jitter_tolerance_pct))
            .checked_div(100)
            .unwrap_or(0);
        let slot = u64::from(jitter_slot % 11);
        let centered = slot.saturating_mul(span).saturating_mul(2) / 10;
        let adjusted = bounded.saturating_sub(span).saturating_add(centered);
        adjusted.clamp(self.base_delay_us, self.max_delay_us)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SharedRingSpec {
    pub plugin_kind: AlsaPluginKind,
    pub sample_rate_hz: u32,
    pub period_frames: u32,
    pub period_count: u32,
    pub channels: u16,
    pub wakeup_mode: WakeupSourceMode,
    pub timer_slack_us: u64,
    pub avail_min_frames: u32,
    pub max_drift_us: i64,
    pub max_clients: usize,
}

impl SharedRingSpec {
    pub fn default_dmix_48k() -> Self {
        Self {
            plugin_kind: AlsaPluginKind::Dmix,
            sample_rate_hz: 48_000,
            period_frames: 128,
            period_count: 4,
            channels: 2,
            wakeup_mode: WakeupSourceMode::HybridAdaptive,
            timer_slack_us: 120,
            avail_min_frames: 128,
            max_drift_us: 500,
            max_clients: 16,
        }
    }

    pub fn buffer_frames(&self) -> u32 {
        self.period_frames.saturating_mul(self.period_count)
    }

    pub fn period_duration_us(&self) -> u64 {
        if self.sample_rate_hz == 0 {
            return 0;
        }
        u64::from(self.period_frames).saturating_mul(1_000_000) / u64::from(self.sample_rate_hz)
    }

    pub fn buffer_duration_us(&self) -> u64 {
        self.period_duration_us()
            .saturating_mul(u64::from(self.period_count))
    }

    pub fn expected_wakeup_interval_us(&self) -> u64 {
        let base = self.period_duration_us();
        match self.wakeup_mode {
            WakeupSourceMode::TimerFd => base,
            WakeupSourceMode::PollInterrupt => base.saturating_sub(self.timer_slack_us / 2),
            WakeupSourceMode::HybridAdaptive => base.saturating_sub(self.timer_slack_us / 4),
        }
    }

    pub fn is_over_drift_limit(&self, observed_drift_us: i64) -> bool {
        observed_drift_us.saturating_abs() > self.max_drift_us
    }

    pub fn validate(&self) -> Result<(), PolicyError> {
        if !(8_000..=384_000).contains(&self.sample_rate_hz) {
            return Err(PolicyError::InvalidSampleRate(self.sample_rate_hz));
        }
        if !(16..=8_192).contains(&self.period_frames) {
            return Err(PolicyError::InvalidPeriodFrames(self.period_frames));
        }
        if !(2..=32).contains(&self.period_count) {
            return Err(PolicyError::InvalidPeriodCount(self.period_count));
        }
        if !(1..=128).contains(&self.channels) {
            return Err(PolicyError::InvalidChannels(self.channels));
        }
        let period_us = self.period_duration_us();
        if self.timer_slack_us > period_us {
            return Err(PolicyError::InvalidTimerSlackUs(self.timer_slack_us));
        }
        let buffer_frames = self.buffer_frames();
        if self.avail_min_frames == 0 || self.avail_min_frames > buffer_frames {
            return Err(PolicyError::InvalidAvailThreshold {
                threshold: self.avail_min_frames,
                buffer_frames,
            });
        }
        if self.max_drift_us <= 0 {
            return Err(PolicyError::InvalidDriftLimitUs(self.max_drift_us));
        }
        if self.max_clients == 0 {
            return Err(PolicyError::InvalidClientLimit(self.max_clients));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientWakeupState {
    pub client_id: String,
    pub plugin_kind: AlsaPluginKind,
    pub phase: WakeupPhase,
    pub last_hw_ptr: u64,
    pub last_appl_ptr: u64,
    pub last_wakeup_us: u64,
    pub next_deadline_us: u64,
    pub clean_periods: u32,
    pub consecutive_xruns: u32,
    pub total_xruns: u64,
    pub total_wakeups: u64,
    pub last_drift_us: i64,
    pub current_backoff_us: u64,
    pub xrun_histogram: BTreeMap<XrunKind, u64>,
    pub last_recovery_action: XrunRecoveryAction,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WakeupDecision {
    pub client_id: String,
    pub should_wakeup: bool,
    pub avail_frames: u64,
    pub drift_us: i64,
    pub next_deadline_us: u64,
    pub recommended_action: XrunRecoveryAction,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XrunEvent {
    pub client_id: String,
    pub kind: XrunKind,
    pub timestamp_us: u64,
    pub missing_frames: u64,
    pub hw_ptr: u64,
    pub appl_ptr: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryOutcome {
    pub client_id: String,
    pub action: XrunRecoveryAction,
    pub delay_us: u64,
    pub attempt: u32,
    pub phase: WakeupPhase,
    pub requires_reopen: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoordinatorSummary {
    pub total_clients: usize,
    pub active_clients: usize,
    pub recovering_clients: usize,
    pub suspended_clients: usize,
    pub total_wakeups: u64,
    pub total_xruns: u64,
    pub xrun_by_kind: BTreeMap<XrunKind, u64>,
}

#[derive(Debug, Clone)]
pub struct AlsaSharedBufferCoordinator {
    spec: SharedRingSpec,
    backoff: BackoffPolicyConfig,
    clients: BTreeMap<String, ClientWakeupState>,
    active_client_set: BTreeSet<String>,
}

impl AlsaSharedBufferCoordinator {
    pub fn new(spec: SharedRingSpec, backoff: BackoffPolicyConfig) -> Result<Self, PolicyError> {
        spec.validate()?;
        backoff.validate()?;
        Ok(Self {
            spec,
            backoff,
            clients: BTreeMap::new(),
            active_client_set: BTreeSet::new(),
        })
    }

    pub fn spec(&self) -> &SharedRingSpec {
        &self.spec
    }

    pub fn backoff(&self) -> &BackoffPolicyConfig {
        &self.backoff
    }

    pub fn clients(&self) -> &BTreeMap<String, ClientWakeupState> {
        &self.clients
    }

    pub fn active_clients(&self) -> &BTreeSet<String> {
        &self.active_client_set
    }

    pub fn register_client(
        &mut self,
        client_id: &str,
        plugin_kind: AlsaPluginKind,
        now_us: u64,
    ) -> Result<(), PolicyError> {
        let trimmed = client_id.trim();
        if trimmed.is_empty() {
            return Err(PolicyError::InvalidClientId);
        }
        if self.clients.contains_key(trimmed) {
            return Err(PolicyError::DuplicateClient(trimmed.to_string()));
        }
        if self.clients.len() >= self.spec.max_clients {
            return Err(PolicyError::ClientLimitExceeded {
                limit: self.spec.max_clients,
            });
        }
        let state = ClientWakeupState {
            client_id: trimmed.to_string(),
            plugin_kind,
            phase: WakeupPhase::Idle,
            last_hw_ptr: 0,
            last_appl_ptr: 0,
            last_wakeup_us: now_us,
            next_deadline_us: now_us.saturating_add(self.spec.expected_wakeup_interval_us()),
            clean_periods: 0,
            consecutive_xruns: 0,
            total_xruns: 0,
            total_wakeups: 0,
            last_drift_us: 0,
            current_backoff_us: 0,
            xrun_histogram: BTreeMap::new(),
            last_recovery_action: XrunRecoveryAction::KeepRunning,
        };
        self.clients.insert(trimmed.to_string(), state);
        Ok(())
    }

    pub fn unregister_client(&mut self, client_id: &str) -> Result<ClientWakeupState, PolicyError> {
        let key = client_id.trim();
        let removed = self
            .clients
            .remove(key)
            .ok_or_else(|| PolicyError::ClientNotFound(key.to_string()))?;
        self.active_client_set.remove(key);
        Ok(removed)
    }

    pub fn arm_client(&mut self, client_id: &str, now_us: u64) -> Result<u64, PolicyError> {
        let interval = self.spec.expected_wakeup_interval_us();
        let state = self
            .clients
            .get_mut(client_id)
            .ok_or_else(|| PolicyError::ClientNotFound(client_id.to_string()))?;
        if now_us < state.last_wakeup_us {
            return Err(PolicyError::InvalidTimestampOrder {
                current_us: now_us,
                previous_us: state.last_wakeup_us,
            });
        }
        if state.phase == WakeupPhase::Suspended {
            return Err(PolicyError::InvalidStateTransition {
                from: state.phase.label(),
                to: WakeupPhase::Armed.label(),
            });
        }
        state.phase = WakeupPhase::Armed;
        state.last_wakeup_us = now_us;
        state.next_deadline_us = now_us.saturating_add(interval);
        self.active_client_set.insert(state.client_id.clone());
        Ok(state.next_deadline_us)
    }

    pub fn evaluate_wakeup(
        &mut self,
        client_id: &str,
        hw_ptr: u64,
        appl_ptr: u64,
        now_us: u64,
    ) -> Result<WakeupDecision, PolicyError> {
        let buf_frames = u64::from(self.spec.buffer_frames());
        let avail_min = u64::from(self.spec.avail_min_frames);
        let interval = self.spec.expected_wakeup_interval_us();
        let max_drift = self.spec.max_drift_us;
        let cooldown = self.backoff.cooldown_clean_periods;
        let plugin_kind_override = self.spec.plugin_kind;

        let state = self
            .clients
            .get_mut(client_id)
            .ok_or_else(|| PolicyError::ClientNotFound(client_id.to_string()))?;

        if now_us < state.last_wakeup_us {
            return Err(PolicyError::InvalidTimestampOrder {
                current_us: now_us,
                previous_us: state.last_wakeup_us,
            });
        }
        if state.phase == WakeupPhase::Suspended {
            return Err(PolicyError::InvalidStateTransition {
                from: state.phase.label(),
                to: WakeupPhase::Triggered.label(),
            });
        }

        let effective_plugin = match state.plugin_kind {
            AlsaPluginKind::Dmix => AlsaPluginKind::Dmix,
            AlsaPluginKind::Dsnoop => match plugin_kind_override {
                AlsaPluginKind::Dsnoop => AlsaPluginKind::Dsnoop,
                AlsaPluginKind::Dmix => AlsaPluginKind::Dsnoop,
            },
        };

        let avail_frames = match effective_plugin {
            AlsaPluginKind::Dmix => {
                let used = appl_ptr.saturating_sub(hw_ptr);
                buf_frames.saturating_sub(used)
            }
            AlsaPluginKind::Dsnoop => hw_ptr.saturating_sub(appl_ptr).min(buf_frames),
        };

        let drift_us = (now_us as i64).saturating_sub(state.next_deadline_us as i64);
        let deadline_reached =
            now_us.saturating_add(self.spec.timer_slack_us) >= state.next_deadline_us;
        let should_wakeup = avail_frames >= avail_min || deadline_reached;

        let recommended_action = if drift_us.saturating_abs() > max_drift.saturating_mul(2) {
            XrunRecoveryAction::RewindAndResync
        } else {
            XrunRecoveryAction::KeepRunning
        };

        state.last_hw_ptr = hw_ptr;
        state.last_appl_ptr = appl_ptr;
        state.last_drift_us = drift_us;

        if should_wakeup {
            state.phase = WakeupPhase::Triggered;
            state.last_wakeup_us = now_us;
            state.next_deadline_us = now_us.saturating_add(interval);
            state.total_wakeups = state.total_wakeups.saturating_add(1);
            if recommended_action == XrunRecoveryAction::KeepRunning {
                state.clean_periods = state.clean_periods.saturating_add(1);
                if state.clean_periods >= cooldown && state.consecutive_xruns > 0 {
                    state.consecutive_xruns = 0;
                    state.current_backoff_us = 0;
                }
            }
        }

        state.last_recovery_action = recommended_action;

        Ok(WakeupDecision {
            client_id: state.client_id.clone(),
            should_wakeup,
            avail_frames,
            drift_us,
            next_deadline_us: state.next_deadline_us,
            recommended_action,
        })
    }

    pub fn record_xrun(
        &mut self,
        event: XrunEvent,
        jitter_slot: u8,
    ) -> Result<RecoveryOutcome, PolicyError> {
        let max_retries = self.backoff.max_consecutive_retries;
        let state = self
            .clients
            .get_mut(&event.client_id)
            .ok_or_else(|| PolicyError::ClientNotFound(event.client_id.clone()))?;

        if event.timestamp_us < state.last_wakeup_us {
            return Err(PolicyError::InvalidTimestampOrder {
                current_us: event.timestamp_us,
                previous_us: state.last_wakeup_us,
            });
        }

        state.last_hw_ptr = event.hw_ptr;
        state.last_appl_ptr = event.appl_ptr;
        state.last_wakeup_us = event.timestamp_us;
        state.clean_periods = 0;
        state.consecutive_xruns = state.consecutive_xruns.saturating_add(1);
        state.total_xruns = state.total_xruns.saturating_add(1);

        let entry = state.xrun_histogram.entry(event.kind).or_insert(0);
        *entry = entry.saturating_add(1);

        let attempt = state.consecutive_xruns;
        let (action, requires_reopen, phase) = if attempt > max_retries {
            (
                XrunRecoveryAction::SuspendAndAlert,
                true,
                WakeupPhase::Suspended,
            )
        } else {
            match event.kind {
                XrunKind::Underrun | XrunKind::Overrun => {
                    if attempt == 1 && event.missing_frames <= u64::from(self.spec.period_frames) {
                        (
                            XrunRecoveryAction::RewindAndResync,
                            false,
                            WakeupPhase::Recovering,
                        )
                    } else if attempt <= 3 {
                        (
                            XrunRecoveryAction::PrepareAndRestart,
                            false,
                            WakeupPhase::Recovering,
                        )
                    } else {
                        (
                            XrunRecoveryAction::DropAndReopen,
                            true,
                            WakeupPhase::Recovering,
                        )
                    }
                }
                XrunKind::PipeBroken | XrunKind::DeviceSuspended => (
                    XrunRecoveryAction::DropAndReopen,
                    true,
                    WakeupPhase::Recovering,
                ),
                XrunKind::ClientStall => {
                    if attempt >= max_retries {
                        (
                            XrunRecoveryAction::SuspendAndAlert,
                            true,
                            WakeupPhase::Suspended,
                        )
                    } else {
                        (
                            XrunRecoveryAction::PrepareAndRestart,
                            false,
                            WakeupPhase::Recovering,
                        )
                    }
                }
            }
        };

        let delay_us = if phase == WakeupPhase::Suspended {
            0
        } else {
            self.backoff.compute_delay_us(attempt, jitter_slot)
        };

        state.current_backoff_us = delay_us;
        state.next_deadline_us = event.timestamp_us.saturating_add(delay_us);
        state.phase = phase;
        state.last_recovery_action = action;

        if phase == WakeupPhase::Suspended {
            self.active_client_set.remove(&state.client_id);
        }

        if attempt > max_retries {
            return Err(PolicyError::BackoffExhausted {
                client_id: event.client_id,
                attempts: attempt,
            });
        }

        Ok(RecoveryOutcome {
            client_id: event.client_id,
            action,
            delay_us,
            attempt,
            phase,
            requires_reopen,
        })
    }

    pub fn acknowledge_recovery(
        &mut self,
        client_id: &str,
        now_us: u64,
    ) -> Result<WakeupPhase, PolicyError> {
        let interval = self.spec.expected_wakeup_interval_us();
        let state = self
            .clients
            .get_mut(client_id)
            .ok_or_else(|| PolicyError::ClientNotFound(client_id.to_string()))?;
        if now_us < state.last_wakeup_us {
            return Err(PolicyError::InvalidTimestampOrder {
                current_us: now_us,
                previous_us: state.last_wakeup_us,
            });
        }
        if state.phase != WakeupPhase::Recovering {
            return Err(PolicyError::InvalidStateTransition {
                from: state.phase.label(),
                to: WakeupPhase::Armed.label(),
            });
        }
        state.phase = WakeupPhase::Armed;
        state.last_wakeup_us = now_us;
        state.next_deadline_us = now_us.saturating_add(interval);
        state.last_recovery_action = XrunRecoveryAction::KeepRunning;
        self.active_client_set.insert(state.client_id.clone());
        Ok(state.phase)
    }

    pub fn suspend_client(&mut self, client_id: &str) -> Result<(), PolicyError> {
        let state = self
            .clients
            .get_mut(client_id)
            .ok_or_else(|| PolicyError::ClientNotFound(client_id.to_string()))?;
        state.phase = WakeupPhase::Suspended;
        state.last_recovery_action = XrunRecoveryAction::SuspendAndAlert;
        self.active_client_set.remove(client_id);
        Ok(())
    }

    pub fn snapshot_summary(&self) -> CoordinatorSummary {
        let mut recovering_clients = 0usize;
        let mut suspended_clients = 0usize;
        let mut total_wakeups = 0u64;
        let mut total_xruns = 0u64;
        let mut xrun_by_kind: BTreeMap<XrunKind, u64> = BTreeMap::new();

        for state in self.clients.values() {
            match state.phase {
                WakeupPhase::Recovering => recovering_clients += 1,
                WakeupPhase::Suspended => suspended_clients += 1,
                WakeupPhase::Idle | WakeupPhase::Armed | WakeupPhase::Triggered => {}
            }
            total_wakeups = total_wakeups.saturating_add(state.total_wakeups);
            total_xruns = total_xruns.saturating_add(state.total_xruns);
            for (&kind, &count) in &state.xrun_histogram {
                let total = xrun_by_kind.entry(kind).or_insert(0);
                *total = total.saturating_add(count);
            }
        }

        CoordinatorSummary {
            total_clients: self.clients.len(),
            active_clients: self.active_client_set.len(),
            recovering_clients,
            suspended_clients,
            total_wakeups,
            total_xruns,
            xrun_by_kind,
        }
    }
}

#[cfg(test)]
mod tests;

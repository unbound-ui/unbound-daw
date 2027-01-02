use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq)]
pub struct OscTouchLatchConfig {
    pub latch_timeout_ms: u64,
    pub heartbeat_extend_ms: u64,
    pub post_release_guard_ms: u64,
    pub rebound_deadband: f32,
    pub max_jump_override: f32,
    pub max_tracked_addresses: usize,
    pub debounce_value_window_ms: u64,
    pub allow_auto_renew_on_value: bool,
}

impl Default for OscTouchLatchConfig {
    fn default() -> Self {
        Self {
            latch_timeout_ms: 2_500,
            heartbeat_extend_ms: 1_500,
            post_release_guard_ms: 180,
            rebound_deadband: 0.015,
            max_jump_override: 0.35,
            max_tracked_addresses: 512,
            debounce_value_window_ms: 12,
            allow_auto_renew_on_value: true,
        }
    }
}

impl OscTouchLatchConfig {
    pub fn validate(&self) -> Result<(), OscTouchLatchError> {
        if self.latch_timeout_ms < 50 || self.latch_timeout_ms > 60_000 {
            return Err(OscTouchLatchError::InvalidConfig(
                "锁存超时时间必须位于 50 至 60000 毫秒之间".to_string(),
            ));
        }
        if self.heartbeat_extend_ms < 20 || self.heartbeat_extend_ms > self.latch_timeout_ms {
            return Err(OscTouchLatchError::InvalidConfig(
                "心跳续期时间必须不小于 20 毫秒且不超过锁存超时时间".to_string(),
            ));
        }
        if self.post_release_guard_ms > 5_000 {
            return Err(OscTouchLatchError::InvalidConfig(
                "释放后防回弹保护窗口不能超过 5000 毫秒".to_string(),
            ));
        }
        if !self.rebound_deadband.is_finite()
            || self.rebound_deadband < 0.0
            || self.rebound_deadband > 0.5
        {
            return Err(OscTouchLatchError::InvalidConfig(
                "防回弹死区阈值必须是 0.0 至 0.5 之间的有限数值".to_string(),
            ));
        }
        if !self.max_jump_override.is_finite()
            || self.max_jump_override < self.rebound_deadband
            || self.max_jump_override > 1.0
        {
            return Err(OscTouchLatchError::InvalidConfig(
                "远端跳变覆盖阈值必须是死区阈值至 1.0 之间的有限数值".to_string(),
            ));
        }
        if self.max_tracked_addresses == 0 || self.max_tracked_addresses > 4_096 {
            return Err(OscTouchLatchError::InvalidConfig(
                "最大跟踪地址数必须位于 1 至 4096 之间".to_string(),
            ));
        }
        if self.debounce_value_window_ms > 1_000 {
            return Err(OscTouchLatchError::InvalidConfig(
                "值更新去抖窗口不能超过 1000 毫秒".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OscTouchLatchError {
    InvalidConfig(String),
    InvalidAddress(String),
    InvalidValue(String),
    TimestampRegression {
        address: String,
        previous_ms: u64,
        current_ms: u64,
    },
    CapacityExceeded {
        limit: usize,
    },
}

impl fmt::Display for OscTouchLatchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(msg) => write!(f, "配置无效：{msg}"),
            Self::InvalidAddress(msg) => write!(f, "地址无效：{msg}"),
            Self::InvalidValue(msg) => write!(f, "参数值无效：{msg}"),
            Self::TimestampRegression {
                address,
                previous_ms,
                current_ms,
            } => write!(
                f,
                "地址 {address} 发生时间戳回退：上一时刻 {previous_ms} 毫秒，当前时刻 {current_ms} 毫秒"
            ),
            Self::CapacityExceeded { limit } => {
                write!(f, "已超过最大跟踪地址上限：{limit}")
            }
        }
    }
}

impl std::error::Error for OscTouchLatchError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OscControlPhase {
    Idle,
    Touched,
    PostReleaseGuard,
    ForceReleased,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OscFeedbackReason {
    IdleSynced,
    ActiveTouchSuppressed,
    PostReleaseGuardReboundBlocked,
    StaleEpochSuppressed,
    DeadbandJitterSuppressed,
    TimeoutReleasedAccepted,
    RemoteJumpOverrideAccepted,
}

#[derive(Debug, Clone, PartialEq)]
pub enum OscTouchEvent {
    Touch {
        address: String,
        value: f32,
        timestamp_ms: u64,
    },
    ValueUpdate {
        address: String,
        value: f32,
        timestamp_ms: u64,
    },
    Heartbeat {
        address: String,
        timestamp_ms: u64,
    },
    Release {
        address: String,
        value: f32,
        timestamp_ms: u64,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct OscFeedbackFrame {
    pub address: String,
    pub value: f32,
    pub feedback_epoch: u64,
    pub timestamp_ms: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum OscFeedbackDecision {
    Accept {
        address: String,
        value: f32,
        phase: OscControlPhase,
        reason: OscFeedbackReason,
    },
    Suppress {
        address: String,
        blocked_value: f32,
        held_value: f32,
        phase: OscControlPhase,
        reason: OscFeedbackReason,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct OscAddressLatchState {
    pub address: String,
    pub phase: OscControlPhase,
    pub held_value: f32,
    pub last_feedback_value: Option<f32>,
    pub user_epoch: u64,
    pub last_touch_ms: Option<u64>,
    pub last_value_update_ms: Option<u64>,
    pub release_started_ms: Option<u64>,
    pub latch_deadline_ms: Option<u64>,
    pub guard_deadline_ms: Option<u64>,
    pub last_timestamp_ms: u64,
    pub suppressed_feedback_count: u64,
    pub accepted_feedback_count: u64,
    pub forced_timeout_count: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OscTimeoutSweepReport {
    pub swept_at_ms: u64,
    pub force_released_addresses: Vec<String>,
    pub expired_guard_addresses: Vec<String>,
    pub active_touch_count: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OscLatchMetrics {
    pub total_touch_events: u64,
    pub total_release_events: u64,
    pub total_heartbeat_events: u64,
    pub forced_timeout_count: u64,
    pub rebound_suppressed_count: u64,
    pub stale_epoch_suppressed_count: u64,
    pub deadband_suppressed_count: u64,
    pub active_touch_suppressed_count: u64,
    pub accepted_feedback_count: u64,
    pub tracked_address_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OscTouchLatchSnapshot {
    pub states: BTreeMap<String, OscAddressLatchState>,
    pub metrics: OscLatchMetrics,
}

#[derive(Debug, Clone)]
pub struct OscTouchLatchEngine {
    config: OscTouchLatchConfig,
    states: BTreeMap<String, OscAddressLatchState>,
    metrics: OscLatchMetrics,
    global_epoch: u64,
}

impl OscTouchLatchEngine {
    pub fn new(config: OscTouchLatchConfig) -> Result<Self, OscTouchLatchError> {
        config.validate()?;
        Ok(Self {
            config,
            states: BTreeMap::new(),
            metrics: OscLatchMetrics::default(),
            global_epoch: 0,
        })
    }

    pub fn config(&self) -> &OscTouchLatchConfig {
        &self.config
    }

    pub fn metrics(&self) -> &OscLatchMetrics {
        &self.metrics
    }

    pub fn state_of(&self, address: &str) -> Option<&OscAddressLatchState> {
        self.states.get(address)
    }

    pub fn active_touched_addresses(&self) -> BTreeSet<String> {
        self.states
            .iter()
            .filter_map(|(addr, st)| {
                if st.phase == OscControlPhase::Touched {
                    Some(addr.clone())
                } else {
                    None
                }
            })
            .collect()
    }

    pub fn remove_address(&mut self, address: &str) -> bool {
        let removed = self.states.remove(address).is_some();
        self.metrics.tracked_address_count = self.states.len();
        removed
    }

    pub fn clear(&mut self) {
        self.states.clear();
        self.metrics = OscLatchMetrics::default();
        self.global_epoch = 0;
    }

    pub fn snapshot(&self) -> OscTouchLatchSnapshot {
        OscTouchLatchSnapshot {
            states: self.states.clone(),
            metrics: self.metrics.clone(),
        }
    }

    pub fn process_touch_event(
        &mut self,
        event: OscTouchEvent,
    ) -> Result<OscControlPhase, OscTouchLatchError> {
        match event {
            OscTouchEvent::Touch {
                address,
                value,
                timestamp_ms,
            } => {
                validate_address(&address)?;
                validate_value(value)?;
                self.ensure_capacity(&address)?;
                self.check_timestamp(&address, timestamp_ms)?;
                self.global_epoch = self.global_epoch.saturating_add(1);
                let epoch = self.global_epoch;
                let deadline = timestamp_ms.saturating_add(self.config.latch_timeout_ms);
                let entry = self
                    .states
                    .entry(address.clone())
                    .or_insert_with(|| new_address_state(address, value, timestamp_ms));
                entry.phase = OscControlPhase::Touched;
                entry.held_value = value;
                entry.user_epoch = epoch;
                entry.last_touch_ms = Some(timestamp_ms);
                entry.last_value_update_ms = Some(timestamp_ms);
                entry.release_started_ms = None;
                entry.latch_deadline_ms = Some(deadline);
                entry.guard_deadline_ms = None;
                entry.last_timestamp_ms = timestamp_ms;
                let phase = entry.phase;
                self.metrics.total_touch_events = self.metrics.total_touch_events.saturating_add(1);
                self.metrics.tracked_address_count = self.states.len();
                Ok(phase)
            }
            OscTouchEvent::ValueUpdate {
                address,
                value,
                timestamp_ms,
            } => {
                validate_address(&address)?;
                validate_value(value)?;
                self.ensure_capacity(&address)?;
                self.check_timestamp(&address, timestamp_ms)?;
                self.global_epoch = self.global_epoch.saturating_add(1);
                let epoch = self.global_epoch;
                let allow_renew = self.config.allow_auto_renew_on_value;
                let latch_timeout_ms = self.config.latch_timeout_ms;
                let debounce_ms = self.config.debounce_value_window_ms;
                let entry = self
                    .states
                    .entry(address.clone())
                    .or_insert_with(|| new_address_state(address, value, timestamp_ms));
                let within_debounce = entry
                    .last_value_update_ms
                    .is_some_and(|prev| timestamp_ms.saturating_sub(prev) < debounce_ms);
                if !within_debounce {
                    entry.held_value = value;
                    entry.last_value_update_ms = Some(timestamp_ms);
                }
                entry.user_epoch = epoch;
                entry.last_timestamp_ms = timestamp_ms;
                if entry.phase == OscControlPhase::Touched && allow_renew {
                    entry.latch_deadline_ms = Some(timestamp_ms.saturating_add(latch_timeout_ms));
                }
                let phase = entry.phase;
                self.metrics.tracked_address_count = self.states.len();
                Ok(phase)
            }
            OscTouchEvent::Heartbeat {
                address,
                timestamp_ms,
            } => {
                validate_address(&address)?;
                self.check_timestamp(&address, timestamp_ms)?;
                let extend_ms = self.config.heartbeat_extend_ms;
                let timeout_ms = self.config.latch_timeout_ms;
                if let Some(entry) = self.states.get_mut(&address) {
                    entry.last_timestamp_ms = timestamp_ms;
                    if entry.phase == OscControlPhase::Touched {
                        let extended = timestamp_ms.saturating_add(extend_ms);
                        let capped = timestamp_ms.saturating_add(timeout_ms);
                        entry.latch_deadline_ms = Some(extended.min(capped));
                    }
                    let phase = entry.phase;
                    self.metrics.total_heartbeat_events =
                        self.metrics.total_heartbeat_events.saturating_add(1);
                    Ok(phase)
                } else {
                    Ok(OscControlPhase::Idle)
                }
            }
            OscTouchEvent::Release {
                address,
                value,
                timestamp_ms,
            } => {
                validate_address(&address)?;
                validate_value(value)?;
                self.ensure_capacity(&address)?;
                self.check_timestamp(&address, timestamp_ms)?;
                self.global_epoch = self.global_epoch.saturating_add(1);
                let epoch = self.global_epoch;
                let guard_ms = self.config.post_release_guard_ms;
                let entry = self
                    .states
                    .entry(address.clone())
                    .or_insert_with(|| new_address_state(address, value, timestamp_ms));
                entry.held_value = value;
                entry.user_epoch = epoch;
                entry.release_started_ms = Some(timestamp_ms);
                entry.latch_deadline_ms = None;
                entry.last_timestamp_ms = timestamp_ms;
                if guard_ms > 0 {
                    entry.phase = OscControlPhase::PostReleaseGuard;
                    entry.guard_deadline_ms = Some(timestamp_ms.saturating_add(guard_ms));
                } else {
                    entry.phase = OscControlPhase::Idle;
                    entry.guard_deadline_ms = None;
                }
                let phase = entry.phase;
                self.metrics.total_release_events =
                    self.metrics.total_release_events.saturating_add(1);
                self.metrics.tracked_address_count = self.states.len();
                Ok(phase)
            }
        }
    }

    pub fn sweep_timeouts(
        &mut self,
        now_ms: u64,
    ) -> Result<OscTimeoutSweepReport, OscTouchLatchError> {
        let mut force_released_addresses = Vec::new();
        let mut expired_guard_addresses = Vec::new();
        let mut active_touch_count = 0usize;

        for (addr, entry) in &mut self.states {
            match entry.phase {
                OscControlPhase::Touched => {
                    if entry
                        .latch_deadline_ms
                        .is_some_and(|deadline| now_ms >= deadline)
                    {
                        entry.phase = OscControlPhase::ForceReleased;
                        entry.latch_deadline_ms = None;
                        entry.guard_deadline_ms = None;
                        entry.release_started_ms = Some(now_ms);
                        entry.forced_timeout_count = entry.forced_timeout_count.saturating_add(1);
                        self.metrics.forced_timeout_count =
                            self.metrics.forced_timeout_count.saturating_add(1);
                        force_released_addresses.push(addr.clone());
                    } else {
                        active_touch_count = active_touch_count.saturating_add(1);
                    }
                }
                OscControlPhase::PostReleaseGuard => {
                    if entry
                        .guard_deadline_ms
                        .is_some_and(|deadline| now_ms >= deadline)
                    {
                        entry.phase = OscControlPhase::Idle;
                        entry.guard_deadline_ms = None;
                        expired_guard_addresses.push(addr.clone());
                    }
                }
                OscControlPhase::Idle | OscControlPhase::ForceReleased => {}
            }
            if now_ms > entry.last_timestamp_ms {
                entry.last_timestamp_ms = now_ms;
            }
        }

        Ok(OscTimeoutSweepReport {
            swept_at_ms: now_ms,
            force_released_addresses,
            expired_guard_addresses,
            active_touch_count,
        })
    }

    pub fn evaluate_feedback(
        &mut self,
        frame: OscFeedbackFrame,
    ) -> Result<OscFeedbackDecision, OscTouchLatchError> {
        validate_address(&frame.address)?;
        validate_value(frame.value)?;
        self.ensure_capacity(&frame.address)?;
        self.check_timestamp(&frame.address, frame.timestamp_ms)?;

        let deadband = self.config.rebound_deadband;
        let jump_override = self.config.max_jump_override;

        let entry = self.states.entry(frame.address.clone()).or_insert_with(|| {
            new_address_state(frame.address.clone(), frame.value, frame.timestamp_ms)
        });
        entry.last_timestamp_ms = frame.timestamp_ms;

        if entry.phase == OscControlPhase::Touched
            && entry
                .latch_deadline_ms
                .is_some_and(|deadline| frame.timestamp_ms >= deadline)
        {
            entry.phase = OscControlPhase::ForceReleased;
            entry.latch_deadline_ms = None;
            entry.guard_deadline_ms = None;
            entry.release_started_ms = Some(frame.timestamp_ms);
            entry.forced_timeout_count = entry.forced_timeout_count.saturating_add(1);
            self.metrics.forced_timeout_count = self.metrics.forced_timeout_count.saturating_add(1);
        }

        if entry.phase == OscControlPhase::PostReleaseGuard
            && entry
                .guard_deadline_ms
                .is_some_and(|deadline| frame.timestamp_ms >= deadline)
        {
            entry.phase = OscControlPhase::Idle;
            entry.guard_deadline_ms = None;
        }

        let delta = (frame.value - entry.held_value).abs();

        let decision = match entry.phase {
            OscControlPhase::Touched => {
                entry.suppressed_feedback_count = entry.suppressed_feedback_count.saturating_add(1);
                self.metrics.active_touch_suppressed_count =
                    self.metrics.active_touch_suppressed_count.saturating_add(1);
                OscFeedbackDecision::Suppress {
                    address: frame.address,
                    blocked_value: frame.value,
                    held_value: entry.held_value,
                    phase: entry.phase,
                    reason: OscFeedbackReason::ActiveTouchSuppressed,
                }
            }
            OscControlPhase::PostReleaseGuard => {
                if frame.feedback_epoch < entry.user_epoch {
                    entry.suppressed_feedback_count =
                        entry.suppressed_feedback_count.saturating_add(1);
                    self.metrics.stale_epoch_suppressed_count =
                        self.metrics.stale_epoch_suppressed_count.saturating_add(1);
                    OscFeedbackDecision::Suppress {
                        address: frame.address,
                        blocked_value: frame.value,
                        held_value: entry.held_value,
                        phase: entry.phase,
                        reason: OscFeedbackReason::StaleEpochSuppressed,
                    }
                } else if delta >= jump_override && frame.feedback_epoch > entry.user_epoch {
                    entry.held_value = frame.value;
                    entry.last_feedback_value = Some(frame.value);
                    entry.phase = OscControlPhase::Idle;
                    entry.guard_deadline_ms = None;
                    entry.accepted_feedback_count = entry.accepted_feedback_count.saturating_add(1);
                    self.metrics.accepted_feedback_count =
                        self.metrics.accepted_feedback_count.saturating_add(1);
                    OscFeedbackDecision::Accept {
                        address: frame.address,
                        value: frame.value,
                        phase: entry.phase,
                        reason: OscFeedbackReason::RemoteJumpOverrideAccepted,
                    }
                } else {
                    entry.suppressed_feedback_count =
                        entry.suppressed_feedback_count.saturating_add(1);
                    self.metrics.rebound_suppressed_count =
                        self.metrics.rebound_suppressed_count.saturating_add(1);
                    OscFeedbackDecision::Suppress {
                        address: frame.address,
                        blocked_value: frame.value,
                        held_value: entry.held_value,
                        phase: entry.phase,
                        reason: OscFeedbackReason::PostReleaseGuardReboundBlocked,
                    }
                }
            }
            OscControlPhase::ForceReleased => {
                if frame.feedback_epoch < entry.user_epoch {
                    entry.suppressed_feedback_count =
                        entry.suppressed_feedback_count.saturating_add(1);
                    self.metrics.stale_epoch_suppressed_count =
                        self.metrics.stale_epoch_suppressed_count.saturating_add(1);
                    OscFeedbackDecision::Suppress {
                        address: frame.address,
                        blocked_value: frame.value,
                        held_value: entry.held_value,
                        phase: entry.phase,
                        reason: OscFeedbackReason::StaleEpochSuppressed,
                    }
                } else {
                    entry.held_value = frame.value;
                    entry.last_feedback_value = Some(frame.value);
                    entry.phase = OscControlPhase::Idle;
                    entry.accepted_feedback_count = entry.accepted_feedback_count.saturating_add(1);
                    self.metrics.accepted_feedback_count =
                        self.metrics.accepted_feedback_count.saturating_add(1);
                    OscFeedbackDecision::Accept {
                        address: frame.address,
                        value: frame.value,
                        phase: entry.phase,
                        reason: OscFeedbackReason::TimeoutReleasedAccepted,
                    }
                }
            }
            OscControlPhase::Idle => {
                if frame.feedback_epoch < entry.user_epoch {
                    entry.suppressed_feedback_count =
                        entry.suppressed_feedback_count.saturating_add(1);
                    self.metrics.stale_epoch_suppressed_count =
                        self.metrics.stale_epoch_suppressed_count.saturating_add(1);
                    OscFeedbackDecision::Suppress {
                        address: frame.address,
                        blocked_value: frame.value,
                        held_value: entry.held_value,
                        phase: entry.phase,
                        reason: OscFeedbackReason::StaleEpochSuppressed,
                    }
                } else if entry.last_feedback_value.is_some() && delta > 0.0 && delta <= deadband {
                    entry.suppressed_feedback_count =
                        entry.suppressed_feedback_count.saturating_add(1);
                    self.metrics.deadband_suppressed_count =
                        self.metrics.deadband_suppressed_count.saturating_add(1);
                    OscFeedbackDecision::Suppress {
                        address: frame.address,
                        blocked_value: frame.value,
                        held_value: entry.held_value,
                        phase: entry.phase,
                        reason: OscFeedbackReason::DeadbandJitterSuppressed,
                    }
                } else {
                    entry.held_value = frame.value;
                    entry.last_feedback_value = Some(frame.value);
                    entry.accepted_feedback_count = entry.accepted_feedback_count.saturating_add(1);
                    self.metrics.accepted_feedback_count =
                        self.metrics.accepted_feedback_count.saturating_add(1);
                    OscFeedbackDecision::Accept {
                        address: frame.address,
                        value: frame.value,
                        phase: entry.phase,
                        reason: OscFeedbackReason::IdleSynced,
                    }
                }
            }
        };

        self.metrics.tracked_address_count = self.states.len();
        Ok(decision)
    }

    fn ensure_capacity(&self, address: &str) -> Result<(), OscTouchLatchError> {
        if !self.states.contains_key(address)
            && self.states.len() >= self.config.max_tracked_addresses
        {
            return Err(OscTouchLatchError::CapacityExceeded {
                limit: self.config.max_tracked_addresses,
            });
        }
        Ok(())
    }

    fn check_timestamp(&self, address: &str, timestamp_ms: u64) -> Result<(), OscTouchLatchError> {
        if let Some(existing) = self.states.get(address)
            && timestamp_ms < existing.last_timestamp_ms
        {
            return Err(OscTouchLatchError::TimestampRegression {
                address: address.to_string(),
                previous_ms: existing.last_timestamp_ms,
                current_ms: timestamp_ms,
            });
        }
        Ok(())
    }
}

fn validate_address(address: &str) -> Result<(), OscTouchLatchError> {
    if address.is_empty() || !address.starts_with('/') {
        return Err(OscTouchLatchError::InvalidAddress(
            "OSC 地址必须以斜杠开头且不能为空".to_string(),
        ));
    }
    if address.contains(' ') || address.contains('\0') {
        return Err(OscTouchLatchError::InvalidAddress(
            "OSC 地址不能包含空格或空字符".to_string(),
        ));
    }
    Ok(())
}

fn validate_value(value: f32) -> Result<(), OscTouchLatchError> {
    if !value.is_finite() || !(0.0..=1.0).contains(&value) {
        return Err(OscTouchLatchError::InvalidValue(
            "归一化参数值必须是 0.0 至 1.0 之间的有限浮点数".to_string(),
        ));
    }
    Ok(())
}

fn new_address_state(address: String, value: f32, timestamp_ms: u64) -> OscAddressLatchState {
    OscAddressLatchState {
        address,
        phase: OscControlPhase::Idle,
        held_value: value,
        last_feedback_value: None,
        user_epoch: 0,
        last_touch_ms: None,
        last_value_update_ms: None,
        release_started_ms: None,
        latch_deadline_ms: None,
        guard_deadline_ms: None,
        last_timestamp_ms: timestamp_ms,
        suppressed_feedback_count: 0,
        accepted_feedback_count: 0,
        forced_timeout_count: 0,
    }
}

#[cfg(test)]
mod tests;

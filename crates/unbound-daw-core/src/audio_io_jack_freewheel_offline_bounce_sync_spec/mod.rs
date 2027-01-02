use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const DEFAULT_MAX_RETAINED_SESSIONS: usize = 64;
const EXIT_HANDSHAKE_TIMEOUT_MS: u64 = 5_000;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_BLOCK_FRAMES: u32 = 16;
const MAX_BLOCK_FRAMES: u32 = 8_192;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FreewheelPhase {
    Idle,
    EnteringFreewheel,
    Running,
    DrainingTail,
    ExitingFreewheel,
    Completed,
    TimedOut,
    Aborted,
    Faulted,
}

impl FreewheelPhase {
    pub fn as_zh(self) -> &'static str {
        match self {
            Self::Idle => "空闲",
            Self::EnteringFreewheel => "进入自由轮询中",
            Self::Running => "离线并轨运行中",
            Self::DrainingTail => "尾音冲刷中",
            Self::ExitingFreewheel => "退出自由轮询中",
            Self::Completed => "已完成",
            Self::TimedOut => "已超时",
            Self::Aborted => "已中止",
            Self::Faulted => "已故障",
        }
    }

    pub fn is_terminal(self) -> bool {
        matches!(
            self,
            Self::Completed | Self::TimedOut | Self::Aborted | Self::Faulted
        )
    }

    pub fn is_active(self) -> bool {
        matches!(
            self,
            Self::EnteringFreewheel | Self::Running | Self::DrainingTail | Self::ExitingFreewheel
        )
    }
}

impl fmt::Display for FreewheelPhase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_zh())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CallbackOutcome {
    Processed,
    EmptyBuffer,
    XrunDetected,
    BackendError,
    Cancelled,
}

impl CallbackOutcome {
    pub fn as_zh(self) -> &'static str {
        match self {
            Self::Processed => "已处理",
            Self::EmptyBuffer => "空缓冲",
            Self::XrunDetected => "检测到欠载或过载",
            Self::BackendError => "后端错误",
            Self::Cancelled => "已取消",
        }
    }
}

impl fmt::Display for CallbackOutcome {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_zh())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TimeoutReason {
    WallClockExceeded,
    CallbackStallExceeded,
    EmptyCallbackLimitExceeded,
    XrunRetryLimitExceeded,
    ExitHandshakeTimeout,
}

impl TimeoutReason {
    pub fn as_zh(self) -> &'static str {
        match self {
            Self::WallClockExceeded => "总墙钟时间超出上限",
            Self::CallbackStallExceeded => "回调无进展停滞超时",
            Self::EmptyCallbackLimitExceeded => "连续空缓冲回调超出上限",
            Self::XrunRetryLimitExceeded => "欠载或过载重试次数耗尽",
            Self::ExitHandshakeTimeout => "退出自由轮询握手超时",
        }
    }
}

impl fmt::Display for TimeoutReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_zh())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BounceSpecError {
    InvalidConfig {
        field: &'static str,
        detail: String,
    },
    InvalidStateTransition {
        from: FreewheelPhase,
        to: FreewheelPhase,
    },
    FreewheelAlreadyActive {
        active_session_id: u64,
    },
    FreewheelNotActive,
    ZeroFramesRequested,
    DuplicateCallbackSequence {
        sequence: u64,
    },
    NonMonotonicTimestamp {
        previous_us: u64,
        current_us: u64,
    },
    UnknownSession {
        session_id: u64,
    },
    SessionLimitReached {
        limit: usize,
    },
    TimeoutTriggered {
        reason: TimeoutReason,
        elapsed_ms: u64,
    },
    ExitProtectionActive {
        session_id: u64,
    },
}

impl fmt::Display for BounceSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig { field, detail } => {
                write!(f, "并轨配置字段「{field}」无效：{detail}")
            }
            Self::InvalidStateTransition { from, to } => {
                write!(f, "非法状态转移：无法从「{from}」切换至「{to}」")
            }
            Self::FreewheelAlreadyActive { active_session_id } => {
                write!(
                    f,
                    "当前已有活跃的自由轮询会话（编号 {active_session_id}），禁止并发开启"
                )
            }
            Self::FreewheelNotActive => f.write_str("当前没有活跃的自由轮询会话"),
            Self::ZeroFramesRequested => f.write_str("离线并轨目标帧数必须大于零"),
            Self::DuplicateCallbackSequence { sequence } => {
                write!(f, "检测到重复回调序号：{sequence}")
            }
            Self::NonMonotonicTimestamp {
                previous_us,
                current_us,
            } => {
                write!(
                    f,
                    "回调时间戳非单调递增：前次 {previous_us} 微秒，当前 {current_us} 微秒"
                )
            }
            Self::UnknownSession { session_id } => {
                write!(f, "未找到编号为 {session_id} 的并轨会话")
            }
            Self::SessionLimitReached { limit } => {
                write!(f, "会话保留数量已达上限（{limit}）")
            }
            Self::TimeoutTriggered { reason, elapsed_ms } => {
                write!(f, "触发超时保护：{reason}（已耗时 {elapsed_ms} 毫秒）")
            }
            Self::ExitProtectionActive { session_id } => {
                write!(
                    f,
                    "会话 {session_id} 正在执行退出保护流程，拒绝继续派发回调"
                )
            }
        }
    }
}

impl std::error::Error for BounceSpecError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BounceConfig {
    pub sample_rate: u32,
    pub block_frames: u32,
    pub total_frames: u64,
    pub tail_flush_frames: u64,
    pub max_wall_timeout_ms: u64,
    pub max_stall_ms: u64,
    pub exit_handshake_timeout_ms: u64,
    pub max_consecutive_empty_callbacks: u32,
    pub max_xrun_retries: u32,
    pub require_exact_frame_count: bool,
}

impl BounceConfig {
    pub fn default_48k(total_frames: u64) -> Self {
        Self {
            sample_rate: 48_000,
            block_frames: 256,
            total_frames,
            tail_flush_frames: 48_000,
            max_wall_timeout_ms: 120_000,
            max_stall_ms: 2_000,
            exit_handshake_timeout_ms: EXIT_HANDSHAKE_TIMEOUT_MS,
            max_consecutive_empty_callbacks: 8,
            max_xrun_retries: 3,
            require_exact_frame_count: true,
        }
    }

    pub fn validate(&self) -> Result<(), BounceSpecError> {
        if self.sample_rate < MIN_SAMPLE_RATE_HZ || self.sample_rate > MAX_SAMPLE_RATE_HZ {
            return Err(BounceSpecError::InvalidConfig {
                field: "sample_rate",
                detail: format!(
                    "采样率必须在 {MIN_SAMPLE_RATE_HZ} 至 {MAX_SAMPLE_RATE_HZ} 赫兹之间"
                ),
            });
        }
        if self.block_frames < MIN_BLOCK_FRAMES || self.block_frames > MAX_BLOCK_FRAMES {
            return Err(BounceSpecError::InvalidConfig {
                field: "block_frames",
                detail: format!("缓冲块大小必须在 {MIN_BLOCK_FRAMES} 至 {MAX_BLOCK_FRAMES} 帧之间"),
            });
        }
        if !self.block_frames.is_power_of_two() {
            return Err(BounceSpecError::InvalidConfig {
                field: "block_frames",
                detail: "缓冲块大小必须为二的幂次".to_string(),
            });
        }
        if self.total_frames == 0 {
            return Err(BounceSpecError::ZeroFramesRequested);
        }
        if self.max_wall_timeout_ms == 0 {
            return Err(BounceSpecError::InvalidConfig {
                field: "max_wall_timeout_ms",
                detail: "总墙钟超时阈值必须大于零".to_string(),
            });
        }
        if self.max_stall_ms == 0 || self.max_stall_ms > self.max_wall_timeout_ms {
            return Err(BounceSpecError::InvalidConfig {
                field: "max_stall_ms",
                detail: "停滞超时阈值必须大于零且不超过总墙钟超时阈值".to_string(),
            });
        }
        if self.exit_handshake_timeout_ms == 0 {
            return Err(BounceSpecError::InvalidConfig {
                field: "exit_handshake_timeout_ms",
                detail: "退出握手超时阈值必须大于零".to_string(),
            });
        }
        if self.max_consecutive_empty_callbacks == 0 {
            return Err(BounceSpecError::InvalidConfig {
                field: "max_consecutive_empty_callbacks",
                detail: "连续空回调上限必须大于零".to_string(),
            });
        }
        Ok(())
    }

    pub fn expected_total_with_tail(&self) -> u64 {
        self.total_frames.saturating_add(self.tail_flush_frames)
    }

    pub fn expected_callback_blocks(&self) -> u64 {
        let block = u64::from(self.block_frames);
        if block == 0 {
            return 0;
        }
        self.expected_total_with_tail().div_ceil(block)
    }

    pub fn audio_duration_ms(&self) -> u64 {
        if self.sample_rate == 0 {
            return 0;
        }
        self.expected_total_with_tail()
            .saturating_mul(1_000)
            .div_ceil(u64::from(self.sample_rate))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CallbackRecord {
    pub sequence: u64,
    pub timestamp_us: u64,
    pub frames_delivered: u64,
    pub outcome: CallbackOutcome,
    pub render_time_us: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExitProtectionPlan {
    pub should_exit_freewheel: bool,
    pub should_restore_realtime_clock: bool,
    pub should_discard_partial_output: bool,
    pub should_notify_host: bool,
    pub fallback_reason: Option<TimeoutReason>,
    pub safe_frames_committed: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BounceSessionMetrics {
    pub callbacks_total: u64,
    pub callbacks_processed: u64,
    pub callbacks_empty: u64,
    pub xrun_count: u64,
    pub frames_committed: u64,
    pub tail_frames_committed: u64,
    pub max_callback_render_us: u64,
    pub sum_callback_render_us: u64,
    pub elapsed_wall_ms: u64,
    pub stall_duration_ms: u64,
}

impl BounceSessionMetrics {
    pub fn avg_callback_render_us(&self) -> u64 {
        if self.callbacks_processed == 0 {
            return 0;
        }
        self.sum_callback_render_us / self.callbacks_processed
    }

    pub fn speedup_ratio(&self, sample_rate: u32) -> f64 {
        if sample_rate == 0 || self.elapsed_wall_ms == 0 {
            return 0.0;
        }
        let audio_ms = (self
            .frames_committed
            .saturating_add(self.tail_frames_committed) as f64)
            * 1_000.0
            / f64::from(sample_rate);
        audio_ms / (self.elapsed_wall_ms as f64)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BounceSession {
    pub session_id: u64,
    pub config: BounceConfig,
    pub phase: FreewheelPhase,
    pub started_at_us: Option<u64>,
    pub last_callback_us: Option<u64>,
    pub last_progress_us: Option<u64>,
    pub exit_requested_at_us: Option<u64>,
    pub consecutive_empty_callbacks: u32,
    pub xrun_retries_used: u32,
    pub timeout_reason: Option<TimeoutReason>,
    pub seen_sequences: BTreeSet<u64>,
    pub outcome_history: BTreeMap<u64, CallbackOutcome>,
    pub metrics: BounceSessionMetrics,
}

impl BounceSession {
    pub fn new(session_id: u64, config: BounceConfig) -> Result<Self, BounceSpecError> {
        config.validate()?;
        Ok(Self {
            session_id,
            config,
            phase: FreewheelPhase::Idle,
            started_at_us: None,
            last_callback_us: None,
            last_progress_us: None,
            exit_requested_at_us: None,
            consecutive_empty_callbacks: 0,
            xrun_retries_used: 0,
            timeout_reason: None,
            seen_sequences: BTreeSet::new(),
            outcome_history: BTreeMap::new(),
            metrics: BounceSessionMetrics::default(),
        })
    }

    pub fn enter_freewheel(&mut self, now_us: u64) -> Result<(), BounceSpecError> {
        if self.phase != FreewheelPhase::Idle {
            return Err(BounceSpecError::InvalidStateTransition {
                from: self.phase,
                to: FreewheelPhase::EnteringFreewheel,
            });
        }
        self.phase = FreewheelPhase::EnteringFreewheel;
        self.started_at_us = Some(now_us);
        self.last_callback_us = Some(now_us);
        self.last_progress_us = Some(now_us);
        Ok(())
    }

    pub fn confirm_freewheel_entered(&mut self, now_us: u64) -> Result<(), BounceSpecError> {
        if self.phase != FreewheelPhase::EnteringFreewheel {
            return Err(BounceSpecError::InvalidStateTransition {
                from: self.phase,
                to: FreewheelPhase::Running,
            });
        }
        self.ensure_monotonic(now_us)?;
        self.phase = FreewheelPhase::Running;
        self.last_callback_us = Some(now_us);
        self.last_progress_us = Some(now_us);
        self.update_elapsed(now_us);
        Ok(())
    }

    pub fn schedule_callback(&mut self, record: CallbackRecord) -> Result<(), BounceSpecError> {
        if self.phase == FreewheelPhase::ExitingFreewheel
            || self.phase == FreewheelPhase::TimedOut
            || self.phase == FreewheelPhase::Aborted
            || self.phase == FreewheelPhase::Faulted
        {
            return Err(BounceSpecError::ExitProtectionActive {
                session_id: self.session_id,
            });
        }
        if !matches!(
            self.phase,
            FreewheelPhase::Running | FreewheelPhase::DrainingTail
        ) {
            return Err(BounceSpecError::InvalidStateTransition {
                from: self.phase,
                to: self.phase,
            });
        }
        if self.seen_sequences.contains(&record.sequence) {
            return Err(BounceSpecError::DuplicateCallbackSequence {
                sequence: record.sequence,
            });
        }
        self.ensure_monotonic(record.timestamp_us)?;

        self.seen_sequences.insert(record.sequence);
        self.outcome_history.insert(record.sequence, record.outcome);
        self.last_callback_us = Some(record.timestamp_us);
        self.metrics.callbacks_total = self.metrics.callbacks_total.saturating_add(1);
        self.update_elapsed(record.timestamp_us);

        if self.metrics.elapsed_wall_ms > self.config.max_wall_timeout_ms {
            return self.trigger_timeout(
                TimeoutReason::WallClockExceeded,
                self.metrics.elapsed_wall_ms,
            );
        }

        match record.outcome {
            CallbackOutcome::Processed => {
                self.consecutive_empty_callbacks = 0;
                self.metrics.callbacks_processed =
                    self.metrics.callbacks_processed.saturating_add(1);
                self.metrics.max_callback_render_us = self
                    .metrics
                    .max_callback_render_us
                    .max(record.render_time_us);
                self.metrics.sum_callback_render_us = self
                    .metrics
                    .sum_callback_render_us
                    .saturating_add(record.render_time_us);
                self.last_progress_us = Some(record.timestamp_us);
                self.metrics.stall_duration_ms = 0;

                if self.phase == FreewheelPhase::Running {
                    let remaining_main = self
                        .config
                        .total_frames
                        .saturating_sub(self.metrics.frames_committed);
                    let to_main = record.frames_delivered.min(remaining_main);
                    self.metrics.frames_committed =
                        self.metrics.frames_committed.saturating_add(to_main);
                    let overflow = record.frames_delivered.saturating_sub(to_main);
                    if self.metrics.frames_committed >= self.config.total_frames {
                        if self.config.tail_flush_frames > 0 {
                            self.phase = FreewheelPhase::DrainingTail;
                            let remaining_tail = self
                                .config
                                .tail_flush_frames
                                .saturating_sub(self.metrics.tail_frames_committed);
                            let to_tail = overflow.min(remaining_tail);
                            self.metrics.tail_frames_committed =
                                self.metrics.tail_frames_committed.saturating_add(to_tail);
                            if self.metrics.tail_frames_committed >= self.config.tail_flush_frames {
                                self.begin_exit_freewheel(record.timestamp_us)?;
                            }
                        } else {
                            self.begin_exit_freewheel(record.timestamp_us)?;
                        }
                    }
                } else if self.phase == FreewheelPhase::DrainingTail {
                    let remaining_tail = self
                        .config
                        .tail_flush_frames
                        .saturating_sub(self.metrics.tail_frames_committed);
                    let to_tail = record.frames_delivered.min(remaining_tail);
                    self.metrics.tail_frames_committed =
                        self.metrics.tail_frames_committed.saturating_add(to_tail);
                    if self.metrics.tail_frames_committed >= self.config.tail_flush_frames {
                        self.begin_exit_freewheel(record.timestamp_us)?;
                    }
                }
            }
            CallbackOutcome::EmptyBuffer => {
                self.consecutive_empty_callbacks =
                    self.consecutive_empty_callbacks.saturating_add(1);
                self.metrics.callbacks_empty = self.metrics.callbacks_empty.saturating_add(1);
                self.update_stall(record.timestamp_us);
                if self.consecutive_empty_callbacks > self.config.max_consecutive_empty_callbacks {
                    return self.trigger_timeout(
                        TimeoutReason::EmptyCallbackLimitExceeded,
                        self.metrics.elapsed_wall_ms,
                    );
                }
                if self.metrics.stall_duration_ms > self.config.max_stall_ms {
                    return self.trigger_timeout(
                        TimeoutReason::CallbackStallExceeded,
                        self.metrics.elapsed_wall_ms,
                    );
                }
            }
            CallbackOutcome::XrunDetected => {
                self.metrics.xrun_count = self.metrics.xrun_count.saturating_add(1);
                self.xrun_retries_used = self.xrun_retries_used.saturating_add(1);
                self.update_stall(record.timestamp_us);
                if self.xrun_retries_used > self.config.max_xrun_retries {
                    return self.trigger_timeout(
                        TimeoutReason::XrunRetryLimitExceeded,
                        self.metrics.elapsed_wall_ms,
                    );
                }
            }
            CallbackOutcome::BackendError => {
                self.phase = FreewheelPhase::Faulted;
                self.exit_requested_at_us = Some(record.timestamp_us);
            }
            CallbackOutcome::Cancelled => {
                self.phase = FreewheelPhase::Aborted;
                self.exit_requested_at_us = Some(record.timestamp_us);
            }
        }
        Ok(())
    }

    pub fn check_watchdog(&mut self, now_us: u64) -> Result<(), BounceSpecError> {
        if !self.phase.is_active() {
            return Ok(());
        }
        self.ensure_monotonic(now_us)?;
        self.update_elapsed(now_us);
        self.update_stall(now_us);

        if self.phase == FreewheelPhase::ExitingFreewheel {
            if let Some(exit_ts) = self.exit_requested_at_us {
                let exit_wait_ms = now_us.saturating_sub(exit_ts) / 1_000;
                if exit_wait_ms > self.config.exit_handshake_timeout_ms {
                    return self.trigger_timeout(
                        TimeoutReason::ExitHandshakeTimeout,
                        self.metrics.elapsed_wall_ms,
                    );
                }
            }
            return Ok(());
        }

        if self.metrics.elapsed_wall_ms > self.config.max_wall_timeout_ms {
            return self.trigger_timeout(
                TimeoutReason::WallClockExceeded,
                self.metrics.elapsed_wall_ms,
            );
        }
        if self.metrics.stall_duration_ms > self.config.max_stall_ms {
            return self.trigger_timeout(
                TimeoutReason::CallbackStallExceeded,
                self.metrics.elapsed_wall_ms,
            );
        }
        Ok(())
    }

    pub fn begin_exit_freewheel(&mut self, now_us: u64) -> Result<(), BounceSpecError> {
        if !matches!(
            self.phase,
            FreewheelPhase::EnteringFreewheel
                | FreewheelPhase::Running
                | FreewheelPhase::DrainingTail
        ) {
            return Err(BounceSpecError::InvalidStateTransition {
                from: self.phase,
                to: FreewheelPhase::ExitingFreewheel,
            });
        }
        self.ensure_monotonic(now_us)?;
        self.phase = FreewheelPhase::ExitingFreewheel;
        self.exit_requested_at_us = Some(now_us);
        self.update_elapsed(now_us);
        Ok(())
    }

    pub fn confirm_freewheel_exited(&mut self, now_us: u64) -> Result<(), BounceSpecError> {
        if self.phase != FreewheelPhase::ExitingFreewheel {
            return Err(BounceSpecError::InvalidStateTransition {
                from: self.phase,
                to: FreewheelPhase::Completed,
            });
        }
        self.ensure_monotonic(now_us)?;
        self.update_elapsed(now_us);
        if self.config.require_exact_frame_count
            && (self.metrics.frames_committed < self.config.total_frames
                || self.metrics.tail_frames_committed < self.config.tail_flush_frames)
        {
            self.phase = FreewheelPhase::Aborted;
            return Ok(());
        }
        self.phase = FreewheelPhase::Completed;
        Ok(())
    }

    pub fn abort(&mut self, now_us: u64) -> Result<(), BounceSpecError> {
        if self.phase.is_terminal() {
            return Err(BounceSpecError::InvalidStateTransition {
                from: self.phase,
                to: FreewheelPhase::Aborted,
            });
        }
        if self.last_callback_us.is_some() {
            self.ensure_monotonic(now_us)?;
            self.update_elapsed(now_us);
        }
        self.phase = FreewheelPhase::Aborted;
        self.exit_requested_at_us = Some(now_us);
        Ok(())
    }

    pub fn build_exit_protection_plan(&self) -> ExitProtectionPlan {
        match self.phase {
            FreewheelPhase::Completed => ExitProtectionPlan {
                should_exit_freewheel: false,
                should_restore_realtime_clock: true,
                should_discard_partial_output: false,
                should_notify_host: true,
                fallback_reason: None,
                safe_frames_committed: self
                    .metrics
                    .frames_committed
                    .saturating_add(self.metrics.tail_frames_committed),
            },
            FreewheelPhase::TimedOut => ExitProtectionPlan {
                should_exit_freewheel: true,
                should_restore_realtime_clock: true,
                should_discard_partial_output: true,
                should_notify_host: true,
                fallback_reason: self.timeout_reason,
                safe_frames_committed: self.metrics.frames_committed,
            },
            FreewheelPhase::Aborted | FreewheelPhase::Faulted => ExitProtectionPlan {
                should_exit_freewheel: true,
                should_restore_realtime_clock: true,
                should_discard_partial_output: true,
                should_notify_host: true,
                fallback_reason: self.timeout_reason,
                safe_frames_committed: self.metrics.frames_committed,
            },
            FreewheelPhase::ExitingFreewheel => ExitProtectionPlan {
                should_exit_freewheel: true,
                should_restore_realtime_clock: true,
                should_discard_partial_output: false,
                should_notify_host: true,
                fallback_reason: None,
                safe_frames_committed: self
                    .metrics
                    .frames_committed
                    .saturating_add(self.metrics.tail_frames_committed),
            },
            FreewheelPhase::Idle
            | FreewheelPhase::EnteringFreewheel
            | FreewheelPhase::Running
            | FreewheelPhase::DrainingTail => ExitProtectionPlan {
                should_exit_freewheel: self.phase.is_active(),
                should_restore_realtime_clock: self.phase.is_active(),
                should_discard_partial_output: false,
                should_notify_host: false,
                fallback_reason: None,
                safe_frames_committed: self.metrics.frames_committed,
            },
        }
    }

    fn ensure_monotonic(&self, now_us: u64) -> Result<(), BounceSpecError> {
        if let Some(prev) = self.last_callback_us
            && now_us < prev
        {
            return Err(BounceSpecError::NonMonotonicTimestamp {
                previous_us: prev,
                current_us: now_us,
            });
        }
        Ok(())
    }

    fn update_elapsed(&mut self, now_us: u64) {
        if let Some(start) = self.started_at_us {
            self.metrics.elapsed_wall_ms = now_us.saturating_sub(start) / 1_000;
        }
    }

    fn update_stall(&mut self, now_us: u64) {
        if let Some(progress) = self.last_progress_us {
            self.metrics.stall_duration_ms = now_us.saturating_sub(progress) / 1_000;
        }
    }

    fn trigger_timeout(
        &mut self,
        reason: TimeoutReason,
        elapsed_ms: u64,
    ) -> Result<(), BounceSpecError> {
        self.phase = FreewheelPhase::TimedOut;
        self.timeout_reason = Some(reason);
        Err(BounceSpecError::TimeoutTriggered { reason, elapsed_ms })
    }
}

#[derive(Clone, Debug)]
pub struct FreewheelBounceScheduler {
    sessions: BTreeMap<u64, BounceSession>,
    active_session_id: Option<u64>,
    next_session_id: u64,
    max_retained_sessions: usize,
    phase_audit: BTreeMap<u64, FreewheelPhase>,
}

impl Default for FreewheelBounceScheduler {
    fn default() -> Self {
        Self::new(DEFAULT_MAX_RETAINED_SESSIONS)
    }
}

impl FreewheelBounceScheduler {
    pub fn new(max_retained_sessions: usize) -> Self {
        Self {
            sessions: BTreeMap::new(),
            active_session_id: None,
            next_session_id: 1,
            max_retained_sessions: max_retained_sessions.max(1),
            phase_audit: BTreeMap::new(),
        }
    }

    pub fn active_session_id(&self) -> Option<u64> {
        self.active_session_id
    }

    pub fn session_count(&self) -> usize {
        self.sessions.len()
    }

    pub fn get_session(&self, session_id: u64) -> Option<&BounceSession> {
        self.sessions.get(&session_id)
    }

    pub fn create_session(&mut self, config: BounceConfig) -> Result<u64, BounceSpecError> {
        if self.sessions.len() >= self.max_retained_sessions {
            return Err(BounceSpecError::SessionLimitReached {
                limit: self.max_retained_sessions,
            });
        }
        let session_id = self.next_session_id;
        self.next_session_id = self.next_session_id.saturating_add(1);
        let session = BounceSession::new(session_id, config)?;
        self.phase_audit.insert(session_id, session.phase);
        self.sessions.insert(session_id, session);
        Ok(session_id)
    }

    pub fn start_session(&mut self, session_id: u64, now_us: u64) -> Result<(), BounceSpecError> {
        if let Some(active_id) = self.active_session_id
            && active_id != session_id
        {
            return Err(BounceSpecError::FreewheelAlreadyActive {
                active_session_id: active_id,
            });
        }
        let session = self
            .sessions
            .get_mut(&session_id)
            .ok_or(BounceSpecError::UnknownSession { session_id })?;
        session.enter_freewheel(now_us)?;
        self.active_session_id = Some(session_id);
        self.phase_audit.insert(session_id, session.phase);
        Ok(())
    }

    pub fn confirm_entered(&mut self, session_id: u64, now_us: u64) -> Result<(), BounceSpecError> {
        let session = self
            .sessions
            .get_mut(&session_id)
            .ok_or(BounceSpecError::UnknownSession { session_id })?;
        session.confirm_freewheel_entered(now_us)?;
        self.phase_audit.insert(session_id, session.phase);
        Ok(())
    }

    pub fn dispatch_callback(
        &mut self,
        session_id: u64,
        record: CallbackRecord,
    ) -> Result<FreewheelPhase, BounceSpecError> {
        if self.active_session_id != Some(session_id) {
            return Err(BounceSpecError::FreewheelNotActive);
        }
        let session = self
            .sessions
            .get_mut(&session_id)
            .ok_or(BounceSpecError::UnknownSession { session_id })?;
        let outcome = session.schedule_callback(record);
        let current_phase = session.phase;
        self.phase_audit.insert(session_id, current_phase);
        if current_phase.is_terminal() {
            self.active_session_id = None;
        }
        outcome?;
        Ok(current_phase)
    }

    pub fn poll_watchdog(
        &mut self,
        session_id: u64,
        now_us: u64,
    ) -> Result<ExitProtectionPlan, BounceSpecError> {
        let session = self
            .sessions
            .get_mut(&session_id)
            .ok_or(BounceSpecError::UnknownSession { session_id })?;
        let check = session.check_watchdog(now_us);
        let plan = session.build_exit_protection_plan();
        self.phase_audit.insert(session_id, session.phase);
        if session.phase.is_terminal() && self.active_session_id == Some(session_id) {
            self.active_session_id = None;
        }
        check?;
        Ok(plan)
    }

    pub fn request_exit(&mut self, session_id: u64, now_us: u64) -> Result<(), BounceSpecError> {
        let session = self
            .sessions
            .get_mut(&session_id)
            .ok_or(BounceSpecError::UnknownSession { session_id })?;
        session.begin_exit_freewheel(now_us)?;
        self.phase_audit.insert(session_id, session.phase);
        Ok(())
    }

    pub fn confirm_exited(
        &mut self,
        session_id: u64,
        now_us: u64,
    ) -> Result<ExitProtectionPlan, BounceSpecError> {
        let session = self
            .sessions
            .get_mut(&session_id)
            .ok_or(BounceSpecError::UnknownSession { session_id })?;
        session.confirm_freewheel_exited(now_us)?;
        let plan = session.build_exit_protection_plan();
        self.phase_audit.insert(session_id, session.phase);
        if self.active_session_id == Some(session_id) {
            self.active_session_id = None;
        }
        Ok(plan)
    }

    pub fn abort_session(
        &mut self,
        session_id: u64,
        now_us: u64,
    ) -> Result<ExitProtectionPlan, BounceSpecError> {
        let session = self
            .sessions
            .get_mut(&session_id)
            .ok_or(BounceSpecError::UnknownSession { session_id })?;
        session.abort(now_us)?;
        let plan = session.build_exit_protection_plan();
        self.phase_audit.insert(session_id, session.phase);
        if self.active_session_id == Some(session_id) {
            self.active_session_id = None;
        }
        Ok(plan)
    }

    pub fn summary_by_phase(&self) -> BTreeMap<FreewheelPhase, usize> {
        let mut summary = BTreeMap::new();
        for phase in self.phase_audit.values() {
            let entry = summary.entry(*phase).or_insert(0usize);
            *entry = (*entry).saturating_add(1);
        }
        summary
    }
}

#[cfg(test)]
mod tests;

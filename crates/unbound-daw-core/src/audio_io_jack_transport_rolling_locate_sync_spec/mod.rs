use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 768_000;
const MIN_BUFFER_FRAMES: u32 = 16;
const MAX_BUFFER_FRAMES: u32 = 16_384;
const MIN_SYNC_TIMEOUT_MS: u64 = 10;
const MAX_SYNC_TIMEOUT_MS: u64 = 30_000;
const DEFAULT_SYNC_TIMEOUT_MS: u64 = 2_000;
const DEFAULT_POLL_INTERVAL_MS: u64 = 5;
const DEFAULT_MAX_LOCATE_RETRIES: u32 = 3;
const MICROS_PER_MILLI: u64 = 1_000;
const MICROS_PER_SECOND: u64 = 1_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TransportState {
    Stopped,
    Starting,
    Rolling,
    Looping,
}

impl TransportState {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Stopped => "已停止",
            Self::Starting => "慢同步等待中",
            Self::Rolling => "正在播放",
            Self::Looping => "循环播放中",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClientSyncState {
    Idle,
    Pending,
    Ready,
    TimedOut,
    Failed,
    Excluded,
}

impl ClientSyncState {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Idle => "空闲",
            Self::Pending => "同步中",
            Self::Ready => "已就绪",
            Self::TimedOut => "已超时",
            Self::Failed => "同步失败",
            Self::Excluded => "已排除",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncTransitionOutcome {
    StateChanged {
        from: TransportState,
        to: TransportState,
        target_frame: u64,
    },
    WaitingForClients {
        pending_count: usize,
        ready_count: usize,
    },
    PartialTimeoutFallback {
        timed_out_count: usize,
        target_frame: u64,
    },
    AbortedDueToTimeout {
        timed_out_count: usize,
        required_blocked: bool,
    },
    NoOp,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JackTransportSyncConfig {
    pub sample_rate_hz: u32,
    pub buffer_frames: u32,
    pub sync_timeout_ms: u64,
    pub poll_interval_ms: u64,
    pub max_locate_retries: u32,
    pub allow_partial_ready_fallback: bool,
    pub require_bbt_alignment: bool,
}

impl Default for JackTransportSyncConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000,
            buffer_frames: 128,
            sync_timeout_ms: DEFAULT_SYNC_TIMEOUT_MS,
            poll_interval_ms: DEFAULT_POLL_INTERVAL_MS,
            max_locate_retries: DEFAULT_MAX_LOCATE_RETRIES,
            allow_partial_ready_fallback: false,
            require_bbt_alignment: true,
        }
    }
}

impl JackTransportSyncConfig {
    pub fn validate(&self) -> Result<(), JackTransportSyncError> {
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(JackTransportSyncError::InvalidSampleRate(
                self.sample_rate_hz,
            ));
        }
        if self.buffer_frames < MIN_BUFFER_FRAMES || self.buffer_frames > MAX_BUFFER_FRAMES {
            return Err(JackTransportSyncError::InvalidBufferFrames(
                self.buffer_frames,
            ));
        }
        if self.sync_timeout_ms < MIN_SYNC_TIMEOUT_MS || self.sync_timeout_ms > MAX_SYNC_TIMEOUT_MS
        {
            return Err(JackTransportSyncError::InvalidSyncTimeoutMs(
                self.sync_timeout_ms,
            ));
        }
        if self.poll_interval_ms == 0 || self.poll_interval_ms > self.sync_timeout_ms {
            return Err(JackTransportSyncError::InvalidPollIntervalMs {
                poll_ms: self.poll_interval_ms,
                timeout_ms: self.sync_timeout_ms,
            });
        }
        Ok(())
    }

    pub fn timeout_budget_us(&self) -> u64 {
        self.sync_timeout_ms.saturating_mul(MICROS_PER_MILLI)
    }

    pub fn block_duration_us(&self) -> u64 {
        let numerator = u64::from(self.buffer_frames).saturating_mul(MICROS_PER_SECOND);
        let denom = u64::from(self.sample_rate_hz).max(1);
        numerator / denom
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlowSyncClient {
    pub client_id: String,
    pub label: String,
    pub is_slow_sync: bool,
    pub priority: u32,
    pub required: bool,
    pub registered_at_frame: u64,
    pub last_ready_frame: Option<u64>,
    pub sync_state: ClientSyncState,
    pub consecutive_timeouts: u32,
    pub last_sync_latency_us: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocateRequest {
    pub request_id: u64,
    pub target_frame: u64,
    pub issued_at_us: u64,
    pub retry_count: u32,
    pub resume_rolling_after_sync: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransportSyncSnapshot {
    pub transport_state: TransportState,
    pub current_frame: u64,
    pub pending_locate: Option<LocateRequest>,
    pub active_clients: BTreeMap<String, SlowSyncClient>,
    pub timed_out_clients: BTreeSet<String>,
    pub last_transition_us: u64,
    pub timeout_events: u64,
    pub completed_locates: u64,
    pub aborted_locates: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncAuditReport {
    pub transport_state: TransportState,
    pub current_frame: u64,
    pub target_frame: Option<u64>,
    pub elapsed_us: u64,
    pub budget_us: u64,
    pub pending_count: usize,
    pub ready_count: usize,
    pub timed_out_count: usize,
    pub failed_count: usize,
    pub excluded_count: usize,
    pub required_blocked: bool,
    pub can_start_rolling: bool,
    pub remaining_timeout_us: u64,
    pub slowest_client_id: Option<String>,
    pub slowest_latency_us: Option<u64>,
    pub blocking_clients: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JackTransportSyncError {
    InvalidSampleRate(u32),
    InvalidBufferFrames(u32),
    InvalidSyncTimeoutMs(u64),
    InvalidPollIntervalMs {
        poll_ms: u64,
        timeout_ms: u64,
    },
    EmptyClientId,
    DuplicateClient(String),
    UnknownClient(String),
    InvalidTimestamp {
        current_us: u64,
        last_us: u64,
    },
    NoActiveLocate,
    MaxLocateRetriesExceeded {
        request_id: u64,
        retries: u32,
    },
    RequiredClientTimedOut(String),
    ClientExcluded(String),
    InvalidTransition {
        from: TransportState,
        to: TransportState,
    },
    EmptyLoopRange {
        start_frame: u64,
        end_frame: u64,
    },
}

impl fmt::Display for JackTransportSyncError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate(rate) => {
                write!(f, "采样率 {} Hz 超出允许范围", rate)
            }
            Self::InvalidBufferFrames(frames) => {
                write!(f, "缓冲帧数 {} 超出允许范围", frames)
            }
            Self::InvalidSyncTimeoutMs(ms) => {
                write!(f, "慢同步超时时间 {} 毫秒超出允许范围", ms)
            }
            Self::InvalidPollIntervalMs {
                poll_ms,
                timeout_ms,
            } => {
                write!(
                    f,
                    "轮询间隔 {} 毫秒无效，必须大于 0 且不超过超时阈值 {} 毫秒",
                    poll_ms, timeout_ms
                )
            }
            Self::EmptyClientId => write!(f, "客户端标识不能为空"),
            Self::DuplicateClient(id) => write!(f, "客户端 {} 已存在，禁止重复注册", id),
            Self::UnknownClient(id) => write!(f, "未找到已注册的客户端 {}", id),
            Self::InvalidTimestamp {
                current_us,
                last_us,
            } => {
                write!(
                    f,
                    "时间戳 {} 微秒早于上一次状态转换时间 {} 微秒",
                    current_us, last_us
                )
            }
            Self::NoActiveLocate => write!(f, "当前没有进行中的定位同步请求"),
            Self::MaxLocateRetriesExceeded {
                request_id,
                retries,
            } => {
                write!(f, "定位请求 {} 重试次数 {} 已超过上限", request_id, retries)
            }
            Self::RequiredClientTimedOut(id) => {
                write!(f, "关键慢同步客户端 {} 超时，已阻止进入播放状态", id)
            }
            Self::ClientExcluded(id) => {
                write!(f, "客户端 {} 当前处于已排除状态，不能参与同步汇报", id)
            }
            Self::InvalidTransition { from, to } => {
                write!(
                    f,
                    "不允许从 {} 状态直接转换到 {} 状态",
                    from.as_str(),
                    to.as_str()
                )
            }
            Self::EmptyLoopRange {
                start_frame,
                end_frame,
            } => {
                write!(
                    f,
                    "循环区间无效：起始帧 {} 必须小于结束帧 {}",
                    start_frame, end_frame
                )
            }
        }
    }
}

impl Error for JackTransportSyncError {}

#[derive(Debug, Clone)]
pub struct JackTransportSyncSpec {
    config: JackTransportSyncConfig,
    snapshot: TransportSyncSnapshot,
    loop_range: Option<(u64, u64)>,
}

impl JackTransportSyncSpec {
    pub fn new(config: JackTransportSyncConfig) -> Result<Self, JackTransportSyncError> {
        config.validate()?;
        Ok(Self {
            config,
            snapshot: TransportSyncSnapshot {
                transport_state: TransportState::Stopped,
                current_frame: 0,
                pending_locate: None,
                active_clients: BTreeMap::new(),
                timed_out_clients: BTreeSet::new(),
                last_transition_us: 0,
                timeout_events: 0,
                completed_locates: 0,
                aborted_locates: 0,
            },
            loop_range: None,
        })
    }

    pub fn config(&self) -> &JackTransportSyncConfig {
        &self.config
    }

    pub fn snapshot(&self) -> &TransportSyncSnapshot {
        &self.snapshot
    }

    pub fn frames_to_us(&self, frames: u64) -> u64 {
        let numerator = frames.saturating_mul(MICROS_PER_SECOND);
        let denom = u64::from(self.config.sample_rate_hz).max(1);
        numerator / denom
    }

    pub fn timeout_budget_us(&self) -> u64 {
        self.config.timeout_budget_us()
    }

    pub fn block_duration_us(&self) -> u64 {
        self.config.block_duration_us()
    }

    pub fn set_loop_range(
        &mut self,
        start_frame: u64,
        end_frame: u64,
    ) -> Result<(), JackTransportSyncError> {
        if start_frame >= end_frame {
            return Err(JackTransportSyncError::EmptyLoopRange {
                start_frame,
                end_frame,
            });
        }
        self.loop_range = Some((start_frame, end_frame));
        Ok(())
    }

    pub fn clear_loop_range(&mut self) {
        self.loop_range = None;
    }

    pub fn register_client(
        &mut self,
        client_id: String,
        label: String,
        is_slow_sync: bool,
        priority: u32,
        required: bool,
        now_frame: u64,
    ) -> Result<(), JackTransportSyncError> {
        let trimmed = client_id.trim();
        if trimmed.is_empty() {
            return Err(JackTransportSyncError::EmptyClientId);
        }
        if self.snapshot.active_clients.contains_key(trimmed) {
            return Err(JackTransportSyncError::DuplicateClient(trimmed.to_string()));
        }
        let client_state =
            if is_slow_sync && self.snapshot.transport_state == TransportState::Starting {
                ClientSyncState::Pending
            } else {
                ClientSyncState::Idle
            };
        let client = SlowSyncClient {
            client_id: trimmed.to_string(),
            label,
            is_slow_sync,
            priority,
            required,
            registered_at_frame: now_frame,
            last_ready_frame: None,
            sync_state: client_state,
            consecutive_timeouts: 0,
            last_sync_latency_us: None,
        };
        self.snapshot
            .active_clients
            .insert(trimmed.to_string(), client);
        Ok(())
    }

    pub fn unregister_client(
        &mut self,
        client_id: &str,
    ) -> Result<SlowSyncClient, JackTransportSyncError> {
        let Some(removed) = self.snapshot.active_clients.remove(client_id) else {
            return Err(JackTransportSyncError::UnknownClient(client_id.to_string()));
        };
        self.snapshot.timed_out_clients.remove(client_id);
        Ok(removed)
    }

    pub fn set_client_excluded(
        &mut self,
        client_id: &str,
        excluded: bool,
    ) -> Result<(), JackTransportSyncError> {
        let Some(client) = self.snapshot.active_clients.get_mut(client_id) else {
            return Err(JackTransportSyncError::UnknownClient(client_id.to_string()));
        };
        if excluded {
            client.sync_state = ClientSyncState::Excluded;
            self.snapshot.timed_out_clients.remove(client_id);
        } else {
            client.sync_state = ClientSyncState::Idle;
        }
        Ok(())
    }

    pub fn request_locate(
        &mut self,
        request_id: u64,
        target_frame: u64,
        now_us: u64,
        resume_rolling_after_sync: bool,
    ) -> Result<SyncTransitionOutcome, JackTransportSyncError> {
        self.ensure_monotonic_timestamp(now_us)?;
        let from = self.snapshot.transport_state;
        let retry_count = match &self.snapshot.pending_locate {
            Some(existing) if existing.request_id == request_id => {
                let next_retry = existing.retry_count.saturating_add(1);
                if next_retry > self.config.max_locate_retries {
                    return Err(JackTransportSyncError::MaxLocateRetriesExceeded {
                        request_id,
                        retries: next_retry,
                    });
                }
                next_retry
            }
            _ => 0,
        };

        self.snapshot.timed_out_clients.clear();
        self.snapshot.current_frame = target_frame;
        self.snapshot.last_transition_us = now_us;

        let mut slow_sync_pending = 0usize;
        for client in self.snapshot.active_clients.values_mut() {
            if client.sync_state == ClientSyncState::Excluded {
                continue;
            }
            if client.is_slow_sync {
                client.sync_state = ClientSyncState::Pending;
                slow_sync_pending = slow_sync_pending.saturating_add(1);
            } else {
                client.sync_state = ClientSyncState::Ready;
                client.last_ready_frame = Some(target_frame);
            }
        }

        if slow_sync_pending == 0 {
            self.snapshot.pending_locate = None;
            self.snapshot.completed_locates = self.snapshot.completed_locates.saturating_add(1);
            let target_state = if resume_rolling_after_sync {
                self.next_active_play_state()
            } else {
                TransportState::Stopped
            };
            self.snapshot.transport_state = target_state;
            return Ok(SyncTransitionOutcome::StateChanged {
                from,
                to: target_state,
                target_frame,
            });
        }

        self.snapshot.pending_locate = Some(LocateRequest {
            request_id,
            target_frame,
            issued_at_us: now_us,
            retry_count,
            resume_rolling_after_sync,
        });
        self.snapshot.transport_state = TransportState::Starting;

        Ok(SyncTransitionOutcome::StateChanged {
            from,
            to: TransportState::Starting,
            target_frame,
        })
    }

    pub fn start_transport(
        &mut self,
        now_us: u64,
    ) -> Result<SyncTransitionOutcome, JackTransportSyncError> {
        self.ensure_monotonic_timestamp(now_us)?;
        let from = self.snapshot.transport_state;
        if from == TransportState::Rolling || from == TransportState::Looping {
            return Ok(SyncTransitionOutcome::NoOp);
        }
        let target_frame = self.snapshot.current_frame;
        let has_slow_sync = self
            .snapshot
            .active_clients
            .values()
            .any(|c| c.is_slow_sync && c.sync_state != ClientSyncState::Excluded);

        self.snapshot.last_transition_us = now_us;
        if !has_slow_sync {
            let next_state = self.next_active_play_state();
            self.snapshot.transport_state = next_state;
            return Ok(SyncTransitionOutcome::StateChanged {
                from,
                to: next_state,
                target_frame,
            });
        }

        let request_id = self
            .snapshot
            .completed_locates
            .saturating_add(self.snapshot.aborted_locates)
            .saturating_add(1);
        self.request_locate(request_id, target_frame, now_us, true)
    }

    pub fn stop_transport(
        &mut self,
        now_us: u64,
    ) -> Result<SyncTransitionOutcome, JackTransportSyncError> {
        self.ensure_monotonic_timestamp(now_us)?;
        let from = self.snapshot.transport_state;
        let target_frame = self.snapshot.current_frame;
        self.snapshot.last_transition_us = now_us;
        self.snapshot.pending_locate = None;
        self.snapshot.timed_out_clients.clear();
        for client in self.snapshot.active_clients.values_mut() {
            if client.sync_state != ClientSyncState::Excluded {
                client.sync_state = ClientSyncState::Idle;
            }
        }
        self.snapshot.transport_state = TransportState::Stopped;
        if from == TransportState::Stopped {
            return Ok(SyncTransitionOutcome::NoOp);
        }
        Ok(SyncTransitionOutcome::StateChanged {
            from,
            to: TransportState::Stopped,
            target_frame,
        })
    }

    pub fn report_client_ready(
        &mut self,
        client_id: &str,
        ready_frame: u64,
        now_us: u64,
    ) -> Result<SyncTransitionOutcome, JackTransportSyncError> {
        self.ensure_monotonic_timestamp(now_us)?;
        let Some(locate) = self.snapshot.pending_locate.clone() else {
            return Err(JackTransportSyncError::NoActiveLocate);
        };
        let Some(client) = self.snapshot.active_clients.get_mut(client_id) else {
            return Err(JackTransportSyncError::UnknownClient(client_id.to_string()));
        };
        if client.sync_state == ClientSyncState::Excluded {
            return Err(JackTransportSyncError::ClientExcluded(
                client_id.to_string(),
            ));
        }

        let latency_us = now_us.saturating_sub(locate.issued_at_us);
        client.last_sync_latency_us = Some(latency_us);
        client.last_ready_frame = Some(ready_frame);
        if ready_frame == locate.target_frame {
            client.sync_state = ClientSyncState::Ready;
            client.consecutive_timeouts = 0;
            self.snapshot.timed_out_clients.remove(client_id);
        } else {
            client.sync_state = ClientSyncState::Pending;
        }

        self.snapshot.last_transition_us = now_us;
        self.evaluate_pending_locate(now_us)
    }

    pub fn report_client_failed(
        &mut self,
        client_id: &str,
        now_us: u64,
    ) -> Result<SyncTransitionOutcome, JackTransportSyncError> {
        self.ensure_monotonic_timestamp(now_us)?;
        if self.snapshot.pending_locate.is_none() {
            return Err(JackTransportSyncError::NoActiveLocate);
        }
        let Some(client) = self.snapshot.active_clients.get_mut(client_id) else {
            return Err(JackTransportSyncError::UnknownClient(client_id.to_string()));
        };
        if client.sync_state == ClientSyncState::Excluded {
            return Err(JackTransportSyncError::ClientExcluded(
                client_id.to_string(),
            ));
        }
        let required = client.required;
        client.sync_state = ClientSyncState::Failed;
        client.consecutive_timeouts = client.consecutive_timeouts.saturating_add(1);
        self.snapshot.last_transition_us = now_us;

        if required {
            self.snapshot.pending_locate = None;
            self.snapshot.transport_state = TransportState::Stopped;
            self.snapshot.aborted_locates = self.snapshot.aborted_locates.saturating_add(1);
            return Ok(SyncTransitionOutcome::AbortedDueToTimeout {
                timed_out_count: self.snapshot.timed_out_clients.len().saturating_add(1),
                required_blocked: true,
            });
        }

        self.evaluate_pending_locate(now_us)
    }

    pub fn advance_clock(
        &mut self,
        now_us: u64,
    ) -> Result<SyncTransitionOutcome, JackTransportSyncError> {
        self.ensure_monotonic_timestamp(now_us)?;
        self.snapshot.last_transition_us = now_us;
        if self.snapshot.pending_locate.is_none() {
            return Ok(SyncTransitionOutcome::NoOp);
        }
        self.evaluate_pending_locate(now_us)
    }

    pub fn audit(&self, now_us: u64) -> Result<SyncAuditReport, JackTransportSyncError> {
        self.ensure_monotonic_timestamp(now_us)?;
        let budget_us = self.config.timeout_budget_us();
        let (target_frame, elapsed_us) = match &self.snapshot.pending_locate {
            Some(locate) => (
                Some(locate.target_frame),
                now_us.saturating_sub(locate.issued_at_us),
            ),
            None => (None, 0),
        };

        let mut pending_count = 0usize;
        let mut ready_count = 0usize;
        let mut timed_out_count = 0usize;
        let mut failed_count = 0usize;
        let mut excluded_count = 0usize;
        let mut required_blocked = false;
        let mut blocking_clients = BTreeSet::new();
        let mut slowest_client_id: Option<String> = None;
        let mut slowest_latency_us: Option<u64> = None;

        for (id, client) in &self.snapshot.active_clients {
            if let Some(latency) = client.last_sync_latency_us {
                let replace = match slowest_latency_us {
                    Some(prev) => latency > prev,
                    None => true,
                };
                if replace {
                    slowest_latency_us = Some(latency);
                    slowest_client_id = Some(id.clone());
                }
            }
            match client.sync_state {
                ClientSyncState::Pending => {
                    pending_count = pending_count.saturating_add(1);
                    blocking_clients.insert(id.clone());
                    if client.required {
                        required_blocked = true;
                    }
                }
                ClientSyncState::Ready => {
                    ready_count = ready_count.saturating_add(1);
                }
                ClientSyncState::TimedOut => {
                    timed_out_count = timed_out_count.saturating_add(1);
                    blocking_clients.insert(id.clone());
                    if client.required {
                        required_blocked = true;
                    }
                }
                ClientSyncState::Failed => {
                    failed_count = failed_count.saturating_add(1);
                    blocking_clients.insert(id.clone());
                    if client.required {
                        required_blocked = true;
                    }
                }
                ClientSyncState::Excluded => {
                    excluded_count = excluded_count.saturating_add(1);
                }
                ClientSyncState::Idle => {}
            }
        }

        let remaining_timeout_us = budget_us.saturating_sub(elapsed_us);
        let can_start_rolling = pending_count == 0
            && failed_count == 0
            && (timed_out_count == 0
                || (self.config.allow_partial_ready_fallback && !required_blocked));

        Ok(SyncAuditReport {
            transport_state: self.snapshot.transport_state,
            current_frame: self.snapshot.current_frame,
            target_frame,
            elapsed_us,
            budget_us,
            pending_count,
            ready_count,
            timed_out_count,
            failed_count,
            excluded_count,
            required_blocked,
            can_start_rolling,
            remaining_timeout_us,
            slowest_client_id,
            slowest_latency_us,
            blocking_clients,
        })
    }

    fn ensure_monotonic_timestamp(&self, now_us: u64) -> Result<(), JackTransportSyncError> {
        if now_us < self.snapshot.last_transition_us {
            return Err(JackTransportSyncError::InvalidTimestamp {
                current_us: now_us,
                last_us: self.snapshot.last_transition_us,
            });
        }
        Ok(())
    }

    fn next_active_play_state(&self) -> TransportState {
        if self.loop_range.is_some() {
            TransportState::Looping
        } else {
            TransportState::Rolling
        }
    }

    fn evaluate_pending_locate(
        &mut self,
        now_us: u64,
    ) -> Result<SyncTransitionOutcome, JackTransportSyncError> {
        let Some(locate) = self.snapshot.pending_locate.clone() else {
            return Ok(SyncTransitionOutcome::NoOp);
        };
        let from = self.snapshot.transport_state;
        let elapsed_us = now_us.saturating_sub(locate.issued_at_us);
        let budget_us = self.config.timeout_budget_us();
        let timed_out = elapsed_us >= budget_us;

        let mut pending_count = 0usize;
        let mut ready_count = 0usize;
        let mut newly_timed_out = Vec::new();
        let mut required_blocked = false;
        let mut failed_non_required = 0usize;

        for (id, client) in &mut self.snapshot.active_clients {
            match client.sync_state {
                ClientSyncState::Pending => {
                    if timed_out {
                        client.sync_state = ClientSyncState::TimedOut;
                        client.consecutive_timeouts = client.consecutive_timeouts.saturating_add(1);
                        newly_timed_out.push(id.clone());
                        if client.required {
                            required_blocked = true;
                        }
                    } else {
                        pending_count = pending_count.saturating_add(1);
                    }
                }
                ClientSyncState::Ready => {
                    ready_count = ready_count.saturating_add(1);
                }
                ClientSyncState::TimedOut => {
                    if client.required {
                        required_blocked = true;
                    }
                }
                ClientSyncState::Failed => {
                    if client.required {
                        required_blocked = true;
                    } else {
                        failed_non_required = failed_non_required.saturating_add(1);
                    }
                }
                ClientSyncState::Idle | ClientSyncState::Excluded => {}
            }
        }

        if !newly_timed_out.is_empty() {
            self.snapshot.timeout_events = self
                .snapshot
                .timeout_events
                .saturating_add(newly_timed_out.len() as u64);
            for id in newly_timed_out {
                self.snapshot.timed_out_clients.insert(id);
            }
        }

        if timed_out || !self.snapshot.timed_out_clients.is_empty() {
            if required_blocked || !self.config.allow_partial_ready_fallback {
                let timed_out_count = self.snapshot.timed_out_clients.len();
                self.snapshot.pending_locate = None;
                self.snapshot.transport_state = TransportState::Stopped;
                self.snapshot.aborted_locates = self.snapshot.aborted_locates.saturating_add(1);
                return Ok(SyncTransitionOutcome::AbortedDueToTimeout {
                    timed_out_count,
                    required_blocked,
                });
            }

            let timed_out_count = self.snapshot.timed_out_clients.len();
            self.snapshot.pending_locate = None;
            self.snapshot.completed_locates = self.snapshot.completed_locates.saturating_add(1);
            self.snapshot.transport_state = if locate.resume_rolling_after_sync {
                self.next_active_play_state()
            } else {
                TransportState::Stopped
            };
            return Ok(SyncTransitionOutcome::PartialTimeoutFallback {
                timed_out_count,
                target_frame: locate.target_frame,
            });
        }

        if pending_count == 0 {
            self.snapshot.pending_locate = None;
            self.snapshot.completed_locates = self.snapshot.completed_locates.saturating_add(1);
            let next_state = if locate.resume_rolling_after_sync {
                self.next_active_play_state()
            } else {
                TransportState::Stopped
            };
            self.snapshot.transport_state = next_state;
            if failed_non_required > 0 && !self.config.allow_partial_ready_fallback {
                self.snapshot.transport_state = TransportState::Stopped;
                return Ok(SyncTransitionOutcome::AbortedDueToTimeout {
                    timed_out_count: failed_non_required,
                    required_blocked: false,
                });
            }
            return Ok(SyncTransitionOutcome::StateChanged {
                from,
                to: next_state,
                target_frame: locate.target_frame,
            });
        }

        Ok(SyncTransitionOutcome::WaitingForClients {
            pending_count,
            ready_count,
        })
    }
}

#[cfg(test)]
mod tests;

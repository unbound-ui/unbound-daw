use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_MIN_SAMPLE_RATE: u32 = 8_000;
const DEFAULT_MAX_SAMPLE_RATE: u32 = 384_000;
const DEFAULT_MIN_BUFFER_SIZE: u32 = 16;
const DEFAULT_MAX_BUFFER_SIZE: u32 = 16_384;
const DEFAULT_MIN_TIMEOUT_US: u64 = 1_000;
const DEFAULT_MAX_TIMEOUT_US: u64 = 10_000_000;
const DEFAULT_MIN_TEMPO_MBPM: u32 = 10_000;
const DEFAULT_MAX_TEMPO_MBPM: u32 = 999_000;
const DEFAULT_MIN_TICKS_PER_BEAT: u32 = 24;
const DEFAULT_MAX_TICKS_PER_BEAT: u32 = 96_000;
const DEFAULT_AUDIT_LOG_LIMIT: usize = 256;
const MILLI_BPM_MINUTE_DENOM: u128 = 60_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JackTransportError {
    InvalidClientId,
    ClientAlreadyRegistered(String),
    ClientNotFound(String),
    InvalidSampleRate(u32),
    InvalidBufferSize(u32),
    InvalidSyncTimeoutUs(u64),
    InvalidTempoMbpm(u32),
    InvalidTimeSignature {
        beats_per_bar: u16,
        beat_type: u16,
    },
    InvalidTicksPerBeat(u32),
    InvalidBbtPosition {
        bar: u32,
        beat: u16,
        tick: u32,
    },
    TimebaseAlreadyHeld {
        holder: String,
        requested: String,
    },
    NotTimebaseMaster {
        requested: String,
        holder: Option<String>,
    },
    TimebaseEpochMismatch {
        expected: u64,
        actual: u64,
    },
    HandoffTargetNotRegistered(String),
    HandoffToSelf(String),
    BbtFrameOutOfOrder {
        last_frame: u64,
        actual_frame: u64,
    },
    ArithmeticOverflow,
    EmptyClientSet,
}

impl fmt::Display for JackTransportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidClientId => write!(f, "客户端标识为空或包含非法空白字符"),
            Self::ClientAlreadyRegistered(id) => write!(f, "客户端已注册：{id}"),
            Self::ClientNotFound(id) => write!(f, "未找到已注册客户端：{id}"),
            Self::InvalidSampleRate(rate) => write!(f, "采样率超出允许范围：{rate}"),
            Self::InvalidBufferSize(size) => write!(f, "缓冲帧数超出允许范围：{size}"),
            Self::InvalidSyncTimeoutUs(us) => write!(f, "同步超时微秒数超出允许范围：{us}"),
            Self::InvalidTempoMbpm(mbpm) => write!(f, "速度毫拍每分超出允许范围：{mbpm}"),
            Self::InvalidTimeSignature {
                beats_per_bar,
                beat_type,
            } => write!(f, "拍号无效：{beats_per_bar}/{beat_type}"),
            Self::InvalidTicksPerBeat(ticks) => write!(f, "每拍刻数超出允许范围：{ticks}"),
            Self::InvalidBbtPosition { bar, beat, tick } => {
                write!(f, "小节拍位位置无效：{bar}:{beat}:{tick}")
            }
            Self::TimebaseAlreadyHeld { holder, requested } => {
                write!(
                    f,
                    "时间基准主控已被 {holder} 持有，拒绝 {requested} 的条件抢占"
                )
            }
            Self::NotTimebaseMaster { requested, holder } => match holder {
                Some(current) => write!(
                    f,
                    "客户端 {requested} 不是当前时间基准主控，当前主控为 {current}"
                ),
                None => write!(f, "客户端 {requested} 不是当前时间基准主控，当前无主控"),
            },
            Self::TimebaseEpochMismatch { expected, actual } => {
                write!(f, "时间基准纪元不匹配：期望 {expected}，实际 {actual}")
            }
            Self::HandoffTargetNotRegistered(id) => {
                write!(f, "时间基准交接目标客户端未注册：{id}")
            }
            Self::HandoffToSelf(id) => write!(f, "禁止向自身交接时间基准主控：{id}"),
            Self::BbtFrameOutOfOrder {
                last_frame,
                actual_frame,
            } => write!(
                f,
                "小节拍位发布帧号回退：上次为 {last_frame}，本次为 {actual_frame}"
            ),
            Self::ArithmeticOverflow => write!(f, "时间与拍位换算发生算术溢出"),
            Self::EmptyClientSet => write!(f, "当前没有已注册的传输客户端"),
        }
    }
}

impl Error for JackTransportError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TransportState {
    Stopped,
    Starting,
    Rolling,
    Looping,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClientSyncState {
    Ready,
    Syncing,
    TimedOut,
    Bypassed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeoutPolicy {
    StartAnyway,
    DegradeBypassClient,
    AbortStart,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncArbiterAction {
    StayStopped,
    HoldStarting,
    StartRolling,
    ProceedWithTimeout,
    AbortToStopped,
    ContinueRolling,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimebaseClaimMode {
    Conditional,
    Unconditional,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandoffReason {
    InitialClaim,
    PreemptiveTakeover,
    GracefulHandoff,
    MasterReleased,
    MasterUnregistered,
    MasterBypassed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncClientConfig {
    pub client_id: String,
    pub is_slow_sync: bool,
    pub timeout_us: u64,
    pub max_consecutive_timeouts: u32,
    pub priority: u32,
}

impl SyncClientConfig {
    pub fn validate(&self) -> Result<(), JackTransportError> {
        validate_client_id(&self.client_id)?;
        validate_timeout_us(self.timeout_us)?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncClientRecord {
    pub config: SyncClientConfig,
    pub state: ClientSyncState,
    pub sync_started_at_us: Option<u64>,
    pub last_sync_duration_us: u64,
    pub consecutive_timeouts: u32,
    pub total_timeouts: u64,
    pub total_ready_acks: u64,
    pub is_bypassed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncArbitrationReport {
    pub cycle_index: u64,
    pub now_us: u64,
    pub previous_state: TransportState,
    pub next_state: TransportState,
    pub action: SyncArbiterAction,
    pub pending_clients: Vec<String>,
    pub timed_out_clients: Vec<String>,
    pub newly_bypassed_clients: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BbtPosition {
    pub bar: u32,
    pub beat: u16,
    pub tick: u32,
    pub bar_start_tick: u64,
    pub beats_per_bar: u16,
    pub beat_type: u16,
    pub ticks_per_beat: u32,
    pub tempo_mbpm: u32,
    pub frame: u64,
    pub sample_rate: u32,
    pub epoch: u64,
    pub publisher_id: String,
}

impl BbtPosition {
    pub fn validate(&self) -> Result<(), JackTransportError> {
        validate_client_id(&self.publisher_id)?;
        validate_sample_rate(self.sample_rate)?;
        validate_tempo_mbpm(self.tempo_mbpm)?;
        validate_time_signature(self.beats_per_bar, self.beat_type)?;
        validate_ticks_per_beat(self.ticks_per_beat)?;
        if self.bar == 0 || self.beat == 0 || self.beat > self.beats_per_bar {
            return Err(JackTransportError::InvalidBbtPosition {
                bar: self.bar,
                beat: self.beat,
                tick: self.tick,
            });
        }
        if self.tick >= self.ticks_per_beat {
            return Err(JackTransportError::InvalidBbtPosition {
                bar: self.bar,
                beat: self.beat,
                tick: self.tick,
            });
        }
        let expected_bar_start = u64::from(self.bar - 1)
            .checked_mul(u64::from(self.beats_per_bar))
            .and_then(|v| v.checked_mul(u64::from(self.ticks_per_beat)))
            .ok_or(JackTransportError::ArithmeticOverflow)?;
        if self.bar_start_tick != expected_bar_start {
            return Err(JackTransportError::InvalidBbtPosition {
                bar: self.bar,
                beat: self.beat,
                tick: self.tick,
            });
        }
        Ok(())
    }

    pub fn compute_from_frame(
        frame: u64,
        sample_rate: u32,
        tempo_mbpm: u32,
        beats_per_bar: u16,
        beat_type: u16,
        ticks_per_beat: u32,
        epoch: u64,
        publisher_id: String,
    ) -> Result<Self, JackTransportError> {
        validate_client_id(&publisher_id)?;
        validate_sample_rate(sample_rate)?;
        validate_tempo_mbpm(tempo_mbpm)?;
        validate_time_signature(beats_per_bar, beat_type)?;
        validate_ticks_per_beat(ticks_per_beat)?;

        let numerator = u128::from(frame)
            .checked_mul(u128::from(tempo_mbpm))
            .and_then(|v| v.checked_mul(u128::from(ticks_per_beat)))
            .ok_or(JackTransportError::ArithmeticOverflow)?;
        let denominator = MILLI_BPM_MINUTE_DENOM
            .checked_mul(u128::from(sample_rate))
            .ok_or(JackTransportError::ArithmeticOverflow)?;
        let total_ticks_u128 = numerator
            .checked_div(denominator)
            .ok_or(JackTransportError::ArithmeticOverflow)?;
        let total_ticks =
            u64::try_from(total_ticks_u128).map_err(|_| JackTransportError::ArithmeticOverflow)?;

        let tpb = u64::from(ticks_per_beat);
        let bpb = u64::from(beats_per_bar);
        let ticks_per_bar = tpb
            .checked_mul(bpb)
            .ok_or(JackTransportError::ArithmeticOverflow)?;

        let zero_bar = total_ticks / ticks_per_bar;
        let bar = u32::try_from(
            zero_bar
                .checked_add(1)
                .ok_or(JackTransportError::ArithmeticOverflow)?,
        )
        .map_err(|_| JackTransportError::ArithmeticOverflow)?;
        let tick_in_bar = total_ticks % ticks_per_bar;
        let zero_beat = tick_in_bar / tpb;
        let beat = u16::try_from(
            zero_beat
                .checked_add(1)
                .ok_or(JackTransportError::ArithmeticOverflow)?,
        )
        .map_err(|_| JackTransportError::ArithmeticOverflow)?;
        let tick =
            u32::try_from(tick_in_bar % tpb).map_err(|_| JackTransportError::ArithmeticOverflow)?;
        let bar_start_tick = zero_bar
            .checked_mul(ticks_per_bar)
            .ok_or(JackTransportError::ArithmeticOverflow)?;

        Ok(Self {
            bar,
            beat,
            tick,
            bar_start_tick,
            beats_per_bar,
            beat_type,
            ticks_per_beat,
            tempo_mbpm,
            frame,
            sample_rate,
            epoch,
            publisher_id,
        })
    }

    pub fn to_total_ticks(&self) -> Result<u64, JackTransportError> {
        let beat_ticks = u64::from(self.beat.saturating_sub(1))
            .checked_mul(u64::from(self.ticks_per_beat))
            .ok_or(JackTransportError::ArithmeticOverflow)?;
        self.bar_start_tick
            .checked_add(beat_ticks)
            .and_then(|v| v.checked_add(u64::from(self.tick)))
            .ok_or(JackTransportError::ArithmeticOverflow)
    }

    pub fn advance_frames(&self, frames: u64) -> Result<Self, JackTransportError> {
        let next_frame = self
            .frame
            .checked_add(frames)
            .ok_or(JackTransportError::ArithmeticOverflow)?;
        Self::compute_from_frame(
            next_frame,
            self.sample_rate,
            self.tempo_mbpm,
            self.beats_per_bar,
            self.beat_type,
            self.ticks_per_beat,
            self.epoch,
            self.publisher_id.clone(),
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BbtPublishReceipt {
    pub epoch: u64,
    pub frame: u64,
    pub publisher_id: String,
    pub bar: u32,
    pub beat: u16,
    pub tick: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimebaseMasterState {
    pub holder_id: String,
    pub epoch: u64,
    pub acquired_at_us: u64,
    pub priority: u32,
    pub last_publish_frame: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimebaseHandoffRecord {
    pub epoch_from: u64,
    pub epoch_to: u64,
    pub from_client: Option<String>,
    pub to_client: Option<String>,
    pub at_us: u64,
    pub reason: HandoffReason,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransportSnapshot {
    pub state: TransportState,
    pub current_frame: u64,
    pub cycle_index: u64,
    pub sample_rate: u32,
    pub buffer_size: u32,
    pub timebase_epoch: u64,
    pub master: Option<TimebaseMasterState>,
    pub latest_bbt: Option<BbtPosition>,
    pub registered_clients: usize,
    pub slow_sync_clients: usize,
    pub bypassed_clients: usize,
}

#[derive(Debug, Clone)]
pub struct JackTransportCoordinator {
    sample_rate: u32,
    buffer_size: u32,
    global_sync_timeout_us: u64,
    timeout_policy: TimeoutPolicy,
    transport_state: TransportState,
    current_frame: u64,
    cycle_index: u64,
    timebase_epoch: u64,
    clients: BTreeMap<String, SyncClientRecord>,
    master: Option<TimebaseMasterState>,
    latest_bbt: Option<BbtPosition>,
    handoff_history: Vec<TimebaseHandoffRecord>,
    audit_log_limit: usize,
    published_bbt_frames: BTreeSet<u64>,
}

impl JackTransportCoordinator {
    pub fn new(
        sample_rate: u32,
        buffer_size: u32,
        global_sync_timeout_us: u64,
        timeout_policy: TimeoutPolicy,
    ) -> Result<Self, JackTransportError> {
        validate_sample_rate(sample_rate)?;
        validate_buffer_size(buffer_size)?;
        validate_timeout_us(global_sync_timeout_us)?;
        Ok(Self {
            sample_rate,
            buffer_size,
            global_sync_timeout_us,
            timeout_policy,
            transport_state: TransportState::Stopped,
            current_frame: 0,
            cycle_index: 0,
            timebase_epoch: 0,
            clients: BTreeMap::new(),
            master: None,
            latest_bbt: None,
            handoff_history: Vec::new(),
            audit_log_limit: DEFAULT_AUDIT_LOG_LIMIT,
            published_bbt_frames: BTreeSet::new(),
        })
    }

    pub fn set_timeout_policy(&mut self, policy: TimeoutPolicy) {
        self.timeout_policy = policy;
    }

    pub fn register_client(&mut self, config: SyncClientConfig) -> Result<(), JackTransportError> {
        config.validate()?;
        if self.clients.contains_key(&config.client_id) {
            return Err(JackTransportError::ClientAlreadyRegistered(
                config.client_id,
            ));
        }
        let client_id = config.client_id.clone();
        let record = SyncClientRecord {
            config,
            state: ClientSyncState::Ready,
            sync_started_at_us: None,
            last_sync_duration_us: 0,
            consecutive_timeouts: 0,
            total_timeouts: 0,
            total_ready_acks: 0,
            is_bypassed: false,
        };
        self.clients.insert(client_id, record);
        Ok(())
    }

    pub fn unregister_client(
        &mut self,
        client_id: &str,
        now_us: u64,
    ) -> Result<bool, JackTransportError> {
        if self.clients.remove(client_id).is_none() {
            return Err(JackTransportError::ClientNotFound(client_id.to_owned()));
        }
        let was_master = self
            .master
            .as_ref()
            .is_some_and(|m| m.holder_id == client_id);
        if was_master {
            let epoch_from = self.timebase_epoch;
            self.timebase_epoch = self.timebase_epoch.saturating_add(1);
            self.master = None;
            self.record_handoff(TimebaseHandoffRecord {
                epoch_from,
                epoch_to: self.timebase_epoch,
                from_client: Some(client_id.to_owned()),
                to_client: None,
                at_us: now_us,
                reason: HandoffReason::MasterUnregistered,
            });
        }
        Ok(was_master)
    }

    pub fn request_locate_and_start(
        &mut self,
        target_frame: u64,
        now_us: u64,
    ) -> Result<TransportState, JackTransportError> {
        if self.clients.is_empty() {
            return Err(JackTransportError::EmptyClientSet);
        }
        self.current_frame = target_frame;
        self.published_bbt_frames.clear();
        self.latest_bbt = None;

        let mut has_slow_sync = false;
        for record in self.clients.values_mut() {
            if record.config.is_slow_sync && !record.is_bypassed {
                record.state = ClientSyncState::Syncing;
                record.sync_started_at_us = Some(now_us);
                has_slow_sync = true;
            } else if !record.is_bypassed {
                record.state = ClientSyncState::Ready;
                record.sync_started_at_us = None;
            }
        }

        self.transport_state = if has_slow_sync {
            TransportState::Starting
        } else {
            TransportState::Rolling
        };
        Ok(self.transport_state)
    }

    pub fn request_stop(&mut self, _now_us: u64) -> TransportState {
        self.transport_state = TransportState::Stopped;
        for record in self.clients.values_mut() {
            record.sync_started_at_us = None;
            if !record.is_bypassed {
                record.state = ClientSyncState::Ready;
            }
        }
        self.transport_state
    }

    pub fn acknowledge_client_ready(
        &mut self,
        client_id: &str,
        now_us: u64,
    ) -> Result<ClientSyncState, JackTransportError> {
        let record = self
            .clients
            .get_mut(client_id)
            .ok_or_else(|| JackTransportError::ClientNotFound(client_id.to_owned()))?;
        if let Some(started_at) = record.sync_started_at_us.take() {
            record.last_sync_duration_us = now_us.saturating_sub(started_at);
        }
        record.total_ready_acks = record.total_ready_acks.saturating_add(1);
        if !record.is_bypassed {
            record.consecutive_timeouts = 0;
            record.state = ClientSyncState::Ready;
        }
        Ok(record.state)
    }

    pub fn arbitrate_sync_cycle(
        &mut self,
        now_us: u64,
    ) -> Result<SyncArbitrationReport, JackTransportError> {
        self.cycle_index = self.cycle_index.saturating_add(1);
        let previous_state = self.transport_state;
        let mut pending_clients = Vec::new();
        let mut timed_out_clients = Vec::new();
        let mut newly_bypassed_clients = Vec::new();

        if self.transport_state == TransportState::Stopped {
            return Ok(SyncArbitrationReport {
                cycle_index: self.cycle_index,
                now_us,
                previous_state,
                next_state: TransportState::Stopped,
                action: SyncArbiterAction::StayStopped,
                pending_clients,
                timed_out_clients,
                newly_bypassed_clients,
            });
        }

        if self.transport_state == TransportState::Rolling
            || self.transport_state == TransportState::Looping
        {
            return Ok(SyncArbitrationReport {
                cycle_index: self.cycle_index,
                now_us,
                previous_state,
                next_state: self.transport_state,
                action: SyncArbiterAction::ContinueRolling,
                pending_clients,
                timed_out_clients,
                newly_bypassed_clients,
            });
        }

        let effective_limit = self.global_sync_timeout_us;
        for (id, record) in &mut self.clients {
            if !record.config.is_slow_sync || record.is_bypassed {
                continue;
            }
            if record.state == ClientSyncState::Syncing {
                let started_at = record.sync_started_at_us.unwrap_or(now_us);
                let elapsed = now_us.saturating_sub(started_at);
                let client_limit = record.config.timeout_us.min(effective_limit);
                if elapsed >= client_limit {
                    record.state = ClientSyncState::TimedOut;
                    record.last_sync_duration_us = elapsed;
                    record.total_timeouts = record.total_timeouts.saturating_add(1);
                    record.consecutive_timeouts = record.consecutive_timeouts.saturating_add(1);
                    timed_out_clients.push(id.clone());
                    if self.timeout_policy == TimeoutPolicy::DegradeBypassClient
                        && record.config.max_consecutive_timeouts > 0
                        && record.consecutive_timeouts >= record.config.max_consecutive_timeouts
                    {
                        record.is_bypassed = true;
                        record.state = ClientSyncState::Bypassed;
                        record.sync_started_at_us = None;
                        newly_bypassed_clients.push(id.clone());
                    }
                } else {
                    pending_clients.push(id.clone());
                }
            } else if record.state == ClientSyncState::TimedOut {
                timed_out_clients.push(id.clone());
            }
        }

        for bypassed_id in &newly_bypassed_clients {
            let is_master = self
                .master
                .as_ref()
                .is_some_and(|m| m.holder_id == *bypassed_id);
            if is_master {
                let epoch_from = self.timebase_epoch;
                self.timebase_epoch = self.timebase_epoch.saturating_add(1);
                self.master = None;
                self.record_handoff(TimebaseHandoffRecord {
                    epoch_from,
                    epoch_to: self.timebase_epoch,
                    from_client: Some(bypassed_id.clone()),
                    to_client: None,
                    at_us: now_us,
                    reason: HandoffReason::MasterBypassed,
                });
            }
        }

        let (next_state, action) = if !timed_out_clients.is_empty() {
            match self.timeout_policy {
                TimeoutPolicy::AbortStart => {
                    self.transport_state = TransportState::Stopped;
                    for record in self.clients.values_mut() {
                        record.sync_started_at_us = None;
                        if !record.is_bypassed {
                            record.state = ClientSyncState::Ready;
                        }
                    }
                    (TransportState::Stopped, SyncArbiterAction::AbortToStopped)
                }
                TimeoutPolicy::StartAnyway | TimeoutPolicy::DegradeBypassClient => {
                    self.transport_state = TransportState::Rolling;
                    for record in self.clients.values_mut() {
                        record.sync_started_at_us = None;
                    }
                    (
                        TransportState::Rolling,
                        SyncArbiterAction::ProceedWithTimeout,
                    )
                }
            }
        } else if pending_clients.is_empty() {
            self.transport_state = TransportState::Rolling;
            (TransportState::Rolling, SyncArbiterAction::StartRolling)
        } else {
            (TransportState::Starting, SyncArbiterAction::HoldStarting)
        };

        Ok(SyncArbitrationReport {
            cycle_index: self.cycle_index,
            now_us,
            previous_state,
            next_state,
            action,
            pending_clients,
            timed_out_clients,
            newly_bypassed_clients,
        })
    }

    pub fn advance_transport_cycle(&mut self, frames: u64) -> Result<u64, JackTransportError> {
        if self.transport_state == TransportState::Rolling
            || self.transport_state == TransportState::Looping
        {
            self.current_frame = self
                .current_frame
                .checked_add(frames)
                .ok_or(JackTransportError::ArithmeticOverflow)?;
        }
        Ok(self.current_frame)
    }

    pub fn claim_timebase_master(
        &mut self,
        client_id: &str,
        mode: TimebaseClaimMode,
        now_us: u64,
    ) -> Result<TimebaseMasterState, JackTransportError> {
        let record = self
            .clients
            .get(client_id)
            .ok_or_else(|| JackTransportError::ClientNotFound(client_id.to_owned()))?;
        let priority = record.config.priority;

        if let Some(current) = &self.master {
            if current.holder_id == client_id {
                return Ok(current.clone());
            }
            if mode == TimebaseClaimMode::Conditional {
                return Err(JackTransportError::TimebaseAlreadyHeld {
                    holder: current.holder_id.clone(),
                    requested: client_id.to_owned(),
                });
            }
            let epoch_from = self.timebase_epoch;
            let from_holder = current.holder_id.clone();
            self.timebase_epoch = self.timebase_epoch.saturating_add(1);
            let next_master = TimebaseMasterState {
                holder_id: client_id.to_owned(),
                epoch: self.timebase_epoch,
                acquired_at_us: now_us,
                priority,
                last_publish_frame: None,
            };
            self.master = Some(next_master.clone());
            self.record_handoff(TimebaseHandoffRecord {
                epoch_from,
                epoch_to: self.timebase_epoch,
                from_client: Some(from_holder),
                to_client: Some(client_id.to_owned()),
                at_us: now_us,
                reason: HandoffReason::PreemptiveTakeover,
            });
            return Ok(next_master);
        }

        let epoch_from = self.timebase_epoch;
        self.timebase_epoch = self.timebase_epoch.saturating_add(1);
        let next_master = TimebaseMasterState {
            holder_id: client_id.to_owned(),
            epoch: self.timebase_epoch,
            acquired_at_us: now_us,
            priority,
            last_publish_frame: None,
        };
        self.master = Some(next_master.clone());
        self.record_handoff(TimebaseHandoffRecord {
            epoch_from,
            epoch_to: self.timebase_epoch,
            from_client: None,
            to_client: Some(client_id.to_owned()),
            at_us: now_us,
            reason: HandoffReason::InitialClaim,
        });
        Ok(next_master)
    }

    pub fn handoff_timebase_master(
        &mut self,
        from_client: &str,
        to_client: &str,
        now_us: u64,
    ) -> Result<TimebaseMasterState, JackTransportError> {
        if from_client == to_client {
            return Err(JackTransportError::HandoffToSelf(from_client.to_owned()));
        }
        let current_holder = self.master.as_ref().map(|m| m.holder_id.clone());
        if current_holder.as_deref() != Some(from_client) {
            return Err(JackTransportError::NotTimebaseMaster {
                requested: from_client.to_owned(),
                holder: current_holder,
            });
        }
        let target_record = self
            .clients
            .get(to_client)
            .ok_or_else(|| JackTransportError::HandoffTargetNotRegistered(to_client.to_owned()))?;
        let target_priority = target_record.config.priority;

        let epoch_from = self.timebase_epoch;
        self.timebase_epoch = self.timebase_epoch.saturating_add(1);
        let next_master = TimebaseMasterState {
            holder_id: to_client.to_owned(),
            epoch: self.timebase_epoch,
            acquired_at_us: now_us,
            priority: target_priority,
            last_publish_frame: None,
        };
        self.master = Some(next_master.clone());
        self.record_handoff(TimebaseHandoffRecord {
            epoch_from,
            epoch_to: self.timebase_epoch,
            from_client: Some(from_client.to_owned()),
            to_client: Some(to_client.to_owned()),
            at_us: now_us,
            reason: HandoffReason::GracefulHandoff,
        });
        Ok(next_master)
    }

    pub fn release_timebase_master(
        &mut self,
        client_id: &str,
        now_us: u64,
    ) -> Result<(), JackTransportError> {
        let current_holder = self.master.as_ref().map(|m| m.holder_id.clone());
        if current_holder.as_deref() != Some(client_id) {
            return Err(JackTransportError::NotTimebaseMaster {
                requested: client_id.to_owned(),
                holder: current_holder,
            });
        }
        let epoch_from = self.timebase_epoch;
        self.timebase_epoch = self.timebase_epoch.saturating_add(1);
        self.master = None;
        self.record_handoff(TimebaseHandoffRecord {
            epoch_from,
            epoch_to: self.timebase_epoch,
            from_client: Some(client_id.to_owned()),
            to_client: None,
            at_us: now_us,
            reason: HandoffReason::MasterReleased,
        });
        Ok(())
    }

    pub fn publish_bbt(
        &mut self,
        client_id: &str,
        bbt: BbtPosition,
    ) -> Result<BbtPublishReceipt, JackTransportError> {
        let current_holder = self.master.as_ref().map(|m| m.holder_id.clone());
        let master = match &mut self.master {
            Some(m) if m.holder_id == client_id => m,
            _ => {
                return Err(JackTransportError::NotTimebaseMaster {
                    requested: client_id.to_owned(),
                    holder: current_holder,
                });
            }
        };
        if bbt.epoch != master.epoch {
            return Err(JackTransportError::TimebaseEpochMismatch {
                expected: master.epoch,
                actual: bbt.epoch,
            });
        }
        bbt.validate()?;
        if bbt.publisher_id != client_id {
            return Err(JackTransportError::NotTimebaseMaster {
                requested: bbt.publisher_id,
                holder: Some(master.holder_id.clone()),
            });
        }
        if let Some(last_frame) = master.last_publish_frame
            && bbt.frame < last_frame
        {
            return Err(JackTransportError::BbtFrameOutOfOrder {
                last_frame,
                actual_frame: bbt.frame,
            });
        }
        master.last_publish_frame = Some(bbt.frame);
        let receipt = BbtPublishReceipt {
            epoch: bbt.epoch,
            frame: bbt.frame,
            publisher_id: bbt.publisher_id.clone(),
            bar: bbt.bar,
            beat: bbt.beat,
            tick: bbt.tick,
        };
        self.published_bbt_frames.insert(bbt.frame);
        self.latest_bbt = Some(bbt);
        Ok(receipt)
    }

    pub fn client_record(&self, client_id: &str) -> Result<SyncClientRecord, JackTransportError> {
        self.clients
            .get(client_id)
            .cloned()
            .ok_or_else(|| JackTransportError::ClientNotFound(client_id.to_owned()))
    }

    pub fn active_sync_client_ids(&self) -> BTreeSet<String> {
        self.clients
            .iter()
            .filter(|(_, record)| record.config.is_slow_sync && !record.is_bypassed)
            .map(|(id, _)| id.clone())
            .collect()
    }

    pub fn handoff_history(&self) -> &[TimebaseHandoffRecord] {
        &self.handoff_history
    }

    pub fn snapshot(&self) -> TransportSnapshot {
        let slow_sync_clients = self
            .clients
            .values()
            .filter(|record| record.config.is_slow_sync)
            .count();
        let bypassed_clients = self
            .clients
            .values()
            .filter(|record| record.is_bypassed)
            .count();
        TransportSnapshot {
            state: self.transport_state,
            current_frame: self.current_frame,
            cycle_index: self.cycle_index,
            sample_rate: self.sample_rate,
            buffer_size: self.buffer_size,
            timebase_epoch: self.timebase_epoch,
            master: self.master.clone(),
            latest_bbt: self.latest_bbt.clone(),
            registered_clients: self.clients.len(),
            slow_sync_clients,
            bypassed_clients,
        }
    }

    fn record_handoff(&mut self, record: TimebaseHandoffRecord) {
        if self.handoff_history.len() >= self.audit_log_limit {
            self.handoff_history.remove(0);
        }
        self.handoff_history.push(record);
    }
}

fn validate_client_id(id: &str) -> Result<(), JackTransportError> {
    if id.is_empty() || id.trim() != id || id.chars().any(char::is_control) {
        return Err(JackTransportError::InvalidClientId);
    }
    Ok(())
}

fn validate_sample_rate(sample_rate: u32) -> Result<(), JackTransportError> {
    if !(DEFAULT_MIN_SAMPLE_RATE..=DEFAULT_MAX_SAMPLE_RATE).contains(&sample_rate) {
        return Err(JackTransportError::InvalidSampleRate(sample_rate));
    }
    Ok(())
}

fn validate_buffer_size(buffer_size: u32) -> Result<(), JackTransportError> {
    if !(DEFAULT_MIN_BUFFER_SIZE..=DEFAULT_MAX_BUFFER_SIZE).contains(&buffer_size) {
        return Err(JackTransportError::InvalidBufferSize(buffer_size));
    }
    Ok(())
}

fn validate_timeout_us(timeout_us: u64) -> Result<(), JackTransportError> {
    if !(DEFAULT_MIN_TIMEOUT_US..=DEFAULT_MAX_TIMEOUT_US).contains(&timeout_us) {
        return Err(JackTransportError::InvalidSyncTimeoutUs(timeout_us));
    }
    Ok(())
}

fn validate_tempo_mbpm(tempo_mbpm: u32) -> Result<(), JackTransportError> {
    if !(DEFAULT_MIN_TEMPO_MBPM..=DEFAULT_MAX_TEMPO_MBPM).contains(&tempo_mbpm) {
        return Err(JackTransportError::InvalidTempoMbpm(tempo_mbpm));
    }
    Ok(())
}

fn validate_time_signature(beats_per_bar: u16, beat_type: u16) -> Result<(), JackTransportError> {
    let valid_type = matches!(beat_type, 1 | 2 | 4 | 8 | 16 | 32 | 64);
    if beats_per_bar == 0 || beats_per_bar > 64 || !valid_type {
        return Err(JackTransportError::InvalidTimeSignature {
            beats_per_bar,
            beat_type,
        });
    }
    Ok(())
}

fn validate_ticks_per_beat(ticks_per_beat: u32) -> Result<(), JackTransportError> {
    if !(DEFAULT_MIN_TICKS_PER_BEAT..=DEFAULT_MAX_TICKS_PER_BEAT).contains(&ticks_per_beat) {
        return Err(JackTransportError::InvalidTicksPerBeat(ticks_per_beat));
    }
    Ok(())
}

#[cfg(test)]
mod tests;

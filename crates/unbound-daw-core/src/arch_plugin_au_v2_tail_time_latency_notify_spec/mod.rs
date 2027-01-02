use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_DEBOUNCE_WINDOW_MS: u64 = 25;
const DEFAULT_MAX_LATENCY_FRAMES: u64 = 480_000;
const DEFAULT_MAX_TAIL_FRAMES: u64 = 5_760_000;
const DEFAULT_MAX_PENDING_COALESCED: usize = 64;
const DEFAULT_MAX_ACK_TIMEOUT_MS: u64 = 500;
const NANOS_PER_SECOND: f64 = 1_000_000_000.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AuV2UnitId {
    pub instance_id: u64,
    pub slot_index: u32,
}

impl AuV2UnitId {
    pub fn new(instance_id: u64, slot_index: u32) -> Self {
        Self {
            instance_id,
            slot_index,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AuV2NotifyProperty {
    TailTime,
    Latency,
}

impl AuV2NotifyProperty {
    pub fn label(self) -> &'static str {
        match self {
            Self::TailTime => "尾音时长",
            Self::Latency => "处理延迟",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AuV2NotifyPhase {
    Idle,
    PendingDebounce,
    AwaitingHostAck,
    ApplyingPdc,
    SuspendedBypass,
    Faulted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AuV2ChangeReason {
    PluginPropertyCallback,
    SampleRateChanged,
    PresetLoaded,
    BypassToggled,
    ManualResync,
    HostReset,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AuV2TimingSnapshot {
    pub tail_time_ns: u64,
    pub latency_ns: u64,
    pub tail_frames: u64,
    pub latency_frames: u64,
    pub sample_rate_hz: u32,
    pub revision: u64,
}

impl AuV2TimingSnapshot {
    pub fn new(sample_rate_hz: u32) -> Result<Self, AuV2NotifyError> {
        if sample_rate_hz == 0 {
            return Err(AuV2NotifyError::InvalidSampleRate { sample_rate_hz });
        }
        Ok(Self {
            tail_time_ns: 0,
            latency_ns: 0,
            tail_frames: 0,
            latency_frames: 0,
            sample_rate_hz,
            revision: 0,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AuV2NotifyPolicy {
    pub debounce_window_ms: u64,
    pub max_latency_frames: u64,
    pub max_tail_frames: u64,
    pub max_pending_coalesced: usize,
    pub max_ack_timeout_ms: u64,
    pub auto_clamp_excess: bool,
}

impl Default for AuV2NotifyPolicy {
    fn default() -> Self {
        Self {
            debounce_window_ms: DEFAULT_DEBOUNCE_WINDOW_MS,
            max_latency_frames: DEFAULT_MAX_LATENCY_FRAMES,
            max_tail_frames: DEFAULT_MAX_TAIL_FRAMES,
            max_pending_coalesced: DEFAULT_MAX_PENDING_COALESCED,
            max_ack_timeout_ms: DEFAULT_MAX_ACK_TIMEOUT_MS,
            auto_clamp_excess: true,
        }
    }
}

impl AuV2NotifyPolicy {
    pub fn validate(&self) -> Result<(), AuV2NotifyError> {
        if self.max_latency_frames == 0 {
            return Err(AuV2NotifyError::InvalidPolicy {
                detail: "最大延迟帧数必须大于零".to_string(),
            });
        }
        if self.max_tail_frames == 0 {
            return Err(AuV2NotifyError::InvalidPolicy {
                detail: "最大尾音帧数必须大于零".to_string(),
            });
        }
        if self.max_pending_coalesced == 0 {
            return Err(AuV2NotifyError::InvalidPolicy {
                detail: "合并队列上限必须大于零".to_string(),
            });
        }
        if self.max_ack_timeout_ms == 0 {
            return Err(AuV2NotifyError::InvalidPolicy {
                detail: "宿主确认超时时间必须大于零".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AuV2PropertyEvent {
    pub property: AuV2NotifyProperty,
    pub seconds: f64,
    pub reason: AuV2ChangeReason,
    pub timestamp_ms: u64,
    pub sequence: u64,
    pub from_rt_thread: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AuV2QuantizedValue {
    pub frames: u64,
    pub nanos: u64,
    pub clamped: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AuV2NotifyCommand {
    ScheduleDebounceTimer {
        unit: AuV2UnitId,
        deadline_ms: u64,
    },
    QueryPluginProperty {
        unit: AuV2UnitId,
        property: AuV2NotifyProperty,
    },
    SubmitPdcRecompute {
        unit: AuV2UnitId,
        revision: u64,
        latency_frames: u64,
        deadline_ms: u64,
    },
    ExtendTailDrain {
        unit: AuV2UnitId,
        revision: u64,
        tail_frames: u64,
    },
    EmitUiBadge {
        unit: AuV2UnitId,
        property: AuV2NotifyProperty,
        clamped: bool,
        from_rt_thread: bool,
    },
    RaiseDiagnostic {
        unit: AuV2UnitId,
        message: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AuV2NotifyError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidDurationValue {
        property: AuV2NotifyProperty,
        detail: String,
    },
    LatencyLimitExceeded {
        frames: u64,
        limit: u64,
    },
    TailLimitExceeded {
        frames: u64,
        limit: u64,
    },
    InvalidTransition {
        from: AuV2NotifyPhase,
        event: String,
    },
    SequenceRegression {
        incoming: u64,
        last: u64,
    },
    TimestampRegression {
        incoming_ms: u64,
        last_ms: u64,
    },
    UnitNotRegistered {
        unit: AuV2UnitId,
    },
    UnitAlreadyRegistered {
        unit: AuV2UnitId,
    },
    InvalidPolicy {
        detail: String,
    },
    AckRevisionMismatch {
        expected: u64,
        actual: u64,
    },
}

impl fmt::Display for AuV2NotifyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "无效采样率：{sample_rate_hz} Hz")
            }
            Self::InvalidDurationValue { property, detail } => {
                write!(f, "{}时长数值非法：{detail}", property.label())
            }
            Self::LatencyLimitExceeded { frames, limit } => {
                write!(f, "延迟帧数超出上限：{frames} > {limit}")
            }
            Self::TailLimitExceeded { frames, limit } => {
                write!(f, "尾音帧数超出上限：{frames} > {limit}")
            }
            Self::InvalidTransition { from, event } => {
                write!(f, "非法状态转换：当前阶段 {from:?} 无法处理事件 {event}")
            }
            Self::SequenceRegression { incoming, last } => {
                write!(f, "事件序列号回退：{incoming} <= {last}")
            }
            Self::TimestampRegression {
                incoming_ms,
                last_ms,
            } => {
                write!(f, "事件时间戳倒退：{incoming_ms} ms < {last_ms} ms")
            }
            Self::UnitNotRegistered { unit } => {
                write!(
                    f,
                    "实例未注册：instance_id={}，slot_index={}",
                    unit.instance_id, unit.slot_index
                )
            }
            Self::UnitAlreadyRegistered { unit } => {
                write!(
                    f,
                    "实例已注册：instance_id={}，slot_index={}",
                    unit.instance_id, unit.slot_index
                )
            }
            Self::InvalidPolicy { detail } => {
                write!(f, "通知策略配置无效：{detail}")
            }
            Self::AckRevisionMismatch { expected, actual } => {
                write!(f, "宿主确认版本号不匹配：期望 {expected}，实际 {actual}")
            }
        }
    }
}

impl Error for AuV2NotifyError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PendingUpdate {
    frames: u64,
    nanos: u64,
    clamped: bool,
    from_rt_thread: bool,
    reason: AuV2ChangeReason,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuV2InstanceMetrics {
    pub unit: AuV2UnitId,
    pub phase: AuV2NotifyPhase,
    pub applied: AuV2TimingSnapshot,
    pub coalesced_count: u64,
    pub dropped_stale_count: u64,
    pub total_applied_count: u64,
    pub total_clamped_count: u64,
    pub total_timeouts: u64,
    pub bypassed: bool,
    pub pending_tail_frames: Option<u64>,
    pub pending_latency_frames: Option<u64>,
    pub awaiting_revision: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuV2CoordinatorReport {
    pub registered_count: usize,
    pub dirty_count: usize,
    pub faulted_count: usize,
    pub chain_latency_frames: u64,
    pub max_tail_frames: u64,
    pub instances: Vec<AuV2InstanceMetrics>,
}

pub fn sanitize_seconds_to_frames(
    property: AuV2NotifyProperty,
    seconds: f64,
    sample_rate_hz: u32,
    max_frames: u64,
    auto_clamp: bool,
) -> Result<AuV2QuantizedValue, AuV2NotifyError> {
    if sample_rate_hz == 0 {
        return Err(AuV2NotifyError::InvalidSampleRate { sample_rate_hz });
    }
    if seconds.is_nan() {
        return Err(AuV2NotifyError::InvalidDurationValue {
            property,
            detail: "数值为 NaN".to_string(),
        });
    }
    if seconds.is_infinite() {
        return Err(AuV2NotifyError::InvalidDurationValue {
            property,
            detail: "数值为无穷大".to_string(),
        });
    }
    if seconds < 0.0 {
        return Err(AuV2NotifyError::InvalidDurationValue {
            property,
            detail: "数值不能为负数".to_string(),
        });
    }

    let raw_frames = (seconds * sample_rate_hz as f64).ceil();
    let max_as_f64 = max_frames as f64;
    let (frames, clamped) = if raw_frames > max_as_f64 {
        if !auto_clamp {
            return match property {
                AuV2NotifyProperty::Latency => Err(AuV2NotifyError::LatencyLimitExceeded {
                    frames: u64::MAX,
                    limit: max_frames,
                }),
                AuV2NotifyProperty::TailTime => Err(AuV2NotifyError::TailLimitExceeded {
                    frames: u64::MAX,
                    limit: max_frames,
                }),
            };
        }
        (max_frames, true)
    } else {
        (raw_frames as u64, false)
    };

    let nanos = if clamped {
        let clamped_sec = frames as f64 / sample_rate_hz as f64;
        (clamped_sec * NANOS_PER_SECOND).round() as u64
    } else {
        let raw_ns = (seconds * NANOS_PER_SECOND).round();
        if raw_ns > u64::MAX as f64 {
            u64::MAX
        } else {
            raw_ns as u64
        }
    };

    Ok(AuV2QuantizedValue {
        frames,
        nanos,
        clamped,
    })
}

fn nanos_to_frames_clamped(
    property: AuV2NotifyProperty,
    nanos: u64,
    sample_rate_hz: u32,
    max_frames: u64,
    auto_clamp: bool,
) -> Result<AuV2QuantizedValue, AuV2NotifyError> {
    let seconds = nanos as f64 / NANOS_PER_SECOND;
    sanitize_seconds_to_frames(property, seconds, sample_rate_hz, max_frames, auto_clamp)
}

#[derive(Clone, Debug)]
pub struct AuV2InstanceNotifyState {
    unit: AuV2UnitId,
    policy: AuV2NotifyPolicy,
    phase: AuV2NotifyPhase,
    applied: AuV2TimingSnapshot,
    pending_tail: Option<PendingUpdate>,
    pending_latency: Option<PendingUpdate>,
    debounce_deadline_ms: Option<u64>,
    ack_deadline_ms: Option<u64>,
    awaiting_revision: Option<u64>,
    awaiting_tail_frames: Option<u64>,
    awaiting_latency_frames: Option<u64>,
    awaiting_tail_ns: Option<u64>,
    awaiting_latency_ns: Option<u64>,
    pending_coalesced_in_window: usize,
    last_sequence: u64,
    last_timestamp_ms: u64,
    coalesced_count: u64,
    dropped_stale_count: u64,
    total_applied_count: u64,
    total_clamped_count: u64,
    total_timeouts: u64,
    bypassed: bool,
}

impl AuV2InstanceNotifyState {
    pub fn new(
        unit: AuV2UnitId,
        sample_rate_hz: u32,
        policy: AuV2NotifyPolicy,
    ) -> Result<Self, AuV2NotifyError> {
        policy.validate()?;
        let applied = AuV2TimingSnapshot::new(sample_rate_hz)?;
        Ok(Self {
            unit,
            policy,
            phase: AuV2NotifyPhase::Idle,
            applied,
            pending_tail: None,
            pending_latency: None,
            debounce_deadline_ms: None,
            ack_deadline_ms: None,
            awaiting_revision: None,
            awaiting_tail_frames: None,
            awaiting_latency_frames: None,
            awaiting_tail_ns: None,
            awaiting_latency_ns: None,
            pending_coalesced_in_window: 0,
            last_sequence: 0,
            last_timestamp_ms: 0,
            coalesced_count: 0,
            dropped_stale_count: 0,
            total_applied_count: 0,
            total_clamped_count: 0,
            total_timeouts: 0,
            bypassed: false,
        })
    }

    pub fn unit(&self) -> AuV2UnitId {
        self.unit
    }

    pub fn phase(&self) -> AuV2NotifyPhase {
        self.phase
    }

    pub fn applied(&self) -> AuV2TimingSnapshot {
        self.applied
    }

    pub fn is_dirty(&self) -> bool {
        self.pending_tail.is_some()
            || self.pending_latency.is_some()
            || self.awaiting_revision.is_some()
    }

    pub fn metrics(&self) -> AuV2InstanceMetrics {
        AuV2InstanceMetrics {
            unit: self.unit,
            phase: self.phase,
            applied: self.applied,
            coalesced_count: self.coalesced_count,
            dropped_stale_count: self.dropped_stale_count,
            total_applied_count: self.total_applied_count,
            total_clamped_count: self.total_clamped_count,
            total_timeouts: self.total_timeouts,
            bypassed: self.bypassed,
            pending_tail_frames: self.pending_tail.map(|item| item.frames),
            pending_latency_frames: self.pending_latency.map(|item| item.frames),
            awaiting_revision: self.awaiting_revision,
        }
    }

    pub fn on_property_event(
        &mut self,
        event: AuV2PropertyEvent,
    ) -> Result<Vec<AuV2NotifyCommand>, AuV2NotifyError> {
        if event.timestamp_ms < self.last_timestamp_ms {
            return Err(AuV2NotifyError::TimestampRegression {
                incoming_ms: event.timestamp_ms,
                last_ms: self.last_timestamp_ms,
            });
        }
        if event.sequence <= self.last_sequence {
            self.dropped_stale_count = self.dropped_stale_count.saturating_add(1);
            return Err(AuV2NotifyError::SequenceRegression {
                incoming: event.sequence,
                last: self.last_sequence,
            });
        }

        let max_frames = match event.property {
            AuV2NotifyProperty::Latency => self.policy.max_latency_frames,
            AuV2NotifyProperty::TailTime => self.policy.max_tail_frames,
        };
        let quantized = sanitize_seconds_to_frames(
            event.property,
            event.seconds,
            self.applied.sample_rate_hz,
            max_frames,
            self.policy.auto_clamp_excess,
        )?;

        self.last_sequence = event.sequence;
        self.last_timestamp_ms = event.timestamp_ms;

        let mut commands = Vec::new();
        if quantized.clamped {
            self.total_clamped_count = self.total_clamped_count.saturating_add(1);
            commands.push(AuV2NotifyCommand::EmitUiBadge {
                unit: self.unit,
                property: event.property,
                clamped: true,
                from_rt_thread: event.from_rt_thread,
            });
        } else if event.from_rt_thread {
            commands.push(AuV2NotifyCommand::EmitUiBadge {
                unit: self.unit,
                property: event.property,
                clamped: false,
                from_rt_thread: true,
            });
        }

        if self.phase == AuV2NotifyPhase::Faulted {
            return Err(AuV2NotifyError::InvalidTransition {
                from: self.phase,
                event: format!("{}属性回调", event.property.label()),
            });
        }

        let unchanged_applied = match event.property {
            AuV2NotifyProperty::TailTime => {
                self.pending_tail.is_none()
                    && self.awaiting_tail_frames.is_none()
                    && quantized.frames == self.applied.tail_frames
            }
            AuV2NotifyProperty::Latency => {
                self.pending_latency.is_none()
                    && self.awaiting_latency_frames.is_none()
                    && quantized.frames == self.applied.latency_frames
            }
        };
        if unchanged_applied {
            return Ok(commands);
        }

        let update = PendingUpdate {
            frames: quantized.frames,
            nanos: quantized.nanos,
            clamped: quantized.clamped,
            from_rt_thread: event.from_rt_thread,
            reason: event.reason,
        };

        let replaced_existing = match event.property {
            AuV2NotifyProperty::TailTime => self.pending_tail.replace(update).is_some(),
            AuV2NotifyProperty::Latency => self.pending_latency.replace(update).is_some(),
        };
        if replaced_existing {
            self.coalesced_count = self.coalesced_count.saturating_add(1);
            self.pending_coalesced_in_window = self.pending_coalesced_in_window.saturating_add(1);
        }

        if self.phase == AuV2NotifyPhase::SuspendedBypass {
            return Ok(commands);
        }

        if self.phase == AuV2NotifyPhase::AwaitingHostAck {
            return Ok(commands);
        }

        let force_flush = self.policy.debounce_window_ms == 0
            || self.pending_coalesced_in_window >= self.policy.max_pending_coalesced;

        if force_flush {
            let flush_commands = self.begin_commit(event.timestamp_ms);
            commands.extend(flush_commands);
        } else {
            let deadline = event
                .timestamp_ms
                .saturating_add(self.policy.debounce_window_ms);
            self.phase = AuV2NotifyPhase::PendingDebounce;
            self.debounce_deadline_ms = Some(deadline);
            commands.push(AuV2NotifyCommand::ScheduleDebounceTimer {
                unit: self.unit,
                deadline_ms: deadline,
            });
        }

        Ok(commands)
    }

    pub fn on_tick(&mut self, now_ms: u64) -> Result<Vec<AuV2NotifyCommand>, AuV2NotifyError> {
        if now_ms < self.last_timestamp_ms {
            return Err(AuV2NotifyError::TimestampRegression {
                incoming_ms: now_ms,
                last_ms: self.last_timestamp_ms,
            });
        }
        self.last_timestamp_ms = now_ms;

        match self.phase {
            AuV2NotifyPhase::PendingDebounce => {
                if let Some(deadline) = self.debounce_deadline_ms {
                    if now_ms >= deadline {
                        return Ok(self.begin_commit(now_ms));
                    }
                }
                Ok(Vec::new())
            }
            AuV2NotifyPhase::AwaitingHostAck => {
                if let Some(deadline) = self.ack_deadline_ms {
                    if now_ms >= deadline {
                        self.total_timeouts = self.total_timeouts.saturating_add(1);
                        self.phase = AuV2NotifyPhase::Faulted;
                        self.ack_deadline_ms = None;
                        return Ok(vec![AuV2NotifyCommand::RaiseDiagnostic {
                            unit: self.unit,
                            message: "等待宿主确认尾音与延迟热更新超时".to_string(),
                        }]);
                    }
                }
                Ok(Vec::new())
            }
            AuV2NotifyPhase::Idle
            | AuV2NotifyPhase::ApplyingPdc
            | AuV2NotifyPhase::SuspendedBypass
            | AuV2NotifyPhase::Faulted => Ok(Vec::new()),
        }
    }

    pub fn on_host_ack(
        &mut self,
        revision: u64,
        now_ms: u64,
    ) -> Result<Vec<AuV2NotifyCommand>, AuV2NotifyError> {
        if now_ms < self.last_timestamp_ms {
            return Err(AuV2NotifyError::TimestampRegression {
                incoming_ms: now_ms,
                last_ms: self.last_timestamp_ms,
            });
        }
        if self.phase != AuV2NotifyPhase::AwaitingHostAck {
            return Err(AuV2NotifyError::InvalidTransition {
                from: self.phase,
                event: "宿主确认".to_string(),
            });
        }
        let expected = match self.awaiting_revision {
            Some(rev) => rev,
            None => {
                return Err(AuV2NotifyError::InvalidTransition {
                    from: self.phase,
                    event: "缺失待确认版本号".to_string(),
                });
            }
        };
        if revision != expected {
            return Err(AuV2NotifyError::AckRevisionMismatch {
                expected,
                actual: revision,
            });
        }

        self.last_timestamp_ms = now_ms;
        self.phase = AuV2NotifyPhase::ApplyingPdc;

        if let Some(tail_frames) = self.awaiting_tail_frames.take() {
            self.applied.tail_frames = tail_frames;
        }
        if let Some(tail_ns) = self.awaiting_tail_ns.take() {
            self.applied.tail_time_ns = tail_ns;
        }
        if let Some(latency_frames) = self.awaiting_latency_frames.take() {
            self.applied.latency_frames = latency_frames;
        }
        if let Some(latency_ns) = self.awaiting_latency_ns.take() {
            self.applied.latency_ns = latency_ns;
        }
        self.applied.revision = revision;
        self.awaiting_revision = None;
        self.ack_deadline_ms = None;
        self.total_applied_count = self.total_applied_count.saturating_add(1);

        let mut commands = Vec::new();
        if self.bypassed {
            self.phase = AuV2NotifyPhase::SuspendedBypass;
        } else if self.pending_tail.is_some() || self.pending_latency.is_some() {
            let deadline = now_ms.saturating_add(self.policy.debounce_window_ms);
            self.phase = AuV2NotifyPhase::PendingDebounce;
            self.debounce_deadline_ms = Some(deadline);
            commands.push(AuV2NotifyCommand::ScheduleDebounceTimer {
                unit: self.unit,
                deadline_ms: deadline,
            });
        } else {
            self.phase = AuV2NotifyPhase::Idle;
        }

        Ok(commands)
    }

    pub fn on_sample_rate_change(
        &mut self,
        new_sample_rate_hz: u32,
        now_ms: u64,
    ) -> Result<Vec<AuV2NotifyCommand>, AuV2NotifyError> {
        if new_sample_rate_hz == 0 {
            return Err(AuV2NotifyError::InvalidSampleRate {
                sample_rate_hz: new_sample_rate_hz,
            });
        }
        if now_ms < self.last_timestamp_ms {
            return Err(AuV2NotifyError::TimestampRegression {
                incoming_ms: now_ms,
                last_ms: self.last_timestamp_ms,
            });
        }
        self.last_timestamp_ms = now_ms;

        if new_sample_rate_hz == self.applied.sample_rate_hz {
            return Ok(Vec::new());
        }

        let tail_quantized = nanos_to_frames_clamped(
            AuV2NotifyProperty::TailTime,
            self.pending_tail
                .map(|item| item.nanos)
                .unwrap_or(self.applied.tail_time_ns),
            new_sample_rate_hz,
            self.policy.max_tail_frames,
            self.policy.auto_clamp_excess,
        )?;
        let latency_quantized = nanos_to_frames_clamped(
            AuV2NotifyProperty::Latency,
            self.pending_latency
                .map(|item| item.nanos)
                .unwrap_or(self.applied.latency_ns),
            new_sample_rate_hz,
            self.policy.max_latency_frames,
            self.policy.auto_clamp_excess,
        )?;

        self.applied.sample_rate_hz = new_sample_rate_hz;
        self.pending_tail = Some(PendingUpdate {
            frames: tail_quantized.frames,
            nanos: tail_quantized.nanos,
            clamped: tail_quantized.clamped,
            from_rt_thread: false,
            reason: AuV2ChangeReason::SampleRateChanged,
        });
        self.pending_latency = Some(PendingUpdate {
            frames: latency_quantized.frames,
            nanos: latency_quantized.nanos,
            clamped: latency_quantized.clamped,
            from_rt_thread: false,
            reason: AuV2ChangeReason::SampleRateChanged,
        });

        let mut commands = Vec::new();
        if tail_quantized.clamped {
            self.total_clamped_count = self.total_clamped_count.saturating_add(1);
            commands.push(AuV2NotifyCommand::EmitUiBadge {
                unit: self.unit,
                property: AuV2NotifyProperty::TailTime,
                clamped: true,
                from_rt_thread: false,
            });
        }
        if latency_quantized.clamped {
            self.total_clamped_count = self.total_clamped_count.saturating_add(1);
            commands.push(AuV2NotifyCommand::EmitUiBadge {
                unit: self.unit,
                property: AuV2NotifyProperty::Latency,
                clamped: true,
                from_rt_thread: false,
            });
        }

        if self.phase == AuV2NotifyPhase::Faulted || self.bypassed {
            return Ok(commands);
        }

        commands.extend(self.begin_commit(now_ms));
        Ok(commands)
    }

    pub fn on_bypass_changed(
        &mut self,
        bypassed: bool,
        now_ms: u64,
    ) -> Result<Vec<AuV2NotifyCommand>, AuV2NotifyError> {
        if now_ms < self.last_timestamp_ms {
            return Err(AuV2NotifyError::TimestampRegression {
                incoming_ms: now_ms,
                last_ms: self.last_timestamp_ms,
            });
        }
        self.last_timestamp_ms = now_ms;

        if self.bypassed == bypassed {
            return Ok(Vec::new());
        }
        self.bypassed = bypassed;

        if self.phase == AuV2NotifyPhase::Faulted {
            return Ok(Vec::new());
        }

        if bypassed {
            self.debounce_deadline_ms = None;
            if self.phase != AuV2NotifyPhase::AwaitingHostAck {
                self.phase = AuV2NotifyPhase::SuspendedBypass;
            }
            return Ok(Vec::new());
        }

        if self.phase == AuV2NotifyPhase::SuspendedBypass {
            if self.pending_tail.is_some() || self.pending_latency.is_some() {
                if self.policy.debounce_window_ms == 0 {
                    return Ok(self.begin_commit(now_ms));
                }
                let deadline = now_ms.saturating_add(self.policy.debounce_window_ms);
                self.phase = AuV2NotifyPhase::PendingDebounce;
                self.debounce_deadline_ms = Some(deadline);
                return Ok(vec![AuV2NotifyCommand::ScheduleDebounceTimer {
                    unit: self.unit,
                    deadline_ms: deadline,
                }]);
            }
            self.phase = AuV2NotifyPhase::Idle;
        }

        Ok(Vec::new())
    }

    pub fn on_fault_reset(
        &mut self,
        now_ms: u64,
    ) -> Result<Vec<AuV2NotifyCommand>, AuV2NotifyError> {
        if now_ms < self.last_timestamp_ms {
            return Err(AuV2NotifyError::TimestampRegression {
                incoming_ms: now_ms,
                last_ms: self.last_timestamp_ms,
            });
        }
        self.last_timestamp_ms = now_ms;
        self.debounce_deadline_ms = None;
        self.ack_deadline_ms = None;
        self.awaiting_revision = None;
        self.awaiting_tail_frames = None;
        self.awaiting_latency_frames = None;
        self.awaiting_tail_ns = None;
        self.awaiting_latency_ns = None;
        self.pending_tail = None;
        self.pending_latency = None;
        self.pending_coalesced_in_window = 0;
        self.phase = if self.bypassed {
            AuV2NotifyPhase::SuspendedBypass
        } else {
            AuV2NotifyPhase::Idle
        };

        Ok(vec![
            AuV2NotifyCommand::QueryPluginProperty {
                unit: self.unit,
                property: AuV2NotifyProperty::TailTime,
            },
            AuV2NotifyCommand::QueryPluginProperty {
                unit: self.unit,
                property: AuV2NotifyProperty::Latency,
            },
        ])
    }

    fn begin_commit(&mut self, now_ms: u64) -> Vec<AuV2NotifyCommand> {
        let next_revision = self
            .awaiting_revision
            .unwrap_or(self.applied.revision)
            .saturating_add(1);
        let ack_deadline = now_ms.saturating_add(self.policy.max_ack_timeout_ms);
        self.debounce_deadline_ms = None;
        self.pending_coalesced_in_window = 0;
        self.awaiting_revision = Some(next_revision);
        self.ack_deadline_ms = Some(ack_deadline);
        self.phase = AuV2NotifyPhase::AwaitingHostAck;

        let mut commands = Vec::new();
        if let Some(tail) = self.pending_tail.take() {
            self.awaiting_tail_frames = Some(tail.frames);
            self.awaiting_tail_ns = Some(tail.nanos);
            commands.push(AuV2NotifyCommand::ExtendTailDrain {
                unit: self.unit,
                revision: next_revision,
                tail_frames: tail.frames,
            });
        }
        if let Some(latency) = self.pending_latency.take() {
            self.awaiting_latency_frames = Some(latency.frames);
            self.awaiting_latency_ns = Some(latency.nanos);
            commands.push(AuV2NotifyCommand::SubmitPdcRecompute {
                unit: self.unit,
                revision: next_revision,
                latency_frames: latency.frames,
                deadline_ms: ack_deadline,
            });
        }
        commands
    }
}

#[derive(Clone, Debug)]
pub struct AuV2NotifyCoordinator {
    policy: AuV2NotifyPolicy,
    instances: BTreeMap<AuV2UnitId, AuV2InstanceNotifyState>,
    dirty_units: BTreeSet<AuV2UnitId>,
}

impl AuV2NotifyCoordinator {
    pub fn new(policy: AuV2NotifyPolicy) -> Result<Self, AuV2NotifyError> {
        policy.validate()?;
        Ok(Self {
            policy,
            instances: BTreeMap::new(),
            dirty_units: BTreeSet::new(),
        })
    }

    pub fn register_instance(
        &mut self,
        unit: AuV2UnitId,
        sample_rate_hz: u32,
    ) -> Result<(), AuV2NotifyError> {
        if self.instances.contains_key(&unit) {
            return Err(AuV2NotifyError::UnitAlreadyRegistered { unit });
        }
        let state = AuV2InstanceNotifyState::new(unit, sample_rate_hz, self.policy)?;
        self.instances.insert(unit, state);
        Ok(())
    }

    pub fn unregister_instance(&mut self, unit: AuV2UnitId) -> Result<(), AuV2NotifyError> {
        if self.instances.remove(&unit).is_none() {
            return Err(AuV2NotifyError::UnitNotRegistered { unit });
        }
        self.dirty_units.remove(&unit);
        Ok(())
    }

    pub fn dispatch_event(
        &mut self,
        unit: AuV2UnitId,
        event: AuV2PropertyEvent,
    ) -> Result<Vec<AuV2NotifyCommand>, AuV2NotifyError> {
        let state = self
            .instances
            .get_mut(&unit)
            .ok_or(AuV2NotifyError::UnitNotRegistered { unit })?;
        let commands = state.on_property_event(event)?;
        if state.is_dirty() {
            self.dirty_units.insert(unit);
        } else {
            self.dirty_units.remove(&unit);
        }
        Ok(commands)
    }

    pub fn tick_all(&mut self, now_ms: u64) -> Result<Vec<AuV2NotifyCommand>, AuV2NotifyError> {
        let mut commands = Vec::new();
        let active_units: Vec<AuV2UnitId> = self.dirty_units.iter().copied().collect();
        for unit in active_units {
            if let Some(state) = self.instances.get_mut(&unit) {
                let unit_commands = state.on_tick(now_ms)?;
                commands.extend(unit_commands);
                if !state.is_dirty() {
                    self.dirty_units.remove(&unit);
                }
            }
        }
        Ok(commands)
    }

    pub fn ack_instance(
        &mut self,
        unit: AuV2UnitId,
        revision: u64,
        now_ms: u64,
    ) -> Result<Vec<AuV2NotifyCommand>, AuV2NotifyError> {
        let state = self
            .instances
            .get_mut(&unit)
            .ok_or(AuV2NotifyError::UnitNotRegistered { unit })?;
        let commands = state.on_host_ack(revision, now_ms)?;
        if state.is_dirty() {
            self.dirty_units.insert(unit);
        } else {
            self.dirty_units.remove(&unit);
        }
        Ok(commands)
    }

    pub fn set_sample_rate_all(
        &mut self,
        new_sample_rate_hz: u32,
        now_ms: u64,
    ) -> Result<Vec<AuV2NotifyCommand>, AuV2NotifyError> {
        let mut commands = Vec::new();
        for (unit, state) in &mut self.instances {
            let unit_commands = state.on_sample_rate_change(new_sample_rate_hz, now_ms)?;
            commands.extend(unit_commands);
            if state.is_dirty() {
                self.dirty_units.insert(*unit);
            } else {
                self.dirty_units.remove(unit);
            }
        }
        Ok(commands)
    }

    pub fn set_bypass(
        &mut self,
        unit: AuV2UnitId,
        bypassed: bool,
        now_ms: u64,
    ) -> Result<Vec<AuV2NotifyCommand>, AuV2NotifyError> {
        let state = self
            .instances
            .get_mut(&unit)
            .ok_or(AuV2NotifyError::UnitNotRegistered { unit })?;
        let commands = state.on_bypass_changed(bypassed, now_ms)?;
        if state.is_dirty() {
            self.dirty_units.insert(unit);
        } else {
            self.dirty_units.remove(&unit);
        }
        Ok(commands)
    }

    pub fn reset_fault(
        &mut self,
        unit: AuV2UnitId,
        now_ms: u64,
    ) -> Result<Vec<AuV2NotifyCommand>, AuV2NotifyError> {
        let state = self
            .instances
            .get_mut(&unit)
            .ok_or(AuV2NotifyError::UnitNotRegistered { unit })?;
        let commands = state.on_fault_reset(now_ms)?;
        self.dirty_units.remove(&unit);
        Ok(commands)
    }

    pub fn aggregate_chain_latency_frames(&self) -> u64 {
        self.instances
            .values()
            .filter(|state| !state.bypassed)
            .fold(0u64, |acc, state| {
                acc.saturating_add(state.applied.latency_frames)
            })
    }

    pub fn aggregate_max_tail_frames(&self) -> u64 {
        self.instances
            .values()
            .filter(|state| !state.bypassed)
            .map(|state| state.applied.tail_frames)
            .max()
            .unwrap_or(0)
    }

    pub fn build_report(&self) -> AuV2CoordinatorReport {
        let mut faulted_count = 0usize;
        let mut instances = Vec::with_capacity(self.instances.len());
        for state in self.instances.values() {
            if state.phase == AuV2NotifyPhase::Faulted {
                faulted_count = faulted_count.saturating_add(1);
            }
            instances.push(state.metrics());
        }
        AuV2CoordinatorReport {
            registered_count: self.instances.len(),
            dirty_count: self.dirty_units.len(),
            faulted_count,
            chain_latency_frames: self.aggregate_chain_latency_frames(),
            max_tail_frames: self.aggregate_max_tail_frames(),
            instances,
        }
    }
}

#[cfg(test)]
mod tests;

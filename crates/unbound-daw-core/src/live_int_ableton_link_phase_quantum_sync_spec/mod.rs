use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[cfg(test)]
mod tests;

const MIN_TEMPO_BPM: f64 = 20.0;
const MAX_TEMPO_BPM: f64 = 999.0;
const MICROSECONDS_PER_MINUTE: f64 = 60_000_000.0;
const DEFAULT_MAX_DRIFT_PPM: f64 = 500.0;
const MIN_TOLERANCE_BEATS: f64 = 0.000_001;
const MAX_TOLERANCE_BEATS: f64 = 0.5;
const MAX_NAME_LEN: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PeerNodeId(u64);

impl PeerNodeId {
    pub fn new(raw: u64) -> Result<Self, LinkSyncError> {
        if raw == 0 {
            return Err(LinkSyncError::InvalidPeerId { raw });
        }
        Ok(Self(raw))
    }

    pub fn raw(self) -> u64 {
        self.0
    }
}

impl fmt::Display for PeerNodeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "node-{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SessionId(u64);

impl SessionId {
    pub fn new(raw: u64) -> Result<Self, LinkSyncError> {
        if raw == 0 {
            return Err(LinkSyncError::InvalidSessionId { raw });
        }
        Ok(Self(raw))
    }

    pub fn raw(self) -> u64 {
        self.0
    }
}

impl fmt::Display for SessionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "session-{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum QuantumBoundary {
    Three,
    Four,
    Six,
    Eight,
}

impl QuantumBoundary {
    pub fn from_beats(beats: u8) -> Result<Self, LinkSyncError> {
        match beats {
            3 => Ok(Self::Three),
            4 => Ok(Self::Four),
            6 => Ok(Self::Six),
            8 => Ok(Self::Eight),
            _ => Err(LinkSyncError::UnsupportedQuantum { beats }),
        }
    }

    pub fn beats(self) -> u8 {
        match self {
            Self::Three => 3,
            Self::Four => 4,
            Self::Six => 6,
            Self::Eight => 8,
        }
    }

    pub fn beats_f64(self) -> f64 {
        f64::from(self.beats())
    }

    pub fn supported_values() -> [u8; 4] {
        [3, 4, 6, 8]
    }
}

impl fmt::Display for QuantumBoundary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}拍", self.beats())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TempoBpm(f64);

impl TempoBpm {
    pub fn new(value: f64) -> Result<Self, LinkSyncError> {
        if !value.is_finite() || !(MIN_TEMPO_BPM..=MAX_TEMPO_BPM).contains(&value) {
            return Err(LinkSyncError::TempoOutOfRange { value });
        }
        Ok(Self(value))
    }

    pub fn value(self) -> f64 {
        self.0
    }

    pub fn micros_per_beat(self) -> f64 {
        MICROSECONDS_PER_MINUTE / self.0
    }

    pub fn beats_per_microsecond(self) -> f64 {
        self.0 / MICROSECONDS_PER_MINUTE
    }
}

impl fmt::Display for TempoBpm {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:.3} BPM", self.0)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum LinkSyncError {
    InvalidPeerId {
        raw: u64,
    },
    InvalidSessionId {
        raw: u64,
    },
    InvalidName {
        field: &'static str,
        detail: &'static str,
    },
    UnsupportedQuantum {
        beats: u8,
    },
    TempoOutOfRange {
        value: f64,
    },
    NonFiniteValue {
        field: &'static str,
    },
    InvalidConfig {
        reason: String,
    },
    InvalidClockSample {
        reason: String,
    },
    PeerNotFound {
        peer_id: PeerNodeId,
    },
    PeerCapacityExceeded {
        max_peers: usize,
    },
    SessionMismatch {
        local: SessionId,
        remote: SessionId,
    },
    TimeRegression {
        current_us: i64,
        requested_us: i64,
    },
    LaunchLeadTimeTooShort {
        lead_us: i64,
        minimum_us: i64,
    },
    ObserverCannotLead {
        peer_id: PeerNodeId,
    },
    TimelineRejected {
        reason: String,
    },
}

impl fmt::Display for LinkSyncError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPeerId { raw } => write!(f, "节点编号无效：{raw}，必须为正整数"),
            Self::InvalidSessionId { raw } => write!(f, "会话编号无效：{raw}，必须为正整数"),
            Self::InvalidName { field, detail } => write!(f, "字段 {field} 名称无效：{detail}"),
            Self::UnsupportedQuantum { beats } => {
                write!(f, "不支持的拍组边界：{beats}，仅允许 3、4、6、8 拍")
            }
            Self::TempoOutOfRange { value } => write!(
                f,
                "速度超出允许范围：{value}，必须在 20.0 至 999.0 BPM 之间"
            ),
            Self::NonFiniteValue { field } => write!(f, "字段 {field} 必须为有限浮点数"),
            Self::InvalidConfig { reason } => write!(f, "同步配置无效：{reason}"),
            Self::InvalidClockSample { reason } => write!(f, "时钟采样无效：{reason}"),
            Self::PeerNotFound { peer_id } => write!(f, "未找到目标节点：{peer_id}"),
            Self::PeerCapacityExceeded { max_peers } => {
                write!(f, "会话节点数量已达上限：{max_peers}")
            }
            Self::SessionMismatch { local, remote } => {
                write!(f, "会话编号不匹配：本地 {local}，远端 {remote}")
            }
            Self::TimeRegression {
                current_us,
                requested_us,
            } => write!(
                f,
                "宿主时钟发生回退：当前 {current_us} 微秒，请求 {requested_us} 微秒"
            ),
            Self::LaunchLeadTimeTooShort {
                lead_us,
                minimum_us,
            } => write!(
                f,
                "启动提前量不足：提供 {lead_us} 微秒，至少需要 {minimum_us} 微秒"
            ),
            Self::ObserverCannotLead { peer_id } => {
                write!(f, "观察者节点 {peer_id} 无权发起全局启停或速度仲裁")
            }
            Self::TimelineRejected { reason } => write!(f, "时间线合并被拒绝：{reason}"),
        }
    }
}

impl std::error::Error for LinkSyncError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PeerRole {
    Participant,
    Observer,
    ProtectedLeader,
}

impl PeerRole {
    pub fn can_broadcast_timeline(self) -> bool {
        !matches!(self, Self::Observer)
    }

    pub fn can_initiate_transport(self) -> bool {
        !matches!(self, Self::Observer)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PeerHealth {
    Healthy,
    Degraded,
    Holdover,
    TimedOut,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StartStopPolicy {
    LocalOnly,
    FollowSession,
    AllowPreempt,
    MasterProtected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PreemptionMode {
    RejectWhenPlaying,
    AlignNextQuantum,
    ImmediateSafeStop,
    LastWriterWins,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TransportState {
    Stopped,
    PreRoll,
    Playing,
    Stopping,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PhaseLockMode {
    FreeRunning,
    SoftPull,
    Locked,
    HardSnapPending,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClockFilterState {
    Warmup,
    Tracking,
    DriftCompensating,
    Holdover,
    Faulted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TimelineMergeDecision {
    KeepLocal,
    AdoptRemote,
    RebaseSameTempo,
    RejectedInvalid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StartStopDecision {
    Applied,
    ScheduledAtQuantum,
    IgnoredDisabled,
    IgnoredOlder,
    PreemptedLocal,
    RejectedProtected,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SessionTimeline {
    session_id: SessionId,
    tempo: TempoBpm,
    beat_origin: f64,
    host_origin_us: i64,
    revision: u64,
    origin_peer: PeerNodeId,
    quantum: QuantumBoundary,
}

impl SessionTimeline {
    pub fn new(
        session_id: SessionId,
        tempo: TempoBpm,
        beat_origin: f64,
        host_origin_us: i64,
        revision: u64,
        origin_peer: PeerNodeId,
        quantum: QuantumBoundary,
    ) -> Result<Self, LinkSyncError> {
        if !beat_origin.is_finite() {
            return Err(LinkSyncError::NonFiniteValue {
                field: "beat_origin",
            });
        }
        Ok(Self {
            session_id,
            tempo,
            beat_origin,
            host_origin_us,
            revision,
            origin_peer,
            quantum,
        })
    }

    pub fn session_id(&self) -> SessionId {
        self.session_id
    }
    pub fn tempo(&self) -> TempoBpm {
        self.tempo
    }
    pub fn beat_origin(&self) -> f64 {
        self.beat_origin
    }
    pub fn host_origin_us(&self) -> i64 {
        self.host_origin_us
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn origin_peer(&self) -> PeerNodeId {
        self.origin_peer
    }
    pub fn quantum(&self) -> QuantumBoundary {
        self.quantum
    }

    pub fn beat_at_time(&self, host_time_us: i64) -> f64 {
        let delta_us = (host_time_us as f64) - (self.host_origin_us as f64);
        self.beat_origin + delta_us * self.tempo.beats_per_microsecond()
    }

    pub fn time_at_beat(&self, target_beat: f64) -> Result<i64, LinkSyncError> {
        if !target_beat.is_finite() {
            return Err(LinkSyncError::NonFiniteValue {
                field: "target_beat",
            });
        }
        let delta_us = (target_beat - self.beat_origin) * self.tempo.micros_per_beat();
        if !delta_us.is_finite() {
            return Err(LinkSyncError::NonFiniteValue { field: "delta_us" });
        }
        let target_us = (self.host_origin_us as f64) + delta_us;
        if target_us < (i64::MIN as f64) || target_us > (i64::MAX as f64) {
            return Err(LinkSyncError::TimelineRejected {
                reason: "目标拍点对应的宿主时间超出可表示范围".to_string(),
            });
        }
        Ok(target_us.round() as i64)
    }

    pub fn phase_at_time(&self, host_time_us: i64) -> f64 {
        normalize_phase(self.beat_at_time(host_time_us), self.quantum.beats_f64())
    }

    pub fn next_quantum_beat(&self, host_time_us: i64, include_exact: bool) -> f64 {
        let q = self.quantum.beats_f64();
        let current_beat = self.beat_at_time(host_time_us);
        let rounded = (current_beat / q).floor();
        let phase = current_beat - rounded * q;
        if include_exact && phase.abs() <= MIN_TOLERANCE_BEATS {
            return rounded * q;
        }
        (rounded + 1.0) * q
    }

    pub fn next_quantum_time_us(
        &self,
        host_time_us: i64,
        include_exact: bool,
    ) -> Result<i64, LinkSyncError> {
        self.time_at_beat(self.next_quantum_beat(host_time_us, include_exact))
    }

    pub fn rebase_tempo(
        &self,
        new_tempo: TempoBpm,
        at_host_time_us: i64,
        actor: PeerNodeId,
    ) -> Self {
        Self {
            session_id: self.session_id,
            tempo: new_tempo,
            beat_origin: self.beat_at_time(at_host_time_us),
            host_origin_us: at_host_time_us,
            revision: self.revision.saturating_add(1),
            origin_peer: actor,
            quantum: self.quantum,
        }
    }

    pub fn rebase_quantum(
        &self,
        new_quantum: QuantumBoundary,
        at_host_time_us: i64,
        actor: PeerNodeId,
    ) -> Self {
        Self {
            session_id: self.session_id,
            tempo: self.tempo,
            beat_origin: self.beat_at_time(at_host_time_us),
            host_origin_us: at_host_time_us,
            revision: self.revision.saturating_add(1),
            origin_peer: actor,
            quantum: new_quantum,
        }
    }

    pub fn shift_origin_by_offset(&self, offset_us: i64) -> Self {
        Self {
            host_origin_us: self.host_origin_us.saturating_sub(offset_us),
            ..self.clone()
        }
    }
}

pub fn normalize_phase(beat: f64, quantum_beats: f64) -> f64 {
    if !beat.is_finite() || !quantum_beats.is_finite() || quantum_beats <= 0.0 {
        return 0.0;
    }
    let rem = beat.rem_euclid(quantum_beats);
    if (rem - quantum_beats).abs() <= 1e-12 {
        0.0
    } else {
        rem
    }
}

pub fn signed_phase_error(local_phase: f64, target_phase: f64, quantum_beats: f64) -> f64 {
    if quantum_beats <= 0.0 || !quantum_beats.is_finite() {
        return 0.0;
    }
    let half = quantum_beats * 0.5;
    let wrapped = (target_phase - local_phase + half).rem_euclid(quantum_beats) - half;
    if wrapped <= -half {
        wrapped + quantum_beats
    } else {
        wrapped
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TimelineMergeOutcome {
    pub decision: TimelineMergeDecision,
    pub adopted_timeline: SessionTimeline,
    pub tempo_delta_bpm: f64,
    pub phase_error_beats: f64,
    pub reason: String,
}

pub fn arbitrate_timeline_merge(
    local: &SessionTimeline,
    remote: &SessionTimeline,
    at_host_time_us: i64,
    max_allowed_origin_skew_us: i64,
    same_tempo_epsilon_bpm: f64,
) -> Result<TimelineMergeOutcome, LinkSyncError> {
    if local.session_id != remote.session_id {
        return Err(LinkSyncError::SessionMismatch {
            local: local.session_id,
            remote: remote.session_id,
        });
    }
    if max_allowed_origin_skew_us <= 0 {
        return Err(LinkSyncError::InvalidConfig {
            reason: "允许的最大时间线原点偏移必须大于零".to_string(),
        });
    }
    if !same_tempo_epsilon_bpm.is_finite() || same_tempo_epsilon_bpm < 0.0 {
        return Err(LinkSyncError::InvalidConfig {
            reason: "同速判定阈值必须为非负有限值".to_string(),
        });
    }

    if remote.host_origin_us.saturating_sub(at_host_time_us).abs() > max_allowed_origin_skew_us {
        return Ok(TimelineMergeOutcome {
            decision: TimelineMergeDecision::RejectedInvalid,
            adopted_timeline: local.clone(),
            tempo_delta_bpm: 0.0,
            phase_error_beats: 0.0,
            reason: "远端时间线原点偏离当前宿主时钟过大".to_string(),
        });
    }

    let local_beat = local.beat_at_time(at_host_time_us);
    let remote_beat = remote.beat_at_time(at_host_time_us);
    let q = remote.quantum.beats_f64();
    let phase_err = signed_phase_error(
        normalize_phase(local_beat, q),
        normalize_phase(remote_beat, q),
        q,
    );
    let tempo_delta = remote.tempo.value() - local.tempo.value();
    let remote_wins = (remote.revision, remote.host_origin_us, remote.origin_peer)
        > (local.revision, local.host_origin_us, local.origin_peer);

    if !remote_wins {
        return Ok(TimelineMergeOutcome {
            decision: TimelineMergeDecision::KeepLocal,
            adopted_timeline: local.clone(),
            tempo_delta_bpm: tempo_delta,
            phase_error_beats: phase_err,
            reason: "本地时间线修订号或仲裁优先级更高".to_string(),
        });
    }

    let same_tempo = tempo_delta.abs() <= same_tempo_epsilon_bpm && local.quantum == remote.quantum;
    let adopted = SessionTimeline::new(
        remote.session_id,
        if same_tempo {
            local.tempo
        } else {
            remote.tempo
        },
        remote_beat,
        at_host_time_us,
        remote.revision,
        remote.origin_peer,
        remote.quantum,
    )?;

    Ok(TimelineMergeOutcome {
        decision: if same_tempo {
            TimelineMergeDecision::RebaseSameTempo
        } else {
            TimelineMergeDecision::AdoptRemote
        },
        adopted_timeline: adopted,
        tempo_delta_bpm: tempo_delta,
        phase_error_beats: phase_err,
        reason: if same_tempo {
            "速度一致，仅执行节拍相位重对齐"
        } else {
            "采纳修订号更高的远端会话时间线"
        }
        .to_string(),
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct PhaseLockConfig {
    pub tolerance_beats: f64,
    pub max_phase_pull_beats_per_tick: f64,
    pub hard_snap_threshold_beats: f64,
    pub allow_backward_nudge: bool,
    pub min_launch_lead_us: i64,
    pub launch_quantize_boundary: QuantumBoundary,
}

impl Default for PhaseLockConfig {
    fn default() -> Self {
        Self {
            tolerance_beats: 0.005,
            max_phase_pull_beats_per_tick: 0.08,
            hard_snap_threshold_beats: 0.75,
            allow_backward_nudge: true,
            min_launch_lead_us: 15_000,
            launch_quantize_boundary: QuantumBoundary::Four,
        }
    }
}

impl PhaseLockConfig {
    pub fn validate(&self) -> Result<(), LinkSyncError> {
        if !self.tolerance_beats.is_finite()
            || !(MIN_TOLERANCE_BEATS..=MAX_TOLERANCE_BEATS).contains(&self.tolerance_beats)
        {
            return Err(LinkSyncError::InvalidConfig {
                reason: "锁相容差必须在 0.000001 至 0.5 拍之间".to_string(),
            });
        }
        if !self.max_phase_pull_beats_per_tick.is_finite()
            || self.max_phase_pull_beats_per_tick <= 0.0
            || self.max_phase_pull_beats_per_tick > 1.0
        {
            return Err(LinkSyncError::InvalidConfig {
                reason: "单周期最大相位牵引量必须在 (0.0, 1.0] 拍之间".to_string(),
            });
        }
        if !self.hard_snap_threshold_beats.is_finite()
            || self.hard_snap_threshold_beats <= self.tolerance_beats
        {
            return Err(LinkSyncError::InvalidConfig {
                reason: "硬吸附阈值必须大于锁相容差".to_string(),
            });
        }
        if self.min_launch_lead_us < 0 {
            return Err(LinkSyncError::InvalidConfig {
                reason: "最小启动提前量不能为负数".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PhaseState {
    pub beat: f64,
    pub phase_beats: f64,
    pub bar_index: i64,
    pub beat_in_quantum: i64,
    pub distance_to_next_boundary: f64,
    pub locked_within_tolerance: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PhaseLockReport {
    pub mode: PhaseLockMode,
    pub local_phase_beats: f64,
    pub target_phase_beats: f64,
    pub phase_error_beats: f64,
    pub applied_correction_beats: f64,
    pub next_boundary_time_us: i64,
    pub state: PhaseState,
}

#[derive(Debug, Clone, PartialEq)]
pub struct QuantizedLaunchPlan {
    pub quantum: QuantumBoundary,
    pub request_time_us: i64,
    pub target_time_us: i64,
    pub target_beat: f64,
    pub wait_us: i64,
    pub wait_beats: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PhaseLockController {
    config: PhaseLockConfig,
    mode: PhaseLockMode,
    cumulative_correction_beats: f64,
    lock_streak_ticks: u64,
    hard_snap_count: u64,
}

impl PhaseLockController {
    pub fn new(config: PhaseLockConfig) -> Result<Self, LinkSyncError> {
        config.validate()?;
        Ok(Self {
            config,
            mode: PhaseLockMode::FreeRunning,
            cumulative_correction_beats: 0.0,
            lock_streak_ticks: 0,
            hard_snap_count: 0,
        })
    }

    pub fn mode(&self) -> PhaseLockMode {
        self.mode
    }
    pub fn cumulative_correction_beats(&self) -> f64 {
        self.cumulative_correction_beats
    }
    pub fn lock_streak_ticks(&self) -> u64 {
        self.lock_streak_ticks
    }
    pub fn hard_snap_count(&self) -> u64 {
        self.hard_snap_count
    }

    pub fn evaluate_phase_state(
        &self,
        timeline: &SessionTimeline,
        host_time_us: i64,
        target_phase_beats: f64,
    ) -> PhaseState {
        let q = timeline.quantum().beats_f64();
        let beat = timeline.beat_at_time(host_time_us);
        let phase = normalize_phase(beat, q);
        let distance_to_next_boundary = if phase.abs() <= MIN_TOLERANCE_BEATS {
            0.0
        } else {
            (q - phase).max(0.0)
        };
        let err = signed_phase_error(phase, normalize_phase(target_phase_beats, q), q);
        PhaseState {
            beat,
            phase_beats: phase,
            bar_index: (beat / q).floor() as i64,
            beat_in_quantum: phase.floor() as i64,
            distance_to_next_boundary,
            locked_within_tolerance: err.abs() <= self.config.tolerance_beats,
        }
    }

    pub fn step_lock(
        &mut self,
        local: &SessionTimeline,
        target: &SessionTimeline,
        host_time_us: i64,
    ) -> Result<PhaseLockReport, LinkSyncError> {
        let q = target.quantum().beats_f64();
        let local_phase = normalize_phase(local.beat_at_time(host_time_us), q);
        let target_phase = normalize_phase(target.beat_at_time(host_time_us), q);
        let err = signed_phase_error(local_phase, target_phase, q);
        let abs_err = err.abs();

        let (mode, correction) = if abs_err <= self.config.tolerance_beats {
            self.lock_streak_ticks = self.lock_streak_ticks.saturating_add(1);
            (PhaseLockMode::Locked, err)
        } else if abs_err >= self.config.hard_snap_threshold_beats {
            self.lock_streak_ticks = 0;
            self.hard_snap_count = self.hard_snap_count.saturating_add(1);
            let snapped = if !self.config.allow_backward_nudge && err < 0.0 {
                err + q
            } else {
                err
            };
            (PhaseLockMode::HardSnapPending, snapped)
        } else {
            self.lock_streak_ticks = 0;
            let pull = if !self.config.allow_backward_nudge && err < 0.0 {
                self.config.max_phase_pull_beats_per_tick
            } else {
                err.clamp(
                    -self.config.max_phase_pull_beats_per_tick,
                    self.config.max_phase_pull_beats_per_tick,
                )
            };
            (PhaseLockMode::SoftPull, pull)
        };

        self.mode = mode;
        self.cumulative_correction_beats += correction;
        let next_boundary_time_us = target.next_quantum_time_us(host_time_us, false)?;
        let state = self.evaluate_phase_state(target, host_time_us, target_phase);
        Ok(PhaseLockReport {
            mode,
            local_phase_beats: local_phase,
            target_phase_beats: target_phase,
            phase_error_beats: err,
            applied_correction_beats: correction,
            next_boundary_time_us,
            state,
        })
    }

    pub fn plan_quantized_launch(
        &self,
        timeline: &SessionTimeline,
        request_time_us: i64,
        requested_lead_us: i64,
        quantum_override: Option<QuantumBoundary>,
    ) -> Result<QuantizedLaunchPlan, LinkSyncError> {
        if requested_lead_us < self.config.min_launch_lead_us {
            return Err(LinkSyncError::LaunchLeadTimeTooShort {
                lead_us: requested_lead_us,
                minimum_us: self.config.min_launch_lead_us,
            });
        }
        let quantum = quantum_override.unwrap_or(self.config.launch_quantize_boundary);
        let earliest_time_us = request_time_us.saturating_add(requested_lead_us);
        let aligned = SessionTimeline::new(
            timeline.session_id(),
            timeline.tempo(),
            timeline.beat_at_time(earliest_time_us),
            earliest_time_us,
            timeline.revision(),
            timeline.origin_peer(),
            quantum,
        )?;
        let target_beat = aligned.next_quantum_beat(earliest_time_us, true);
        let target_time_us = aligned.time_at_beat(target_beat)?;
        let wait_us = target_time_us.saturating_sub(request_time_us);
        Ok(QuantizedLaunchPlan {
            quantum,
            request_time_us,
            target_time_us,
            target_beat,
            wait_us,
            wait_beats: wait_us as f64 * timeline.tempo().beats_per_microsecond(),
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StartStopEpoch {
    pub is_playing: bool,
    pub change_time_us: i64,
    pub sequence: u64,
    pub initiator: PeerNodeId,
    pub start_beat: f64,
}

impl StartStopEpoch {
    pub fn new(
        is_playing: bool,
        change_time_us: i64,
        sequence: u64,
        initiator: PeerNodeId,
        start_beat: f64,
    ) -> Result<Self, LinkSyncError> {
        if !start_beat.is_finite() {
            return Err(LinkSyncError::NonFiniteValue {
                field: "start_beat",
            });
        }
        Ok(Self {
            is_playing,
            change_time_us,
            sequence,
            initiator,
            start_beat,
        })
    }

    pub fn beats_epoch(&self, other: &Self) -> bool {
        (self.sequence, self.change_time_us, self.initiator)
            > (other.sequence, other.change_time_us, other.initiator)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PendingTransportAction {
    pub target_playing: bool,
    pub target_time_us: i64,
    pub target_beat: f64,
    pub epoch: StartStopEpoch,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StartStopOutcome {
    pub decision: StartStopDecision,
    pub transport_state: TransportState,
    pub scheduled_action: Option<PendingTransportAction>,
    pub active_epoch: StartStopEpoch,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StartStopArbiter {
    policy: StartStopPolicy,
    preemption_mode: PreemptionMode,
    transport_state: TransportState,
    active_epoch: StartStopEpoch,
    pending_action: Option<PendingTransportAction>,
    preemption_count: u64,
}

impl StartStopArbiter {
    pub fn new(
        policy: StartStopPolicy,
        preemption_mode: PreemptionMode,
        local_peer: PeerNodeId,
        initial_time_us: i64,
    ) -> Self {
        Self {
            policy,
            preemption_mode,
            transport_state: TransportState::Stopped,
            active_epoch: StartStopEpoch {
                is_playing: false,
                change_time_us: initial_time_us,
                sequence: 0,
                initiator: local_peer,
                start_beat: 0.0,
            },
            pending_action: None,
            preemption_count: 0,
        }
    }

    pub fn policy(&self) -> StartStopPolicy {
        self.policy
    }
    pub fn set_policy(&mut self, policy: StartStopPolicy) {
        self.policy = policy;
    }
    pub fn transport_state(&self) -> TransportState {
        self.transport_state
    }
    pub fn active_epoch(&self) -> &StartStopEpoch {
        &self.active_epoch
    }
    pub fn preemption_count(&self) -> u64 {
        self.preemption_count
    }

    pub fn request_local(
        &mut self,
        is_playing: bool,
        timeline: &SessionTimeline,
        host_time_us: i64,
        initiator: PeerNodeId,
        align_to_quantum: bool,
    ) -> Result<StartStopOutcome, LinkSyncError> {
        let next_seq = self.active_epoch.sequence.saturating_add(1);
        let epoch = StartStopEpoch::new(
            is_playing,
            host_time_us,
            next_seq,
            initiator,
            timeline.beat_at_time(host_time_us),
        )?;

        if align_to_quantum && is_playing {
            let target_beat = timeline.next_quantum_beat(host_time_us, false);
            let target_time_us = timeline.time_at_beat(target_beat)?;
            let action = PendingTransportAction {
                target_playing: true,
                target_time_us,
                target_beat,
                epoch: epoch.clone(),
            };
            self.active_epoch = epoch;
            self.transport_state = TransportState::PreRoll;
            self.pending_action = Some(action.clone());
            return Ok(StartStopOutcome {
                decision: StartStopDecision::ScheduledAtQuantum,
                transport_state: self.transport_state,
                scheduled_action: Some(action),
                active_epoch: self.active_epoch.clone(),
                reason: "本地启动请求已对齐至下一拍组边界".to_string(),
            });
        }

        self.active_epoch = epoch;
        self.pending_action = None;
        self.transport_state = if is_playing {
            TransportState::Playing
        } else {
            TransportState::Stopped
        };
        Ok(StartStopOutcome {
            decision: StartStopDecision::Applied,
            transport_state: self.transport_state,
            scheduled_action: None,
            active_epoch: self.active_epoch.clone(),
            reason: if is_playing {
                "本地立即启动播放"
            } else {
                "本地立即停止播放"
            }
            .to_string(),
        })
    }

    pub fn ingest_remote(
        &mut self,
        remote_epoch: &StartStopEpoch,
        timeline: &SessionTimeline,
        host_time_us: i64,
    ) -> Result<StartStopOutcome, LinkSyncError> {
        if self.policy == StartStopPolicy::LocalOnly {
            return Ok(self.unchanged(
                StartStopDecision::IgnoredDisabled,
                "当前启停策略为仅本地，已忽略远端指令",
            ));
        }
        if self.policy == StartStopPolicy::MasterProtected {
            return Ok(self.unchanged(
                StartStopDecision::RejectedProtected,
                "当前启停策略处于主控保护状态，拒绝远端抢占",
            ));
        }
        if !remote_epoch.beats_epoch(&self.active_epoch) {
            return Ok(self.unchanged(
                StartStopDecision::IgnoredOlder,
                "远端启停纪元早于或等于当前纪元",
            ));
        }

        let is_playing = matches!(
            self.transport_state,
            TransportState::Playing | TransportState::PreRoll
        );
        if is_playing
            && !remote_epoch.is_playing
            && self.preemption_mode == PreemptionMode::RejectWhenPlaying
            && self.policy != StartStopPolicy::AllowPreempt
        {
            return Ok(self.unchanged(
                StartStopDecision::RejectedProtected,
                "播放中拒绝被远端停止指令打断",
            ));
        }
        if is_playing {
            self.preemption_count = self.preemption_count.saturating_add(1);
        }

        if self.preemption_mode == PreemptionMode::AlignNextQuantum {
            let target_beat = timeline.next_quantum_beat(host_time_us, false);
            let target_time_us = timeline.time_at_beat(target_beat)?;
            let action = PendingTransportAction {
                target_playing: remote_epoch.is_playing,
                target_time_us,
                target_beat,
                epoch: remote_epoch.clone(),
            };
            self.active_epoch = remote_epoch.clone();
            self.transport_state = if remote_epoch.is_playing {
                TransportState::PreRoll
            } else {
                TransportState::Stopping
            };
            self.pending_action = Some(action.clone());
            return Ok(StartStopOutcome {
                decision: StartStopDecision::ScheduledAtQuantum,
                transport_state: self.transport_state,
                scheduled_action: Some(action),
                active_epoch: self.active_epoch.clone(),
                reason: "远端启停已排队等待下一拍组边界执行".to_string(),
            });
        }

        let decision = if is_playing && remote_epoch.is_playing != self.active_epoch.is_playing {
            StartStopDecision::PreemptedLocal
        } else {
            StartStopDecision::Applied
        };
        self.active_epoch = remote_epoch.clone();
        self.pending_action = None;
        self.transport_state = if remote_epoch.is_playing {
            TransportState::Playing
        } else {
            TransportState::Stopped
        };
        Ok(self.unchanged(decision, "已应用远端启停状态切换"))
    }

    pub fn advance_to(&mut self, host_time_us: i64) -> Option<PendingTransportAction> {
        let should_fire = self
            .pending_action
            .as_ref()
            .is_some_and(|a| host_time_us >= a.target_time_us);
        if !should_fire {
            return None;
        }
        let fired = self.pending_action.take();
        if let Some(ref action) = fired {
            self.transport_state = if action.target_playing {
                TransportState::Playing
            } else {
                TransportState::Stopped
            };
        }
        fired
    }

    fn unchanged(&self, decision: StartStopDecision, reason: &str) -> StartStopOutcome {
        StartStopOutcome {
            decision,
            transport_state: self.transport_state,
            scheduled_action: None,
            active_epoch: self.active_epoch.clone(),
            reason: reason.to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClockSample {
    pub peer_id: PeerNodeId,
    pub local_tx_us: i64,
    pub remote_rx_us: i64,
    pub remote_tx_us: i64,
    pub local_rx_us: i64,
}

impl ClockSample {
    pub fn round_trip_us(&self) -> Result<i64, LinkSyncError> {
        if self.local_rx_us < self.local_tx_us {
            return Err(LinkSyncError::InvalidClockSample {
                reason: "本地接收时间早于本地发送时间".to_string(),
            });
        }
        if self.remote_tx_us < self.remote_rx_us {
            return Err(LinkSyncError::InvalidClockSample {
                reason: "远端发送时间早于远端接收时间".to_string(),
            });
        }
        let local_span = self.local_rx_us.saturating_sub(self.local_tx_us);
        let remote_span = self.remote_tx_us.saturating_sub(self.remote_rx_us);
        if remote_span > local_span {
            return Err(LinkSyncError::InvalidClockSample {
                reason: "远端停留时间大于本地往返跨度".to_string(),
            });
        }
        Ok(local_span.saturating_sub(remote_span))
    }

    pub fn offset_us(&self) -> Result<f64, LinkSyncError> {
        let _ = self.round_trip_us()?;
        let t1 = self.remote_rx_us.saturating_sub(self.local_tx_us) as f64;
        let t2 = self.remote_tx_us.saturating_sub(self.local_rx_us) as f64;
        Ok((t1 + t2) * 0.5)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClockFilterConfig {
    pub warmup_samples: usize,
    pub window_size: usize,
    pub max_rtt_us: i64,
    pub max_drift_ppm: f64,
    pub offset_alpha: f64,
    pub drift_beta: f64,
    pub outlier_threshold_us: f64,
    pub holdover_bad_samples: usize,
    pub fault_bad_samples: usize,
}

impl Default for ClockFilterConfig {
    fn default() -> Self {
        Self {
            warmup_samples: 4,
            window_size: 16,
            max_rtt_us: 25_000,
            max_drift_ppm: DEFAULT_MAX_DRIFT_PPM,
            offset_alpha: 0.25,
            drift_beta: 0.08,
            outlier_threshold_us: 4_000.0,
            holdover_bad_samples: 3,
            fault_bad_samples: 8,
        }
    }
}

impl ClockFilterConfig {
    pub fn validate(&self) -> Result<(), LinkSyncError> {
        if self.warmup_samples == 0 || self.window_size < self.warmup_samples {
            return Err(LinkSyncError::InvalidConfig {
                reason: "时钟滤波预热样本数必须大于零且不大于窗口大小".to_string(),
            });
        }
        if self.max_rtt_us <= 0 || !self.max_drift_ppm.is_finite() || self.max_drift_ppm <= 0.0 {
            return Err(LinkSyncError::InvalidConfig {
                reason: "最大往返延迟与最大漂移率必须大于零".to_string(),
            });
        }
        if !self.offset_alpha.is_finite()
            || !(0.0..=1.0).contains(&self.offset_alpha)
            || !self.drift_beta.is_finite()
            || !(0.0..=1.0).contains(&self.drift_beta)
        {
            return Err(LinkSyncError::InvalidConfig {
                reason: "滤波系数必须在 0.0 至 1.0 之间".to_string(),
            });
        }
        if !self.outlier_threshold_us.is_finite() || self.outlier_threshold_us <= 0.0 {
            return Err(LinkSyncError::InvalidConfig {
                reason: "离群值剔除阈值必须为正有限值".to_string(),
            });
        }
        if self.holdover_bad_samples == 0 || self.fault_bad_samples <= self.holdover_bad_samples {
            return Err(LinkSyncError::InvalidConfig {
                reason: "保持与故障阈值必须满足 0 < holdover < fault".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClockFilterSnapshot {
    pub state: ClockFilterState,
    pub estimated_offset_us: f64,
    pub estimated_drift_ppm: f64,
    pub median_rtt_us: i64,
    pub accepted_samples: u64,
    pub rejected_samples: u64,
    pub consecutive_bad: usize,
    pub last_sample_time_us: Option<i64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClockDriftFilter {
    config: ClockFilterConfig,
    state: ClockFilterState,
    offset_window: Vec<f64>,
    rtt_window: Vec<i64>,
    estimated_offset_us: f64,
    estimated_drift_ppm: f64,
    last_good_offset_us: Option<f64>,
    last_good_time_us: Option<i64>,
    last_sample_time_us: Option<i64>,
    accepted_samples: u64,
    rejected_samples: u64,
    consecutive_bad: usize,
}

impl ClockDriftFilter {
    pub fn new(config: ClockFilterConfig) -> Result<Self, LinkSyncError> {
        config.validate()?;
        Ok(Self {
            config,
            state: ClockFilterState::Warmup,
            offset_window: Vec::new(),
            rtt_window: Vec::new(),
            estimated_offset_us: 0.0,
            estimated_drift_ppm: 0.0,
            last_good_offset_us: None,
            last_good_time_us: None,
            last_sample_time_us: None,
            accepted_samples: 0,
            rejected_samples: 0,
            consecutive_bad: 0,
        })
    }

    pub fn state(&self) -> ClockFilterState {
        self.state
    }

    pub fn snapshot(&self) -> ClockFilterSnapshot {
        ClockFilterSnapshot {
            state: self.state,
            estimated_offset_us: self.estimated_offset_us,
            estimated_drift_ppm: self.estimated_drift_ppm,
            median_rtt_us: compute_median_i64(&self.rtt_window),
            accepted_samples: self.accepted_samples,
            rejected_samples: self.rejected_samples,
            consecutive_bad: self.consecutive_bad,
            last_sample_time_us: self.last_sample_time_us,
        }
    }

    pub fn ingest_sample(
        &mut self,
        sample: &ClockSample,
    ) -> Result<ClockFilterSnapshot, LinkSyncError> {
        let rtt_us = sample.round_trip_us()?;
        let offset_us = sample.offset_us()?;
        self.last_sample_time_us = Some(sample.local_rx_us);

        let rtt_bad = rtt_us > self.config.max_rtt_us;
        let outlier_bad = self.accepted_samples >= self.config.warmup_samples as u64
            && (offset_us - compute_median_f64(&self.offset_window)).abs()
                > self.config.outlier_threshold_us;

        if rtt_bad || outlier_bad {
            self.rejected_samples = self.rejected_samples.saturating_add(1);
            self.consecutive_bad = self.consecutive_bad.saturating_add(1);
            self.state = if self.consecutive_bad >= self.config.fault_bad_samples {
                ClockFilterState::Faulted
            } else if self.consecutive_bad >= self.config.holdover_bad_samples {
                ClockFilterState::Holdover
            } else {
                self.state
            };
            return Ok(self.snapshot());
        }

        self.consecutive_bad = 0;
        self.accepted_samples = self.accepted_samples.saturating_add(1);
        push_bounded(&mut self.offset_window, offset_us, self.config.window_size);
        push_bounded(&mut self.rtt_window, rtt_us, self.config.window_size);

        if self.accepted_samples == 1 {
            self.estimated_offset_us = offset_us;
            self.estimated_drift_ppm = 0.0;
        } else {
            self.estimated_offset_us +=
                self.config.offset_alpha * (offset_us - self.estimated_offset_us);
            if let (Some(last_off), Some(last_t)) =
                (self.last_good_offset_us, self.last_good_time_us)
            {
                let dt_us = sample.local_rx_us.saturating_sub(last_t);
                if dt_us > 0 {
                    let raw_ppm = ((offset_us - last_off) / (dt_us as f64)) * 1_000_000.0;
                    let clamped =
                        raw_ppm.clamp(-self.config.max_drift_ppm, self.config.max_drift_ppm);
                    self.estimated_drift_ppm +=
                        self.config.drift_beta * (clamped - self.estimated_drift_ppm);
                }
            }
        }

        self.last_good_offset_us = Some(offset_us);
        self.last_good_time_us = Some(sample.local_rx_us);
        self.state = if self.accepted_samples < self.config.warmup_samples as u64 {
            ClockFilterState::Warmup
        } else if self.estimated_drift_ppm.abs() >= 15.0 {
            ClockFilterState::DriftCompensating
        } else {
            ClockFilterState::Tracking
        };
        Ok(self.snapshot())
    }
}

fn push_bounded<T>(buf: &mut Vec<T>, item: T, limit: usize) {
    if limit == 0 {
        return;
    }
    if buf.len() >= limit {
        buf.remove(0);
    }
    buf.push(item);
}

fn compute_median_i64(values: &[i64]) -> i64 {
    if values.is_empty() {
        return 0;
    }
    let mut sorted = values.to_vec();
    sorted.sort_unstable();
    let mid = sorted.len() / 2;
    if sorted.len() % 2 == 1 {
        sorted[mid]
    } else {
        sorted[mid - 1].saturating_add(sorted[mid]) / 2
    }
}

fn compute_median_f64(values: &[f64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let mid = sorted.len() / 2;
    if sorted.len() % 2 == 1 {
        sorted[mid]
    } else {
        (sorted[mid - 1] + sorted[mid]) * 0.5
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PeerDescriptor {
    pub id: PeerNodeId,
    pub display_name: String,
    pub role: PeerRole,
    pub supports_start_stop_sync: bool,
}

impl PeerDescriptor {
    pub fn new(
        id: PeerNodeId,
        display_name: impl Into<String>,
        role: PeerRole,
        supports_start_stop_sync: bool,
    ) -> Result<Self, LinkSyncError> {
        let name = display_name.into();
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(LinkSyncError::InvalidName {
                field: "display_name",
                detail: "不能为空白",
            });
        }
        if trimmed.chars().count() > MAX_NAME_LEN {
            return Err(LinkSyncError::InvalidName {
                field: "display_name",
                detail: "长度超过 64 个字符",
            });
        }
        Ok(Self {
            id,
            display_name: trimmed.to_string(),
            role,
            supports_start_stop_sync,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PeerBeacon {
    pub descriptor: PeerDescriptor,
    pub timeline: SessionTimeline,
    pub start_stop_epoch: StartStopEpoch,
    pub sent_at_us: i64,
    pub received_at_us: i64,
    pub clock_sample: Option<ClockSample>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PeerRecord {
    pub descriptor: PeerDescriptor,
    pub health: PeerHealth,
    pub last_seen_us: i64,
    pub last_timeline: SessionTimeline,
    pub last_epoch: StartStopEpoch,
    pub beacon_count: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LinkSyncConfig {
    pub session_name: String,
    pub max_peers: usize,
    pub peer_timeout_us: i64,
    pub peer_degraded_us: i64,
    pub max_allowed_origin_skew_us: i64,
    pub same_tempo_epsilon_bpm: f64,
    pub max_audit_entries: usize,
    pub phase_lock: PhaseLockConfig,
    pub clock_filter: ClockFilterConfig,
    pub start_stop_policy: StartStopPolicy,
    pub preemption_mode: PreemptionMode,
}

impl Default for LinkSyncConfig {
    fn default() -> Self {
        Self {
            session_name: "默认局域网会话".to_string(),
            max_peers: 32,
            peer_timeout_us: 10_000_000,
            peer_degraded_us: 3_000_000,
            max_allowed_origin_skew_us: 30_000_000,
            same_tempo_epsilon_bpm: 0.001,
            max_audit_entries: 128,
            phase_lock: PhaseLockConfig::default(),
            clock_filter: ClockFilterConfig::default(),
            start_stop_policy: StartStopPolicy::FollowSession,
            preemption_mode: PreemptionMode::AlignNextQuantum,
        }
    }
}

impl LinkSyncConfig {
    pub fn validate(&self) -> Result<(), LinkSyncError> {
        let trimmed = self.session_name.trim();
        if trimmed.is_empty() || trimmed.chars().count() > MAX_NAME_LEN {
            return Err(LinkSyncError::InvalidName {
                field: "session_name",
                detail: "必须非空且不超过 64 个字符",
            });
        }
        if self.max_peers == 0 || self.max_audit_entries == 0 {
            return Err(LinkSyncError::InvalidConfig {
                reason: "最大节点数与审计日志容量必须大于零".to_string(),
            });
        }
        if self.peer_degraded_us <= 0 || self.peer_timeout_us <= self.peer_degraded_us {
            return Err(LinkSyncError::InvalidConfig {
                reason: "节点超时参数必须满足 0 < degraded < timeout".to_string(),
            });
        }
        if self.max_allowed_origin_skew_us <= 0
            || !self.same_tempo_epsilon_bpm.is_finite()
            || self.same_tempo_epsilon_bpm < 0.0
        {
            return Err(LinkSyncError::InvalidConfig {
                reason: "时间线原点偏移与同速阈值参数无效".to_string(),
            });
        }
        self.phase_lock.validate()?;
        self.clock_filter.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AuditEntry {
    pub host_time_us: i64,
    pub peer_id: PeerNodeId,
    pub category: &'static str,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeaconIngestOutcome {
    pub timeline_merge: TimelineMergeOutcome,
    pub phase_report: PhaseLockReport,
    pub start_stop: Option<StartStopOutcome>,
    pub clock_snapshot: Option<ClockFilterSnapshot>,
    pub peer_health: PeerHealth,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PeerEvictionReport {
    pub evicted_peers: Vec<PeerNodeId>,
    pub degraded_peers: Vec<PeerNodeId>,
    pub remaining_active_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SessionHealthReport {
    pub session_id: SessionId,
    pub session_name: String,
    pub host_time_us: i64,
    pub active_peer_count: usize,
    pub muted_peer_count: usize,
    pub healthy_peer_count: usize,
    pub holdover_peer_count: usize,
    pub transport_state: TransportState,
    pub tempo_bpm: f64,
    pub quantum_beats: u8,
    pub phase_beats: f64,
    pub phase_lock_mode: PhaseLockMode,
    pub total_merges: u64,
    pub total_preemptions: u64,
    pub audit_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExportableSessionSnapshot {
    pub session_id: SessionId,
    pub local_peer: PeerNodeId,
    pub timeline: SessionTimeline,
    pub transport_state: TransportState,
    pub active_epoch: StartStopEpoch,
    pub active_peers: BTreeSet<PeerNodeId>,
    pub muted_peers: BTreeSet<PeerNodeId>,
    pub clock_states: BTreeMap<PeerNodeId, ClockFilterState>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LinkSessionEngine {
    config: LinkSyncConfig,
    local_descriptor: PeerDescriptor,
    session_id: SessionId,
    host_time_us: i64,
    timeline: SessionTimeline,
    phase_controller: PhaseLockController,
    start_stop_arbiter: StartStopArbiter,
    peers: BTreeMap<PeerNodeId, PeerRecord>,
    clock_filters: BTreeMap<PeerNodeId, ClockDriftFilter>,
    active_peer_ids: BTreeSet<PeerNodeId>,
    muted_peer_ids: BTreeSet<PeerNodeId>,
    audit_log: Vec<AuditEntry>,
    total_merges: u64,
}

impl LinkSessionEngine {
    pub fn new(
        config: LinkSyncConfig,
        session_id: SessionId,
        local_descriptor: PeerDescriptor,
        initial_tempo: TempoBpm,
        initial_quantum: QuantumBoundary,
        initial_time_us: i64,
    ) -> Result<Self, LinkSyncError> {
        config.validate()?;
        let timeline = SessionTimeline::new(
            session_id,
            initial_tempo,
            0.0,
            initial_time_us,
            1,
            local_descriptor.id,
            initial_quantum,
        )?;
        let phase_controller = PhaseLockController::new(config.phase_lock.clone())?;
        let start_stop_arbiter = StartStopArbiter::new(
            config.start_stop_policy,
            config.preemption_mode,
            local_descriptor.id,
            initial_time_us,
        );
        Ok(Self {
            config,
            local_descriptor,
            session_id,
            host_time_us: initial_time_us,
            timeline,
            phase_controller,
            start_stop_arbiter,
            peers: BTreeMap::new(),
            clock_filters: BTreeMap::new(),
            active_peer_ids: BTreeSet::new(),
            muted_peer_ids: BTreeSet::new(),
            audit_log: Vec::new(),
            total_merges: 0,
        })
    }

    pub fn session_id(&self) -> SessionId {
        self.session_id
    }
    pub fn timeline(&self) -> &SessionTimeline {
        &self.timeline
    }
    pub fn transport_state(&self) -> TransportState {
        self.start_stop_arbiter.transport_state()
    }
    pub fn muted_peer_ids(&self) -> &BTreeSet<PeerNodeId> {
        &self.muted_peer_ids
    }
    pub fn audit_log(&self) -> &[AuditEntry] {
        &self.audit_log
    }

    pub fn set_peer_muted(
        &mut self,
        peer_id: PeerNodeId,
        muted: bool,
    ) -> Result<(), LinkSyncError> {
        if !self.peers.contains_key(&peer_id) {
            return Err(LinkSyncError::PeerNotFound { peer_id });
        }
        if muted {
            self.muted_peer_ids.insert(peer_id);
            self.record_audit(peer_id, "节点静音", "已屏蔽该节点的时间线与启停仲裁");
        } else {
            self.muted_peer_ids.remove(&peer_id);
            self.record_audit(peer_id, "解除静音", "已恢复该节点参与会话仲裁");
        }
        Ok(())
    }

    pub fn advance_to(
        &mut self,
        next_time_us: i64,
    ) -> Result<Option<PendingTransportAction>, LinkSyncError> {
        if next_time_us < self.host_time_us {
            return Err(LinkSyncError::TimeRegression {
                current_us: self.host_time_us,
                requested_us: next_time_us,
            });
        }
        self.host_time_us = next_time_us;
        let fired = self.start_stop_arbiter.advance_to(next_time_us);
        if let Some(ref action) = fired {
            self.record_audit(
                action.epoch.initiator,
                "边界启停",
                if action.target_playing {
                    "已在拍组边界执行启动"
                } else {
                    "已在拍组边界执行停止"
                },
            );
        }
        Ok(fired)
    }

    pub fn request_tempo_change(
        &mut self,
        new_tempo: TempoBpm,
    ) -> Result<SessionTimeline, LinkSyncError> {
        if !self.local_descriptor.role.can_broadcast_timeline() {
            return Err(LinkSyncError::ObserverCannotLead {
                peer_id: self.local_descriptor.id,
            });
        }
        let updated =
            self.timeline
                .rebase_tempo(new_tempo, self.host_time_us, self.local_descriptor.id);
        self.timeline = updated.clone();
        self.record_audit(
            self.local_descriptor.id,
            "速度变更",
            format!("本地速度切换为 {new_tempo}"),
        );
        Ok(updated)
    }

    pub fn request_quantum_change(
        &mut self,
        new_quantum: QuantumBoundary,
    ) -> Result<SessionTimeline, LinkSyncError> {
        if !self.local_descriptor.role.can_broadcast_timeline() {
            return Err(LinkSyncError::ObserverCannotLead {
                peer_id: self.local_descriptor.id,
            });
        }
        let updated =
            self.timeline
                .rebase_quantum(new_quantum, self.host_time_us, self.local_descriptor.id);
        self.timeline = updated.clone();
        self.record_audit(
            self.local_descriptor.id,
            "拍组变更",
            format!("本地拍组边界切换为 {new_quantum}"),
        );
        Ok(updated)
    }

    pub fn request_local_start(
        &mut self,
        align_to_quantum: bool,
    ) -> Result<StartStopOutcome, LinkSyncError> {
        if !self.local_descriptor.role.can_initiate_transport() {
            return Err(LinkSyncError::ObserverCannotLead {
                peer_id: self.local_descriptor.id,
            });
        }
        let outcome = self.start_stop_arbiter.request_local(
            true,
            &self.timeline,
            self.host_time_us,
            self.local_descriptor.id,
            align_to_quantum,
        )?;
        self.record_audit(self.local_descriptor.id, "本地启动", outcome.reason.clone());
        Ok(outcome)
    }

    pub fn request_local_stop(&mut self) -> Result<StartStopOutcome, LinkSyncError> {
        if !self.local_descriptor.role.can_initiate_transport() {
            return Err(LinkSyncError::ObserverCannotLead {
                peer_id: self.local_descriptor.id,
            });
        }
        let outcome = self.start_stop_arbiter.request_local(
            false,
            &self.timeline,
            self.host_time_us,
            self.local_descriptor.id,
            false,
        )?;
        self.record_audit(self.local_descriptor.id, "本地停止", outcome.reason.clone());
        Ok(outcome)
    }

    pub fn ingest_peer_beacon(
        &mut self,
        beacon: &PeerBeacon,
    ) -> Result<BeaconIngestOutcome, LinkSyncError> {
        if beacon.timeline.session_id() != self.session_id {
            return Err(LinkSyncError::SessionMismatch {
                local: self.session_id,
                remote: beacon.timeline.session_id(),
            });
        }
        if beacon.received_at_us < self.host_time_us {
            return Err(LinkSyncError::TimeRegression {
                current_us: self.host_time_us,
                requested_us: beacon.received_at_us,
            });
        }
        self.host_time_us = beacon.received_at_us;
        let _ = self.start_stop_arbiter.advance_to(beacon.received_at_us);

        let peer_id = beacon.descriptor.id;
        if !self.peers.contains_key(&peer_id) && self.peers.len() >= self.config.max_peers {
            return Err(LinkSyncError::PeerCapacityExceeded {
                max_peers: self.config.max_peers,
            });
        }

        let clock_snapshot = if let Some(ref sample) = beacon.clock_sample {
            if !self.clock_filters.contains_key(&peer_id) {
                let created = ClockDriftFilter::new(self.config.clock_filter.clone())?;
                self.clock_filters.insert(peer_id, created);
            }
            match self.clock_filters.get_mut(&peer_id) {
                Some(filter) => Some(filter.ingest_sample(sample)?),
                None => None,
            }
        } else {
            self.clock_filters
                .get(&peer_id)
                .map(ClockDriftFilter::snapshot)
        };

        let peer_health = match clock_snapshot.as_ref().map(|s| s.state) {
            Some(ClockFilterState::Faulted) => PeerHealth::Degraded,
            Some(ClockFilterState::Holdover) => PeerHealth::Holdover,
            _ => PeerHealth::Healthy,
        };
        let adjusted_timeline = match &clock_snapshot {
            Some(snap) => beacon
                .timeline
                .shift_origin_by_offset(snap.estimated_offset_us.round() as i64),
            None => beacon.timeline.clone(),
        };

        let beacon_count = self
            .peers
            .get(&peer_id)
            .map_or(1, |r| r.beacon_count.saturating_add(1));
        self.peers.insert(
            peer_id,
            PeerRecord {
                descriptor: beacon.descriptor.clone(),
                health: peer_health,
                last_seen_us: beacon.received_at_us,
                last_timeline: adjusted_timeline.clone(),
                last_epoch: beacon.start_stop_epoch.clone(),
                beacon_count,
            },
        );
        self.active_peer_ids.insert(peer_id);

        if self.muted_peer_ids.contains(&peer_id)
            || !beacon.descriptor.role.can_broadcast_timeline()
        {
            let phase_report = self.phase_controller.step_lock(
                &self.timeline,
                &self.timeline,
                beacon.received_at_us,
            )?;
            let keep = TimelineMergeOutcome {
                decision: TimelineMergeDecision::KeepLocal,
                adopted_timeline: self.timeline.clone(),
                tempo_delta_bpm: 0.0,
                phase_error_beats: 0.0,
                reason: "节点已静音或为观察者，仅记录状态".to_string(),
            };
            return Ok(BeaconIngestOutcome {
                timeline_merge: keep,
                phase_report,
                start_stop: None,
                clock_snapshot,
                peer_health,
            });
        }

        let merge = arbitrate_timeline_merge(
            &self.timeline,
            &adjusted_timeline,
            beacon.received_at_us,
            self.config.max_allowed_origin_skew_us,
            self.config.same_tempo_epsilon_bpm,
        )?;
        let phase_report = self.phase_controller.step_lock(
            &self.timeline,
            &merge.adopted_timeline,
            beacon.received_at_us,
        )?;
        if matches!(
            merge.decision,
            TimelineMergeDecision::AdoptRemote | TimelineMergeDecision::RebaseSameTempo
        ) {
            self.timeline = merge.adopted_timeline.clone();
            self.total_merges = self.total_merges.saturating_add(1);
            self.record_audit(peer_id, "时间线合并", merge.reason.clone());
        }

        let start_stop = if beacon.descriptor.supports_start_stop_sync
            && beacon.descriptor.role.can_initiate_transport()
        {
            if self.local_descriptor.role == PeerRole::ProtectedLeader {
                Some(self.start_stop_arbiter.unchanged(
                    StartStopDecision::RejectedProtected,
                    "本地节点为受保护主控，拒绝远端启停抢占",
                ))
            } else {
                let res = self.start_stop_arbiter.ingest_remote(
                    &beacon.start_stop_epoch,
                    &self.timeline,
                    beacon.received_at_us,
                )?;
                if matches!(
                    res.decision,
                    StartStopDecision::Applied
                        | StartStopDecision::PreemptedLocal
                        | StartStopDecision::ScheduledAtQuantum
                ) {
                    self.record_audit(peer_id, "远端启停", res.reason.clone());
                }
                Some(res)
            }
        } else {
            None
        };

        Ok(BeaconIngestOutcome {
            timeline_merge: merge,
            phase_report,
            start_stop,
            clock_snapshot,
            peer_health,
        })
    }

    pub fn evict_stale_peers(
        &mut self,
        host_time_us: i64,
    ) -> Result<PeerEvictionReport, LinkSyncError> {
        if host_time_us < self.host_time_us {
            return Err(LinkSyncError::TimeRegression {
                current_us: self.host_time_us,
                requested_us: host_time_us,
            });
        }
        self.host_time_us = host_time_us;
        let mut evicted_peers = Vec::new();
        let mut degraded_peers = Vec::new();

        for (peer_id, record) in &mut self.peers {
            let age = host_time_us.saturating_sub(record.last_seen_us);
            if age >= self.config.peer_timeout_us {
                record.health = PeerHealth::TimedOut;
                evicted_peers.push(*peer_id);
            } else if age >= self.config.peer_degraded_us && record.health == PeerHealth::Healthy {
                record.health = PeerHealth::Degraded;
                degraded_peers.push(*peer_id);
            }
        }
        for peer_id in &evicted_peers {
            self.peers.remove(peer_id);
            self.clock_filters.remove(peer_id);
            self.active_peer_ids.remove(peer_id);
            self.muted_peer_ids.remove(peer_id);
            self.record_audit(*peer_id, "节点超时移除", "心跳超过超时阈值已清理");
        }
        Ok(PeerEvictionReport {
            evicted_peers,
            degraded_peers,
            remaining_active_count: self.active_peer_ids.len(),
        })
    }

    pub fn quantized_launch_plan(
        &self,
        requested_lead_us: i64,
        quantum_override: Option<QuantumBoundary>,
    ) -> Result<QuantizedLaunchPlan, LinkSyncError> {
        self.phase_controller.plan_quantized_launch(
            &self.timeline,
            self.host_time_us,
            requested_lead_us,
            quantum_override,
        )
    }

    pub fn health_report(&self) -> SessionHealthReport {
        SessionHealthReport {
            session_id: self.session_id,
            session_name: self.config.session_name.clone(),
            host_time_us: self.host_time_us,
            active_peer_count: self.active_peer_ids.len(),
            muted_peer_count: self.muted_peer_ids.len(),
            healthy_peer_count: self
                .peers
                .values()
                .filter(|r| r.health == PeerHealth::Healthy)
                .count(),
            holdover_peer_count: self
                .peers
                .values()
                .filter(|r| r.health == PeerHealth::Holdover)
                .count(),
            transport_state: self.start_stop_arbiter.transport_state(),
            tempo_bpm: self.timeline.tempo().value(),
            quantum_beats: self.timeline.quantum().beats(),
            phase_beats: self.timeline.phase_at_time(self.host_time_us),
            phase_lock_mode: self.phase_controller.mode(),
            total_merges: self.total_merges,
            total_preemptions: self.start_stop_arbiter.preemption_count(),
            audit_count: self.audit_log.len(),
        }
    }

    pub fn export_snapshot(&self) -> ExportableSessionSnapshot {
        let mut clock_states = BTreeMap::new();
        for (peer_id, filter) in &self.clock_filters {
            clock_states.insert(*peer_id, filter.state());
        }
        ExportableSessionSnapshot {
            session_id: self.session_id,
            local_peer: self.local_descriptor.id,
            timeline: self.timeline.clone(),
            transport_state: self.start_stop_arbiter.transport_state(),
            active_epoch: self.start_stop_arbiter.active_epoch().clone(),
            active_peers: self.active_peer_ids.clone(),
            muted_peers: self.muted_peer_ids.clone(),
            clock_states,
        }
    }

    fn record_audit(
        &mut self,
        peer_id: PeerNodeId,
        category: &'static str,
        detail: impl Into<String>,
    ) {
        if self.audit_log.len() >= self.config.max_audit_entries {
            self.audit_log.remove(0);
        }
        self.audit_log.push(AuditEntry {
            host_time_us: self.host_time_us,
            peer_id,
            category,
            detail: detail.into(),
        });
    }
}

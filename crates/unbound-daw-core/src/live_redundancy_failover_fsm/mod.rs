use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::error::Error;
use std::f64::consts::FRAC_PI_2;
use std::fmt;

pub const DEFAULT_HEARTBEAT_TIMEOUT_MS: u64 = 1_500;
pub const DEFAULT_DEGRADED_JITTER_US: u32 = 1_200;
pub const DEFAULT_DEGRADED_CPU_PERMILLE: u16 = 850;
pub const DEFAULT_MAX_UNDERRUNS_BEFORE_DEGRADED: u32 = 2;
pub const DEFAULT_HYSTERESIS_FAIL_THRESHOLD: u32 = 3;
pub const DEFAULT_HYSTERESIS_RECOVER_THRESHOLD: u32 = 4;
pub const DEFAULT_MIN_SWITCH_DWELL_MS: u64 = 3_000;
pub const DEFAULT_CROSSFADE_MS: u64 = 20;
pub const DEFAULT_SAMPLE_RATE_HZ: u32 = 48_000;
pub const DEFAULT_AUDIT_CAPACITY: usize = 256;
pub const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
pub const FNV1A_64_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NodeRole {
    Primary,
    Standby,
}

impl NodeRole {
    pub fn opposite(self) -> Self {
        match self {
            Self::Primary => Self::Standby,
            Self::Standby => Self::Primary,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Primary => "主机",
            Self::Standby => "备机",
        }
    }

    fn code(self) -> u8 {
        match self {
            Self::Primary => 1,
            Self::Standby => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NodeHealthState {
    Healthy,
    Degraded,
    TimedOut,
    Offline,
}

impl NodeHealthState {
    pub fn is_usable(self) -> bool {
        matches!(self, Self::Healthy | Self::Degraded)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Healthy => "健康",
            Self::Degraded => "降级",
            Self::TimedOut => "心跳超时",
            Self::Offline => "离线",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FsmState {
    ActivePrimary,
    PreparingSwitchover,
    Crossfading,
    ActiveStandby,
    DegradedSingleNode,
    SafeHold,
}

impl FsmState {
    pub fn label(self) -> &'static str {
        match self {
            Self::ActivePrimary => "主机在线承载",
            Self::PreparingSwitchover => "切换预备校验",
            Self::Crossfading => "零爆音交叉淡变",
            Self::ActiveStandby => "备机在线承载",
            Self::DegradedSingleNode => "单机降级运行",
            Self::SafeHold => "安全保持静音保护",
        }
    }

    fn code(self) -> u8 {
        match self {
            Self::ActivePrimary => 1,
            Self::PreparingSwitchover => 2,
            Self::Crossfading => 3,
            Self::ActiveStandby => 4,
            Self::DegradedSingleNode => 5,
            Self::SafeHold => 6,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CrossfadeCurve {
    EqualPower,
    Linear,
    RaisedCosine,
}

impl CrossfadeCurve {
    pub fn gain_pair(self, progress: f64) -> (f64, f64) {
        let clamped = if progress.is_nan() {
            0.0
        } else {
            progress.clamp(0.0, 1.0)
        };
        match self {
            Self::EqualPower => {
                let angle = clamped * FRAC_PI_2;
                (angle.cos().clamp(0.0, 1.0), angle.sin().clamp(0.0, 1.0))
            }
            Self::Linear => (1.0 - clamped, clamped),
            Self::RaisedCosine => {
                let incoming = 0.5 * (1.0 - (clamped * std::f64::consts::PI).cos());
                let clamped_in = incoming.clamp(0.0, 1.0);
                (1.0 - clamped_in, clamped_in)
            }
        }
    }

    fn code(self) -> u8 {
        match self {
            Self::EqualPower => 1,
            Self::Linear => 2,
            Self::RaisedCosine => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SwitchoverReason {
    HeartbeatTimeout,
    NodeDegraded,
    ManualFailover,
    SceneChange,
    Failback,
}

impl SwitchoverReason {
    pub fn label(self) -> &'static str {
        match self {
            Self::HeartbeatTimeout => "节点心跳超时",
            Self::NodeDegraded => "节点性能降级",
            Self::ManualFailover => "手动主备切换",
            Self::SceneChange => "现场场景切换",
            Self::Failback => "主机恢复回切",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TransactionPhase {
    PreValidated,
    DualArmed,
    Crossfading,
    Committed,
    RolledBack,
}

impl TransactionPhase {
    fn code(self) -> u8 {
        match self {
            Self::PreValidated => 1,
            Self::DualArmed => 2,
            Self::Crossfading => 3,
            Self::Committed => 4,
            Self::RolledBack => 5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AuditEventKind {
    HeartbeatAccepted,
    HeartbeatTimeout,
    NodeDegraded,
    NodeRecovered,
    CueRegistered,
    CueValidationRejected,
    SwitchoverPrepared,
    SwitchoverStarted,
    SwitchoverCommitted,
    SwitchoverRolledBack,
    HysteresisSuppressed,
    DwellSuppressed,
    EnteredSafeHold,
}

impl AuditEventKind {
    fn code(self) -> u8 {
        match self {
            Self::HeartbeatAccepted => 1,
            Self::HeartbeatTimeout => 2,
            Self::NodeDegraded => 3,
            Self::NodeRecovered => 4,
            Self::CueRegistered => 5,
            Self::CueValidationRejected => 6,
            Self::SwitchoverPrepared => 7,
            Self::SwitchoverStarted => 8,
            Self::SwitchoverCommitted => 9,
            Self::SwitchoverRolledBack => 10,
            Self::HysteresisSuppressed => 11,
            Self::DwellSuppressed => 12,
            Self::EnteredSafeHold => 13,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RedundancyError {
    InvalidPolicy(String),
    InvalidHeartbeat(String),
    StaleHeartbeatSequence {
        node_id: String,
        received: u64,
        last_seen: u64,
    },
    NonMonotonicTimestamp {
        received_ms: u64,
        last_ms: u64,
    },
    CueValidationFailed {
        cue_id: String,
        reason: String,
    },
    CueNotPreloaded {
        role: NodeRole,
        cue_id: String,
    },
    CueParityMismatch {
        cue_id: String,
        primary_checksum: String,
        standby_checksum: String,
    },
    TransactionAlreadyActive {
        tx_id: u64,
    },
    NoActiveTransaction,
    InvalidTransactionPhase {
        expected: TransactionPhase,
        actual: TransactionPhase,
    },
    DwellTimeNotElapsed {
        remaining_ms: u64,
    },
    TargetNodeUnavailable {
        role: NodeRole,
        health: NodeHealthState,
    },
    CrossfadeIncomplete {
        progress_samples: u64,
        total_samples: u64,
    },
    UnknownNode {
        node_id: String,
    },
}

impl fmt::Display for RedundancyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPolicy(msg) => write!(f, "热备策略配置无效：{}", msg),
            Self::InvalidHeartbeat(msg) => write!(f, "心跳采样数据无效：{}", msg),
            Self::StaleHeartbeatSequence {
                node_id,
                received,
                last_seen,
            } => write!(
                f,
                "节点 {} 心跳序号倒退：收到 {}，当前最新为 {}",
                node_id, received, last_seen
            ),
            Self::NonMonotonicTimestamp {
                received_ms,
                last_ms,
            } => write!(
                f,
                "时钟时间戳非单调递增：收到 {} 毫秒，当前最新为 {} 毫秒",
                received_ms, last_ms
            ),
            Self::CueValidationFailed { cue_id, reason } => {
                write!(f, "预加载场景 Cue [{}] 校验失败：{}", cue_id, reason)
            }
            Self::CueNotPreloaded { role, cue_id } => {
                write!(f, "{}尚未预加载场景 Cue [{}]", role.label(), cue_id)
            }
            Self::CueParityMismatch {
                cue_id,
                primary_checksum,
                standby_checksum,
            } => write!(
                f,
                "主备场景 Cue [{}] 校验和不一致：主机={}，备机={}",
                cue_id, primary_checksum, standby_checksum
            ),
            Self::TransactionAlreadyActive { tx_id } => {
                write!(f, "已存在进行中的切换事务 #{}", tx_id)
            }
            Self::NoActiveTransaction => write!(f, "当前没有正在进行的切换事务"),
            Self::InvalidTransactionPhase { expected, actual } => {
                write!(
                    f,
                    "切换事务阶段不匹配：期望 {:?}，实际为 {:?}",
                    expected, actual
                )
            }
            Self::DwellTimeNotElapsed { remaining_ms } => {
                write!(
                    f,
                    "主备切换防抖驻留时间未满，仍需等待 {} 毫秒",
                    remaining_ms
                )
            }
            Self::TargetNodeUnavailable { role, health } => {
                write!(
                    f,
                    "目标{}不可用，当前健康状态为{}",
                    role.label(),
                    health.label()
                )
            }
            Self::CrossfadeIncomplete {
                progress_samples,
                total_samples,
            } => write!(
                f,
                "无爆音交叉淡变尚未完成：已推进 {}/{} 采样点",
                progress_samples, total_samples
            ),
            Self::UnknownNode { node_id } => write!(f, "未注册的热备节点标识：{}", node_id),
        }
    }
}

impl Error for RedundancyError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FailoverPolicy {
    pub heartbeat_timeout_ms: u64,
    pub degraded_jitter_us: u32,
    pub degraded_cpu_permille: u16,
    pub max_underruns_before_degraded: u32,
    pub hysteresis_fail_threshold: u32,
    pub hysteresis_recover_threshold: u32,
    pub min_switch_dwell_ms: u64,
    pub crossfade_ms: u64,
    pub sample_rate_hz: u32,
    pub audit_capacity: usize,
}

impl Default for FailoverPolicy {
    fn default() -> Self {
        Self {
            heartbeat_timeout_ms: DEFAULT_HEARTBEAT_TIMEOUT_MS,
            degraded_jitter_us: DEFAULT_DEGRADED_JITTER_US,
            degraded_cpu_permille: DEFAULT_DEGRADED_CPU_PERMILLE,
            max_underruns_before_degraded: DEFAULT_MAX_UNDERRUNS_BEFORE_DEGRADED,
            hysteresis_fail_threshold: DEFAULT_HYSTERESIS_FAIL_THRESHOLD,
            hysteresis_recover_threshold: DEFAULT_HYSTERESIS_RECOVER_THRESHOLD,
            min_switch_dwell_ms: DEFAULT_MIN_SWITCH_DWELL_MS,
            crossfade_ms: DEFAULT_CROSSFADE_MS,
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            audit_capacity: DEFAULT_AUDIT_CAPACITY,
        }
    }
}

impl FailoverPolicy {
    pub fn validate(&self) -> Result<(), RedundancyError> {
        if self.heartbeat_timeout_ms == 0 {
            return Err(RedundancyError::InvalidPolicy(
                "心跳超时阈值必须大于 0 毫秒".to_string(),
            ));
        }
        if self.degraded_jitter_us == 0 {
            return Err(RedundancyError::InvalidPolicy(
                "音频块抖动降级阈值必须大于 0 微秒".to_string(),
            ));
        }
        if self.degraded_cpu_permille == 0 || self.degraded_cpu_permille > 1_000 {
            return Err(RedundancyError::InvalidPolicy(
                "CPU 降级阈值必须位于 1 到 1000 千分比之间".to_string(),
            ));
        }
        if self.hysteresis_fail_threshold == 0 {
            return Err(RedundancyError::InvalidPolicy(
                "故障滞回触发次数必须大于 0".to_string(),
            ));
        }
        if self.hysteresis_recover_threshold == 0 {
            return Err(RedundancyError::InvalidPolicy(
                "恢复滞回确认次数必须大于 0".to_string(),
            ));
        }
        if self.sample_rate_hz < 8_000 || self.sample_rate_hz > 384_000 {
            return Err(RedundancyError::InvalidPolicy(
                "采样率必须位于 8000 至 384000 Hz 之间".to_string(),
            ));
        }
        if self.crossfade_ms == 0 || self.crossfade_ms > 5_000 {
            return Err(RedundancyError::InvalidPolicy(
                "交叉淡变时长必须位于 1 至 5000 毫秒之间".to_string(),
            ));
        }
        if self.audit_capacity == 0 {
            return Err(RedundancyError::InvalidPolicy(
                "审计日志容量必须大于 0".to_string(),
            ));
        }
        Ok(())
    }

    pub fn crossfade_samples(&self) -> u64 {
        let numerator = u128::from(self.sample_rate_hz) * u128::from(self.crossfade_ms);
        let samples = (numerator / 1_000).max(1);
        match u64::try_from(samples) {
            Ok(v) => v,
            Err(_) => u64::MAX,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeartbeatSample {
    pub node_id: String,
    pub role: NodeRole,
    pub timestamp_ms: u64,
    pub sequence: u64,
    pub audio_block_jitter_us: u32,
    pub cpu_load_permille: u16,
    pub buffer_underruns: u32,
    pub active_cue_id: Option<String>,
}

impl HeartbeatSample {
    pub fn validate(&self) -> Result<(), RedundancyError> {
        if self.node_id.trim().is_empty() {
            return Err(RedundancyError::InvalidHeartbeat(
                "节点标识不能为空".to_string(),
            ));
        }
        if self.sequence == 0 {
            return Err(RedundancyError::InvalidHeartbeat(
                "心跳序号必须从 1 开始".to_string(),
            ));
        }
        if self.cpu_load_permille > 1_000 {
            return Err(RedundancyError::InvalidHeartbeat(
                "CPU 负载千分比不能超过 1000".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueManifest {
    pub cue_id: String,
    pub title: String,
    pub sample_rate_hz: u32,
    pub bit_depth: u16,
    pub channel_count: u16,
    pub frame_count: u64,
    pub checksum_hex: String,
    pub required_tracks: BTreeSet<String>,
    pub preloaded_tracks: BTreeSet<String>,
    pub latency_samples: u32,
    pub tempo_bpm_milli: u32,
}

impl CueManifest {
    pub fn validate(&self, expected_sample_rate_hz: u32) -> Result<(), RedundancyError> {
        let cue_id = self.cue_id.trim();
        if cue_id.is_empty() {
            return Err(RedundancyError::CueValidationFailed {
                cue_id: String::new(),
                reason: "Cue 标识不能为空".to_string(),
            });
        }
        if self.title.trim().is_empty() {
            return Err(RedundancyError::CueValidationFailed {
                cue_id: cue_id.to_string(),
                reason: "Cue 标题不能为空".to_string(),
            });
        }
        if self.sample_rate_hz != expected_sample_rate_hz {
            return Err(RedundancyError::CueValidationFailed {
                cue_id: cue_id.to_string(),
                reason: format!(
                    "采样率不匹配：Cue 为 {} Hz，引擎要求 {} Hz",
                    self.sample_rate_hz, expected_sample_rate_hz
                ),
            });
        }
        if !matches!(self.bit_depth, 16 | 24 | 32) {
            return Err(RedundancyError::CueValidationFailed {
                cue_id: cue_id.to_string(),
                reason: format!("不支持的位深：{} bit", self.bit_depth),
            });
        }
        if self.channel_count == 0 {
            return Err(RedundancyError::CueValidationFailed {
                cue_id: cue_id.to_string(),
                reason: "声道数必须大于 0".to_string(),
            });
        }
        if self.frame_count == 0 {
            return Err(RedundancyError::CueValidationFailed {
                cue_id: cue_id.to_string(),
                reason: "音频帧数必须大于 0".to_string(),
            });
        }
        if !is_valid_hex_checksum(&self.checksum_hex) {
            return Err(RedundancyError::CueValidationFailed {
                cue_id: cue_id.to_string(),
                reason: "校验和必须为 16 位或 64 位十六进制字符串".to_string(),
            });
        }
        if self.tempo_bpm_milli < 20_000 || self.tempo_bpm_milli > 400_000 {
            return Err(RedundancyError::CueValidationFailed {
                cue_id: cue_id.to_string(),
                reason: format!(
                    "速度 BPM 千倍值越界：{}，需位于 20000 至 400000 之间",
                    self.tempo_bpm_milli
                ),
            });
        }
        let missing: Vec<String> = self
            .required_tracks
            .difference(&self.preloaded_tracks)
            .cloned()
            .collect();
        if !missing.is_empty() {
            return Err(RedundancyError::CueValidationFailed {
                cue_id: cue_id.to_string(),
                reason: format!("缺少必需预加载音轨：{}", missing.join("、")),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeStatus {
    pub node_id: String,
    pub role: NodeRole,
    pub health: NodeHealthState,
    pub last_heartbeat_ms: Option<u64>,
    pub last_sequence: u64,
    pub last_jitter_us: u32,
    pub last_cpu_permille: u16,
    pub last_underruns: u32,
    pub consecutive_fault_ticks: u32,
    pub consecutive_recovery_ticks: u32,
    pub active_cue_id: Option<String>,
    pub preloaded_cues: BTreeMap<String, CueManifest>,
}

impl NodeStatus {
    pub fn new(node_id: impl Into<String>, role: NodeRole) -> Self {
        Self {
            node_id: node_id.into(),
            role,
            health: NodeHealthState::Offline,
            last_heartbeat_ms: None,
            last_sequence: 0,
            last_jitter_us: 0,
            last_cpu_permille: 0,
            last_underruns: 0,
            consecutive_fault_ticks: 0,
            consecutive_recovery_ticks: 0,
            active_cue_id: None,
            preloaded_cues: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SwitchoverTransaction {
    pub tx_id: u64,
    pub from_role: NodeRole,
    pub to_role: NodeRole,
    pub target_cue_id: String,
    pub reason: SwitchoverReason,
    pub started_at_ms: u64,
    pub crossfade_ms: u64,
    pub crossfade_samples: u64,
    pub progress_samples: u64,
    pub curve: CrossfadeCurve,
    pub phase: TransactionPhase,
    pub outgoing_gain: f64,
    pub incoming_gain: f64,
}

impl SwitchoverTransaction {
    pub fn progress_ratio(&self) -> f64 {
        if self.crossfade_samples == 0 {
            return 1.0;
        }
        (self.progress_samples as f64 / self.crossfade_samples as f64).clamp(0.0, 1.0)
    }

    pub fn is_crossfade_complete(&self) -> bool {
        self.progress_samples >= self.crossfade_samples
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditEntry {
    pub seq: u64,
    pub timestamp_ms: u64,
    pub kind: AuditEventKind,
    pub state_before: FsmState,
    pub state_after: FsmState,
    pub actor_role: NodeRole,
    pub tx_id: Option<u64>,
    pub cue_id: Option<String>,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditSummary {
    pub total_events: usize,
    pub failover_count: u64,
    pub manual_switch_count: u64,
    pub scene_switch_count: u64,
    pub rollback_count: u64,
    pub timeout_count: u64,
    pub rejected_cue_count: u64,
    pub last_state: FsmState,
    pub last_seq: u64,
    pub digest_fnv1a64: u64,
    pub digest_hex: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TickDecision {
    NoChange,
    SuppressedByHysteresis {
        role: NodeRole,
        current_count: u32,
        threshold: u32,
    },
    SuppressedByDwell {
        remaining_ms: u64,
    },
    SwitchoverPrepared {
        tx_id: u64,
        to_role: NodeRole,
        reason: SwitchoverReason,
    },
    EnteredSafeHold {
        reason: String,
    },
    RecoveredToHealthy {
        role: NodeRole,
    },
}

pub struct LiveRedundancyFsm {
    policy: FailoverPolicy,
    state: FsmState,
    active_role: NodeRole,
    primary: NodeStatus,
    standby: NodeStatus,
    active_tx: Option<SwitchoverTransaction>,
    last_clock_ms: u64,
    last_switch_ms: Option<u64>,
    next_tx_id: u64,
    next_audit_seq: u64,
    failover_count: u64,
    manual_switch_count: u64,
    scene_switch_count: u64,
    rollback_count: u64,
    timeout_count: u64,
    rejected_cue_count: u64,
    audit_log: VecDeque<AuditEntry>,
}

impl LiveRedundancyFsm {
    pub fn new(
        policy: FailoverPolicy,
        primary_node_id: impl Into<String>,
        standby_node_id: impl Into<String>,
    ) -> Result<Self, RedundancyError> {
        policy.validate()?;
        let primary_id = primary_node_id.into();
        let standby_id = standby_node_id.into();
        if primary_id.trim().is_empty() || standby_id.trim().is_empty() {
            return Err(RedundancyError::InvalidPolicy(
                "主机与备机节点标识均不能为空".to_string(),
            ));
        }
        if primary_id == standby_id {
            return Err(RedundancyError::InvalidPolicy(
                "主机与备机节点标识不能相同".to_string(),
            ));
        }
        Ok(Self {
            policy,
            state: FsmState::ActivePrimary,
            active_role: NodeRole::Primary,
            primary: NodeStatus::new(primary_id, NodeRole::Primary),
            standby: NodeStatus::new(standby_id, NodeRole::Standby),
            active_tx: None,
            last_clock_ms: 0,
            last_switch_ms: None,
            next_tx_id: 1,
            next_audit_seq: 1,
            failover_count: 0,
            manual_switch_count: 0,
            scene_switch_count: 0,
            rollback_count: 0,
            timeout_count: 0,
            rejected_cue_count: 0,
            audit_log: VecDeque::new(),
        })
    }

    pub fn policy(&self) -> &FailoverPolicy {
        &self.policy
    }

    pub fn state(&self) -> FsmState {
        self.state
    }

    pub fn active_role(&self) -> NodeRole {
        self.active_role
    }

    pub fn node_status(&self, role: NodeRole) -> &NodeStatus {
        match role {
            NodeRole::Primary => &self.primary,
            NodeRole::Standby => &self.standby,
        }
    }

    fn node_status_mut(&mut self, role: NodeRole) -> &mut NodeStatus {
        match role {
            NodeRole::Primary => &mut self.primary,
            NodeRole::Standby => &mut self.standby,
        }
    }

    pub fn active_transaction(&self) -> Option<&SwitchoverTransaction> {
        self.active_tx.as_ref()
    }

    pub fn audit_entries(&self) -> Vec<AuditEntry> {
        self.audit_log.iter().cloned().collect()
    }

    fn advance_clock(&mut self, now_ms: u64) -> Result<(), RedundancyError> {
        if now_ms < self.last_clock_ms {
            return Err(RedundancyError::NonMonotonicTimestamp {
                received_ms: now_ms,
                last_ms: self.last_clock_ms,
            });
        }
        self.last_clock_ms = now_ms;
        Ok(())
    }

    fn push_audit(
        &mut self,
        timestamp_ms: u64,
        kind: AuditEventKind,
        state_before: FsmState,
        state_after: FsmState,
        actor_role: NodeRole,
        tx_id: Option<u64>,
        cue_id: Option<String>,
        detail: String,
    ) {
        let entry = AuditEntry {
            seq: self.next_audit_seq,
            timestamp_ms,
            kind,
            state_before,
            state_after,
            actor_role,
            tx_id,
            cue_id,
            detail,
        };
        self.next_audit_seq = self.next_audit_seq.saturating_add(1);
        if self.audit_log.len() >= self.policy.audit_capacity {
            let _ = self.audit_log.pop_front();
        }
        self.audit_log.push_back(entry);
    }

    pub fn register_preloaded_cue(
        &mut self,
        role: NodeRole,
        manifest: CueManifest,
    ) -> Result<(), RedundancyError> {
        let cue_id = manifest.cue_id.clone();
        if let Err(err) = manifest.validate(self.policy.sample_rate_hz) {
            self.rejected_cue_count = self.rejected_cue_count.saturating_add(1);
            let current = self.state;
            let now_ms = self.last_clock_ms;
            self.push_audit(
                now_ms,
                AuditEventKind::CueValidationRejected,
                current,
                current,
                role,
                None,
                Some(cue_id),
                err.to_string(),
            );
            return Err(err);
        }
        let key = manifest.cue_id.clone();
        self.node_status_mut(role)
            .preloaded_cues
            .insert(key.clone(), manifest);
        let current = self.state;
        let now_ms = self.last_clock_ms;
        self.push_audit(
            now_ms,
            AuditEventKind::CueRegistered,
            current,
            current,
            role,
            None,
            Some(key.clone()),
            format!("{}完成场景 Cue [{}] 预加载校验", role.label(), key),
        );
        Ok(())
    }

    pub fn verify_cue_parity(&self, cue_id: &str) -> Result<(), RedundancyError> {
        let primary_cue = self.primary.preloaded_cues.get(cue_id).ok_or_else(|| {
            RedundancyError::CueNotPreloaded {
                role: NodeRole::Primary,
                cue_id: cue_id.to_string(),
            }
        })?;
        let standby_cue = self.standby.preloaded_cues.get(cue_id).ok_or_else(|| {
            RedundancyError::CueNotPreloaded {
                role: NodeRole::Standby,
                cue_id: cue_id.to_string(),
            }
        })?;
        if primary_cue.checksum_hex.to_ascii_lowercase()
            != standby_cue.checksum_hex.to_ascii_lowercase()
        {
            return Err(RedundancyError::CueParityMismatch {
                cue_id: cue_id.to_string(),
                primary_checksum: primary_cue.checksum_hex.clone(),
                standby_checksum: standby_cue.checksum_hex.clone(),
            });
        }
        Ok(())
    }

    pub fn ingest_heartbeat(&mut self, sample: HeartbeatSample) -> Result<(), RedundancyError> {
        sample.validate()?;
        self.advance_clock(sample.timestamp_ms)?;

        let expected_node_id = self.node_status(sample.role).node_id.clone();
        if sample.node_id != expected_node_id {
            return Err(RedundancyError::UnknownNode {
                node_id: sample.node_id,
            });
        }

        let last_seq = self.node_status(sample.role).last_sequence;
        if sample.sequence <= last_seq {
            return Err(RedundancyError::StaleHeartbeatSequence {
                node_id: sample.node_id,
                received: sample.sequence,
                last_seen: last_seq,
            });
        }

        let is_degraded = sample.audio_block_jitter_us > self.policy.degraded_jitter_us
            || sample.cpu_load_permille > self.policy.degraded_cpu_permille
            || sample.buffer_underruns >= self.policy.max_underruns_before_degraded;

        let recover_threshold = self.policy.hysteresis_recover_threshold;
        let fail_threshold = self.policy.hysteresis_fail_threshold;
        let mut recovered = false;
        let mut became_degraded = false;
        let prev_health: NodeHealthState;

        {
            let node = self.node_status_mut(sample.role);
            prev_health = node.health;
            let is_initial_online =
                prev_health == NodeHealthState::Offline && node.last_heartbeat_ms.is_none();
            node.last_heartbeat_ms = Some(sample.timestamp_ms);
            node.last_sequence = sample.sequence;
            node.last_jitter_us = sample.audio_block_jitter_us;
            node.last_cpu_permille = sample.cpu_load_permille;
            node.last_underruns = sample.buffer_underruns;
            node.active_cue_id = sample.active_cue_id.clone();

            if is_degraded {
                node.consecutive_fault_ticks = node.consecutive_fault_ticks.saturating_add(1);
                node.consecutive_recovery_ticks = 0;
                if node.consecutive_fault_ticks >= fail_threshold {
                    node.health = NodeHealthState::Degraded;
                    if prev_health != NodeHealthState::Degraded {
                        became_degraded = true;
                    }
                }
            } else {
                node.consecutive_recovery_ticks = node.consecutive_recovery_ticks.saturating_add(1);
                if prev_health == NodeHealthState::Healthy
                    || is_initial_online
                    || node.consecutive_recovery_ticks >= recover_threshold
                {
                    if prev_health != NodeHealthState::Healthy {
                        recovered = true;
                    }
                    node.health = NodeHealthState::Healthy;
                    node.consecutive_fault_ticks = 0;
                }
            }
        }

        let current_state = self.state;
        if became_degraded {
            self.push_audit(
                sample.timestamp_ms,
                AuditEventKind::NodeDegraded,
                current_state,
                current_state,
                sample.role,
                None,
                sample.active_cue_id,
                format!(
                    "{}进入降级状态：抖动={}us，CPU={}/1000，欠载={}",
                    sample.role.label(),
                    sample.audio_block_jitter_us,
                    sample.cpu_load_permille,
                    sample.buffer_underruns
                ),
            );
        } else if recovered {
            let next_state = if current_state == FsmState::DegradedSingleNode
                && self.standby.health.is_usable()
            {
                match self.active_role {
                    NodeRole::Primary => FsmState::ActivePrimary,
                    NodeRole::Standby => FsmState::ActiveStandby,
                }
            } else {
                current_state
            };
            self.state = next_state;
            self.push_audit(
                sample.timestamp_ms,
                AuditEventKind::NodeRecovered,
                current_state,
                next_state,
                sample.role,
                None,
                sample.active_cue_id,
                format!("{}已通过滞回确认恢复健康", sample.role.label()),
            );
        } else {
            self.push_audit(
                sample.timestamp_ms,
                AuditEventKind::HeartbeatAccepted,
                current_state,
                current_state,
                sample.role,
                None,
                sample.active_cue_id,
                format!(
                    "{}心跳正常接收：序号={}",
                    sample.role.label(),
                    sample.sequence
                ),
            );
        }

        Ok(())
    }

    pub fn evaluate_tick(
        &mut self,
        now_ms: u64,
        curve: CrossfadeCurve,
    ) -> Result<TickDecision, RedundancyError> {
        self.advance_clock(now_ms)?;

        self.check_timeout_for(NodeRole::Primary, now_ms);
        self.check_timeout_for(NodeRole::Standby, now_ms);

        if self.active_tx.is_some() {
            return Ok(TickDecision::NoChange);
        }

        let active_health = self.node_status(self.active_role).health;
        let peer_role = self.active_role.opposite();
        let peer_health = self.node_status(peer_role).health;

        if active_health == NodeHealthState::Healthy {
            if self.state == FsmState::DegradedSingleNode && peer_health.is_usable() {
                let before = self.state;
                let after = match self.active_role {
                    NodeRole::Primary => FsmState::ActivePrimary,
                    NodeRole::Standby => FsmState::ActiveStandby,
                };
                self.state = after;
                self.push_audit(
                    now_ms,
                    AuditEventKind::NodeRecovered,
                    before,
                    after,
                    peer_role,
                    None,
                    self.node_status(self.active_role).active_cue_id.clone(),
                    "主备双节点恢复可用状态".to_string(),
                );
                return Ok(TickDecision::RecoveredToHealthy { role: peer_role });
            }
            if !peer_health.is_usable() && self.state != FsmState::DegradedSingleNode {
                let before = self.state;
                self.state = FsmState::DegradedSingleNode;
                self.push_audit(
                    now_ms,
                    AuditEventKind::HeartbeatTimeout,
                    before,
                    FsmState::DegradedSingleNode,
                    peer_role,
                    None,
                    self.node_status(self.active_role).active_cue_id.clone(),
                    format!("{}不可用，系统切入单机降级运行", peer_role.label()),
                );
            }
            return Ok(TickDecision::NoChange);
        }

        let fault_ticks = self.node_status(self.active_role).consecutive_fault_ticks;
        if fault_ticks < self.policy.hysteresis_fail_threshold {
            let before = self.state;
            self.push_audit(
                now_ms,
                AuditEventKind::HysteresisSuppressed,
                before,
                before,
                self.active_role,
                None,
                self.node_status(self.active_role).active_cue_id.clone(),
                format!(
                    "{}异常计数 {}/{} 未达滞回阈值，抑制切换",
                    self.active_role.label(),
                    fault_ticks,
                    self.policy.hysteresis_fail_threshold
                ),
            );
            return Ok(TickDecision::SuppressedByHysteresis {
                role: self.active_role,
                current_count: fault_ticks,
                threshold: self.policy.hysteresis_fail_threshold,
            });
        }

        if !peer_health.is_usable() {
            if self.state != FsmState::SafeHold {
                let before = self.state;
                self.state = FsmState::SafeHold;
                let msg = "主备双节点均不可用，进入安全保持静音保护状态".to_string();
                self.push_audit(
                    now_ms,
                    AuditEventKind::EnteredSafeHold,
                    before,
                    FsmState::SafeHold,
                    self.active_role,
                    None,
                    None,
                    msg.clone(),
                );
                return Ok(TickDecision::EnteredSafeHold { reason: msg });
            }
            return Ok(TickDecision::NoChange);
        }

        if let Some(last_switch) = self.last_switch_ms {
            let elapsed = now_ms.saturating_sub(last_switch);
            if elapsed < self.policy.min_switch_dwell_ms {
                let remaining_ms = self.policy.min_switch_dwell_ms.saturating_sub(elapsed);
                let before = self.state;
                self.push_audit(
                    now_ms,
                    AuditEventKind::DwellSuppressed,
                    before,
                    before,
                    self.active_role,
                    None,
                    None,
                    format!("防抖驻留时间未满，剩余 {} 毫秒，暂缓切换", remaining_ms),
                );
                return Ok(TickDecision::SuppressedByDwell { remaining_ms });
            }
        }

        let cue_id = match self
            .node_status(self.active_role)
            .active_cue_id
            .clone()
            .or_else(|| self.node_status(peer_role).active_cue_id.clone())
        {
            Some(id) => id,
            None => String::new(),
        };
        let reason = match active_health {
            NodeHealthState::TimedOut | NodeHealthState::Offline => {
                SwitchoverReason::HeartbeatTimeout
            }
            NodeHealthState::Degraded => SwitchoverReason::NodeDegraded,
            NodeHealthState::Healthy => SwitchoverReason::ManualFailover,
        };

        let tx_id =
            self.prepare_switchover_tx_internal(peer_role, &cue_id, reason, now_ms, curve, false)?;
        Ok(TickDecision::SwitchoverPrepared {
            tx_id,
            to_role: peer_role,
            reason,
        })
    }

    fn check_timeout_for(&mut self, role: NodeRole, now_ms: u64) {
        let timeout_ms = self.policy.heartbeat_timeout_ms;
        let mut newly_timed_out = false;
        let mut elapsed_ms = 0u64;
        {
            let node = self.node_status_mut(role);
            if let Some(last_ms) = node.last_heartbeat_ms {
                elapsed_ms = now_ms.saturating_sub(last_ms);
                if elapsed_ms >= timeout_ms {
                    node.consecutive_fault_ticks = node.consecutive_fault_ticks.saturating_add(1);
                    node.consecutive_recovery_ticks = 0;
                    if node.health != NodeHealthState::TimedOut {
                        node.health = NodeHealthState::TimedOut;
                        newly_timed_out = true;
                    }
                }
            }
        }
        if newly_timed_out {
            self.timeout_count = self.timeout_count.saturating_add(1);
            let current = self.state;
            self.push_audit(
                now_ms,
                AuditEventKind::HeartbeatTimeout,
                current,
                current,
                role,
                None,
                self.node_status(role).active_cue_id.clone(),
                format!(
                    "{}心跳超时：距上次心跳 {} 毫秒（阈值 {} 毫秒）",
                    role.label(),
                    elapsed_ms,
                    timeout_ms
                ),
            );
        }
    }

    pub fn begin_switchover_tx(
        &mut self,
        target_role: NodeRole,
        target_cue_id: &str,
        reason: SwitchoverReason,
        now_ms: u64,
        curve: CrossfadeCurve,
    ) -> Result<u64, RedundancyError> {
        self.advance_clock(now_ms)?;
        self.prepare_switchover_tx_internal(target_role, target_cue_id, reason, now_ms, curve, true)
    }

    fn prepare_switchover_tx_internal(
        &mut self,
        target_role: NodeRole,
        target_cue_id: &str,
        reason: SwitchoverReason,
        now_ms: u64,
        curve: CrossfadeCurve,
        enforce_dwell: bool,
    ) -> Result<u64, RedundancyError> {
        if let Some(existing) = &self.active_tx {
            return Err(RedundancyError::TransactionAlreadyActive {
                tx_id: existing.tx_id,
            });
        }
        if enforce_dwell && let Some(last_switch) = self.last_switch_ms {
            let elapsed = now_ms.saturating_sub(last_switch);
            if elapsed < self.policy.min_switch_dwell_ms {
                return Err(RedundancyError::DwellTimeNotElapsed {
                    remaining_ms: self.policy.min_switch_dwell_ms.saturating_sub(elapsed),
                });
            }
        }
        let target_health = self.node_status(target_role).health;
        if !target_health.is_usable() {
            return Err(RedundancyError::TargetNodeUnavailable {
                role: target_role,
                health: target_health,
            });
        }
        if !target_cue_id.is_empty() {
            if !self
                .node_status(target_role)
                .preloaded_cues
                .contains_key(target_cue_id)
            {
                return Err(RedundancyError::CueNotPreloaded {
                    role: target_role,
                    cue_id: target_cue_id.to_string(),
                });
            }
            if self.node_status(self.active_role).health.is_usable()
                && target_role != self.active_role
            {
                self.verify_cue_parity(target_cue_id)?;
            }
        }

        let tx_id = self.next_tx_id;
        self.next_tx_id = self.next_tx_id.saturating_add(1);
        let crossfade_samples = self.policy.crossfade_samples();
        let (outgoing_gain, incoming_gain) = curve.gain_pair(0.0);

        let before = self.state;
        self.state = FsmState::PreparingSwitchover;
        self.active_tx = Some(SwitchoverTransaction {
            tx_id,
            from_role: self.active_role,
            to_role: target_role,
            target_cue_id: target_cue_id.to_string(),
            reason,
            started_at_ms: now_ms,
            crossfade_ms: self.policy.crossfade_ms,
            crossfade_samples,
            progress_samples: 0,
            curve,
            phase: TransactionPhase::PreValidated,
            outgoing_gain,
            incoming_gain,
        });

        self.push_audit(
            now_ms,
            AuditEventKind::SwitchoverPrepared,
            before,
            FsmState::PreparingSwitchover,
            target_role,
            Some(tx_id),
            if target_cue_id.is_empty() {
                None
            } else {
                Some(target_cue_id.to_string())
            },
            format!(
                "已创建零爆音切换事务 #{}：{} -> {}（原因：{}）",
                tx_id,
                self.active_role.label(),
                target_role.label(),
                reason.label()
            ),
        );
        Ok(tx_id)
    }

    pub fn arm_dual_buffers(&mut self, now_ms: u64) -> Result<(), RedundancyError> {
        self.advance_clock(now_ms)?;
        let tx = self
            .active_tx
            .as_mut()
            .ok_or(RedundancyError::NoActiveTransaction)?;
        if tx.phase != TransactionPhase::PreValidated {
            return Err(RedundancyError::InvalidTransactionPhase {
                expected: TransactionPhase::PreValidated,
                actual: tx.phase,
            });
        }
        tx.phase = TransactionPhase::DualArmed;
        Ok(())
    }

    pub fn start_crossfade(&mut self, now_ms: u64) -> Result<(), RedundancyError> {
        self.advance_clock(now_ms)?;
        let (tx_id, to_role, cue_id) = {
            let tx = self
                .active_tx
                .as_mut()
                .ok_or(RedundancyError::NoActiveTransaction)?;
            if tx.phase != TransactionPhase::DualArmed {
                return Err(RedundancyError::InvalidTransactionPhase {
                    expected: TransactionPhase::DualArmed,
                    actual: tx.phase,
                });
            }
            tx.phase = TransactionPhase::Crossfading;
            let (out_g, in_g) = tx.curve.gain_pair(0.0);
            tx.outgoing_gain = out_g;
            tx.incoming_gain = in_g;
            (tx.tx_id, tx.to_role, tx.target_cue_id.clone())
        };
        let before = self.state;
        self.state = FsmState::Crossfading;
        self.push_audit(
            now_ms,
            AuditEventKind::SwitchoverStarted,
            before,
            FsmState::Crossfading,
            to_role,
            Some(tx_id),
            if cue_id.is_empty() {
                None
            } else {
                Some(cue_id)
            },
            format!("事务 #{} 开始无爆音交叉淡变", tx_id),
        );
        Ok(())
    }

    pub fn advance_crossfade(&mut self, delta_samples: u64) -> Result<(f64, f64), RedundancyError> {
        let tx = self
            .active_tx
            .as_mut()
            .ok_or(RedundancyError::NoActiveTransaction)?;
        if tx.phase != TransactionPhase::Crossfading {
            return Err(RedundancyError::InvalidTransactionPhase {
                expected: TransactionPhase::Crossfading,
                actual: tx.phase,
            });
        }
        tx.progress_samples = tx
            .progress_samples
            .saturating_add(delta_samples)
            .min(tx.crossfade_samples);
        let ratio = tx.progress_ratio();
        let (out_g, in_g) = tx.curve.gain_pair(ratio);
        tx.outgoing_gain = out_g;
        tx.incoming_gain = in_g;
        Ok((out_g, in_g))
    }

    pub fn commit_switchover_tx(&mut self, now_ms: u64) -> Result<NodeRole, RedundancyError> {
        self.advance_clock(now_ms)?;
        let tx = self
            .active_tx
            .as_ref()
            .ok_or(RedundancyError::NoActiveTransaction)?;
        if tx.phase != TransactionPhase::Crossfading {
            return Err(RedundancyError::InvalidTransactionPhase {
                expected: TransactionPhase::Crossfading,
                actual: tx.phase,
            });
        }
        if !tx.is_crossfade_complete() {
            return Err(RedundancyError::CrossfadeIncomplete {
                progress_samples: tx.progress_samples,
                total_samples: tx.crossfade_samples,
            });
        }

        let mut committed_tx = match self.active_tx.take() {
            Some(val) => val,
            None => return Err(RedundancyError::NoActiveTransaction),
        };
        committed_tx.phase = TransactionPhase::Committed;

        let before = self.state;
        self.active_role = committed_tx.to_role;
        self.last_switch_ms = Some(now_ms);
        if !committed_tx.target_cue_id.is_empty() {
            self.node_status_mut(self.active_role).active_cue_id =
                Some(committed_tx.target_cue_id.clone());
        }

        let peer_usable = self
            .node_status(self.active_role.opposite())
            .health
            .is_usable();
        self.state = if !peer_usable {
            FsmState::DegradedSingleNode
        } else {
            match self.active_role {
                NodeRole::Primary => FsmState::ActivePrimary,
                NodeRole::Standby => FsmState::ActiveStandby,
            }
        };

        match committed_tx.reason {
            SwitchoverReason::HeartbeatTimeout | SwitchoverReason::NodeDegraded => {
                self.failover_count = self.failover_count.saturating_add(1);
            }
            SwitchoverReason::ManualFailover | SwitchoverReason::Failback => {
                self.manual_switch_count = self.manual_switch_count.saturating_add(1);
            }
            SwitchoverReason::SceneChange => {
                self.scene_switch_count = self.scene_switch_count.saturating_add(1);
            }
        }

        let after = self.state;
        self.push_audit(
            now_ms,
            AuditEventKind::SwitchoverCommitted,
            before,
            after,
            self.active_role,
            Some(committed_tx.tx_id),
            if committed_tx.target_cue_id.is_empty() {
                None
            } else {
                Some(committed_tx.target_cue_id)
            },
            format!(
                "事务 #{} 已提交，当前承载节点切换为{}",
                committed_tx.tx_id,
                self.active_role.label()
            ),
        );
        Ok(self.active_role)
    }

    pub fn rollback_switchover_tx(
        &mut self,
        now_ms: u64,
        reason: &str,
    ) -> Result<NodeRole, RedundancyError> {
        self.advance_clock(now_ms)?;
        let mut aborted_tx = match self.active_tx.take() {
            Some(val) => val,
            None => return Err(RedundancyError::NoActiveTransaction),
        };
        aborted_tx.phase = TransactionPhase::RolledBack;
        self.rollback_count = self.rollback_count.saturating_add(1);

        let before = self.state;
        let peer_usable = self
            .node_status(self.active_role.opposite())
            .health
            .is_usable();
        self.state = if !self.node_status(self.active_role).health.is_usable() && !peer_usable {
            FsmState::SafeHold
        } else if !peer_usable {
            FsmState::DegradedSingleNode
        } else {
            match self.active_role {
                NodeRole::Primary => FsmState::ActivePrimary,
                NodeRole::Standby => FsmState::ActiveStandby,
            }
        };
        let after = self.state;
        self.push_audit(
            now_ms,
            AuditEventKind::SwitchoverRolledBack,
            before,
            after,
            self.active_role,
            Some(aborted_tx.tx_id),
            if aborted_tx.target_cue_id.is_empty() {
                None
            } else {
                Some(aborted_tx.target_cue_id)
            },
            format!(
                "事务 #{} 已安全回滚，保持{}继续承载：{}",
                aborted_tx.tx_id,
                self.active_role.label(),
                reason
            ),
        );
        Ok(self.active_role)
    }

    pub fn audit_summary(&self) -> AuditSummary {
        let mut hash = FNV1A_64_OFFSET_BASIS;
        for entry in &self.audit_log {
            hash = fnv1a_update_u64(hash, entry.seq);
            hash = fnv1a_update_u64(hash, entry.timestamp_ms);
            hash = fnv1a_update_u8(hash, entry.kind.code());
            hash = fnv1a_update_u8(hash, entry.state_before.code());
            hash = fnv1a_update_u8(hash, entry.state_after.code());
            hash = fnv1a_update_u8(hash, entry.actor_role.code());
            match entry.tx_id {
                Some(id) => {
                    hash = fnv1a_update_u8(hash, 1);
                    hash = fnv1a_update_u64(hash, id);
                }
                None => hash = fnv1a_update_u8(hash, 0),
            }
            match &entry.cue_id {
                Some(cue) => {
                    hash = fnv1a_update_u8(hash, 1);
                    hash = fnv1a_update_str(hash, cue);
                }
                None => hash = fnv1a_update_u8(hash, 0),
            }
            hash = fnv1a_update_str(hash, &entry.detail);
        }

        let last_seq = match self.audit_log.back() {
            Some(e) => e.seq,
            None => 0,
        };
        AuditSummary {
            total_events: self.audit_log.len(),
            failover_count: self.failover_count,
            manual_switch_count: self.manual_switch_count,
            scene_switch_count: self.scene_switch_count,
            rollback_count: self.rollback_count,
            timeout_count: self.timeout_count,
            rejected_cue_count: self.rejected_cue_count,
            last_state: self.state,
            last_seq,
            digest_fnv1a64: hash,
            digest_hex: format!("{:016x}", hash),
        }
    }

    pub fn export_canonical_digest(&self) -> String {
        self.audit_summary().digest_hex
    }

    pub fn transaction_phase_code(phase: TransactionPhase) -> u8 {
        phase.code()
    }

    pub fn crossfade_curve_code(curve: CrossfadeCurve) -> u8 {
        curve.code()
    }
}

fn is_valid_hex_checksum(value: &str) -> bool {
    let trimmed = value.trim();
    (trimmed.len() == 16 || trimmed.len() == 64) && trimmed.bytes().all(|b| b.is_ascii_hexdigit())
}

fn fnv1a_update_u8(mut hash: u64, byte: u8) -> u64 {
    hash ^= u64::from(byte);
    hash.wrapping_mul(FNV1A_64_PRIME)
}

fn fnv1a_update_u64(mut hash: u64, value: u64) -> u64 {
    for b in value.to_le_bytes() {
        hash = fnv1a_update_u8(hash, b);
    }
    hash
}

fn fnv1a_update_str(mut hash: u64, text: &str) -> u64 {
    hash = fnv1a_update_u64(hash, text.len() as u64);
    for b in text.as_bytes() {
        hash = fnv1a_update_u8(hash, *b);
    }
    hash
}

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NodeRole {
    Primary,
    Standby,
}

impl NodeRole {
    pub fn peer(self) -> Self {
        match self {
            Self::Primary => Self::Standby,
            Self::Standby => Self::Primary,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Primary => "主控节点",
            Self::Standby => "热备节点",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HealthGrade {
    Offline,
    Critical,
    Degraded,
    Optimal,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FailoverError {
    InvalidConfig(String),
    InvalidSample(String),
    StaleEpoch {
        sender: NodeRole,
        packet_epoch: u64,
        current_epoch: u64,
    },
    UnexpectedFutureEpoch {
        sender: NodeRole,
        packet_epoch: u64,
        current_epoch: u64,
    },
    SplitBrainConflict {
        sender: NodeRole,
        active_role: NodeRole,
        epoch: u64,
    },
    StaleSequence {
        sender: NodeRole,
        received: u64,
        last_seen: u64,
    },
    TimestampRegression {
        now_ms: u64,
        last_ms: u64,
    },
    EpochOverflow,
    ManualLockActive {
        locked_role: NodeRole,
        operator: String,
    },
    SwitchoverAlreadyInProgress,
    SameTargetRole(NodeRole),
    StandbyUnavailable {
        target: NodeRole,
        grade: HealthGrade,
    },
    EmptyOperatorOrReason,
    NotLocked,
}

impl fmt::Display for FailoverError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(msg) => write!(f, "热备规范配置无效：{msg}"),
            Self::InvalidSample(msg) => write!(f, "节点健康采样数据无效：{msg}"),
            Self::StaleEpoch {
                sender,
                packet_epoch,
                current_epoch,
            } => write!(
                f,
                "拒绝过期纪元心跳：{}上报纪元 {} 低于当前纪元 {}，已触发防脑裂拦截",
                sender.label(),
                packet_epoch,
                current_epoch
            ),
            Self::UnexpectedFutureEpoch {
                sender,
                packet_epoch,
                current_epoch,
            } => write!(
                f,
                "拒绝异常超前纪元：{}上报纪元 {} 高于当前仲裁纪元 {}",
                sender.label(),
                packet_epoch,
                current_epoch
            ),
            Self::SplitBrainConflict {
                sender,
                active_role,
                epoch,
            } => write!(
                f,
                "检测到双主脑裂冲突：{}在纪元 {} 声明主控权，与当前主控{}冲突",
                sender.label(),
                epoch,
                active_role.label()
            ),
            Self::StaleSequence {
                sender,
                received,
                last_seen,
            } => write!(
                f,
                "丢弃乱序或重复心跳：{}序列号 {} 未大于已确认序列号 {}",
                sender.label(),
                received,
                last_seen
            ),
            Self::TimestampRegression { now_ms, last_ms } => {
                write!(
                    f,
                    "系统单调时钟回退：当前 {} 毫秒早于上次 {} 毫秒",
                    now_ms, last_ms
                )
            }
            Self::EpochOverflow => write!(f, "单调纪元计数器溢出，无法继续递增"),
            Self::ManualLockActive {
                locked_role,
                operator,
            } => write!(
                f,
                "主控已被操作员「{}」人工锁定在{}，禁止未授权切换",
                operator,
                locked_role.label()
            ),
            Self::SwitchoverAlreadyInProgress => {
                write!(f, "当前正处于静音保护窗口切换流程中，拒绝并发切机请求")
            }
            Self::SameTargetRole(role) => {
                write!(f, "目标节点与当前主控相同，无需切换至{}", role.label())
            }
            Self::StandbyUnavailable { target, grade } => write!(
                f,
                "目标节点{}当前健康等级为 {:?}，不满足无感切机就绪条件",
                target.label(),
                grade
            ),
            Self::EmptyOperatorOrReason => {
                write!(f, "人工锁定或强制切机必须提供非空操作员标识与变更原因")
            }
            Self::NotLocked => write!(f, "当前未处于人工锁定主控状态，无需解锁"),
        }
    }
}

impl Error for FailoverError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HealthScoreConfig {
    pub cpu_weight_permille: u16,
    pub headroom_weight_permille: u16,
    pub link_weight_permille: u16,
    pub underrun_penalty_per_event: u16,
    pub max_underrun_penalty: u16,
    pub clock_drift_limit_us: u32,
    pub clock_drift_max_penalty: u16,
    pub jitter_penalty_threshold_ms: u32,
    pub jitter_max_penalty: u16,
    pub optimal_threshold: u16,
    pub degraded_threshold: u16,
    pub critical_threshold: u16,
    pub failover_trigger_score: u16,
    pub standby_min_ready_score: u16,
    pub failover_advantage_margin: u16,
}

impl Default for HealthScoreConfig {
    fn default() -> Self {
        Self {
            cpu_weight_permille: 250,
            headroom_weight_permille: 250,
            link_weight_permille: 200,
            underrun_penalty_per_event: 60,
            max_underrun_penalty: 180,
            clock_drift_limit_us: 500,
            clock_drift_max_penalty: 120,
            jitter_penalty_threshold_ms: 20,
            jitter_max_penalty: 100,
            optimal_threshold: 850,
            degraded_threshold: 650,
            critical_threshold: 400,
            failover_trigger_score: 500,
            standby_min_ready_score: 700,
            failover_advantage_margin: 120,
        }
    }
}

impl HealthScoreConfig {
    pub fn validate(&self) -> Result<(), FailoverError> {
        let base_weights = u32::from(self.cpu_weight_permille)
            + u32::from(self.headroom_weight_permille)
            + u32::from(self.link_weight_permille);
        if base_weights == 0 || base_weights > 1000 {
            return Err(FailoverError::InvalidConfig(
                "基础健康权重总和必须在 1 至 1000 千分比之间".to_string(),
            ));
        }
        if self.clock_drift_limit_us == 0 {
            return Err(FailoverError::InvalidConfig(
                "时钟漂移上限必须大于 0 微秒".to_string(),
            ));
        }
        if !(self.critical_threshold < self.degraded_threshold
            && self.degraded_threshold < self.optimal_threshold
            && self.optimal_threshold <= 1000)
        {
            return Err(FailoverError::InvalidConfig(
                "健康等级阈值必须满足 危急 < 降级 < 优良 <= 1000".to_string(),
            ));
        }
        if self.failover_trigger_score > 1000 || self.standby_min_ready_score > 1000 {
            return Err(FailoverError::InvalidConfig(
                "切机触发分与备机就绪分不得超过 1000".to_string(),
            ));
        }
        if self.standby_min_ready_score <= self.failover_trigger_score {
            return Err(FailoverError::InvalidConfig(
                "备机最低就绪分必须高于主机切机触发分".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeartbeatConfig {
    pub interval_ms: u64,
    pub timeout_ms: u64,
    pub jitter_tolerance_ms: u64,
    pub consecutive_misses_threshold: u32,
    pub recovery_consecutive_beats: u32,
}

impl Default for HeartbeatConfig {
    fn default() -> Self {
        Self {
            interval_ms: 50,
            timeout_ms: 150,
            jitter_tolerance_ms: 40,
            consecutive_misses_threshold: 3,
            recovery_consecutive_beats: 4,
        }
    }
}

impl HeartbeatConfig {
    pub fn validate(&self) -> Result<(), FailoverError> {
        if self.interval_ms == 0 {
            return Err(FailoverError::InvalidConfig(
                "心跳发送周期必须大于 0 毫秒".to_string(),
            ));
        }
        if self.timeout_ms < self.interval_ms {
            return Err(FailoverError::InvalidConfig(
                "心跳超时阈值不得小于心跳发送周期".to_string(),
            ));
        }
        if self.consecutive_misses_threshold == 0 {
            return Err(FailoverError::InvalidConfig(
                "连续丢失心跳阈值必须至少为 1".to_string(),
            ));
        }
        if self.recovery_consecutive_beats == 0 {
            return Err(FailoverError::InvalidConfig(
                "节点恢复所需的连续正常心跳数必须至少为 1".to_string(),
            ));
        }
        Ok(())
    }

    pub fn effective_timeout_ms(&self) -> u64 {
        self.timeout_ms.saturating_add(self.jitter_tolerance_ms)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MuteGuardConfig {
    pub pre_mute_fade_ms: u64,
    pub mute_hold_ms: u64,
    pub post_unmute_fade_ms: u64,
    pub switch_cooldown_ms: u64,
    pub allow_emergency_bypass_cooldown: bool,
}

impl Default for MuteGuardConfig {
    fn default() -> Self {
        Self {
            pre_mute_fade_ms: 15,
            mute_hold_ms: 20,
            post_unmute_fade_ms: 15,
            switch_cooldown_ms: 3000,
            allow_emergency_bypass_cooldown: true,
        }
    }
}

impl MuteGuardConfig {
    pub fn validate(&self) -> Result<(), FailoverError> {
        if self.mute_hold_ms == 0 {
            return Err(FailoverError::InvalidConfig(
                "静音保护保持窗口必须大于 0 毫秒以防止切机爆音".to_string(),
            ));
        }
        if self.pre_mute_fade_ms == 0 || self.post_unmute_fade_ms == 0 {
            return Err(FailoverError::InvalidConfig(
                "切前淡出与切后淡入时间均须大于 0 毫秒".to_string(),
            ));
        }
        Ok(())
    }

    pub fn total_window_ms(&self) -> u64 {
        self.pre_mute_fade_ms
            .saturating_add(self.mute_hold_ms)
            .saturating_add(self.post_unmute_fade_ms)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FailoverSpecConfig {
    pub health: HealthScoreConfig,
    pub heartbeat: HeartbeatConfig,
    pub mute_guard: MuteGuardConfig,
    pub max_audit_entries: usize,
}

impl Default for FailoverSpecConfig {
    fn default() -> Self {
        Self {
            health: HealthScoreConfig::default(),
            heartbeat: HeartbeatConfig::default(),
            mute_guard: MuteGuardConfig::default(),
            max_audit_entries: 256,
        }
    }
}

impl FailoverSpecConfig {
    pub fn validate(&self) -> Result<(), FailoverError> {
        self.health.validate()?;
        self.heartbeat.validate()?;
        self.mute_guard.validate()?;
        if self.max_audit_entries == 0 {
            return Err(FailoverError::InvalidConfig(
                "审计日志最大保留条数必须大于 0".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeHealthSample {
    pub cpu_load_permille: u16,
    pub dsp_headroom_permille: u16,
    pub link_loss_permille: u16,
    pub audio_buffer_underruns: u32,
    pub clock_drift_us: u32,
    pub heartbeat_jitter_ms: u32,
}

impl NodeHealthSample {
    pub fn validate(&self) -> Result<(), FailoverError> {
        if self.cpu_load_permille > 1000 {
            return Err(FailoverError::InvalidSample(
                "处理器负载千分比不得超过 1000".to_string(),
            ));
        }
        if self.dsp_headroom_permille > 1000 {
            return Err(FailoverError::InvalidSample(
                "数字信号处理余量千分比不得超过 1000".to_string(),
            ));
        }
        if self.link_loss_permille > 1000 {
            return Err(FailoverError::InvalidSample(
                "同步链路丢包千分比不得超过 1000".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HealthScoreReport {
    pub score_permille: u16,
    pub grade: HealthGrade,
    pub cpu_penalty: u16,
    pub headroom_penalty: u16,
    pub link_penalty: u16,
    pub underrun_penalty: u16,
    pub clock_drift_penalty: u16,
    pub jitter_penalty: u16,
}

pub fn evaluate_node_health(
    sample: &NodeHealthSample,
    config: &HealthScoreConfig,
) -> Result<HealthScoreReport, FailoverError> {
    config.validate()?;
    sample.validate()?;

    let cpu_penalty = ((u32::from(sample.cpu_load_permille)
        * u32::from(config.cpu_weight_permille))
        / 1000) as u16;
    let headroom_deficit = 1000_u16.saturating_sub(sample.dsp_headroom_permille);
    let headroom_penalty =
        ((u32::from(headroom_deficit) * u32::from(config.headroom_weight_permille)) / 1000) as u16;
    let link_penalty = ((u32::from(sample.link_loss_permille)
        * u32::from(config.link_weight_permille))
        / 1000) as u16;

    let underrun_raw = sample
        .audio_buffer_underruns
        .saturating_mul(u32::from(config.underrun_penalty_per_event));
    let underrun_penalty = underrun_raw.min(u32::from(config.max_underrun_penalty)) as u16;

    let clamped_drift = sample.clock_drift_us.min(config.clock_drift_limit_us);
    let clock_drift_penalty = ((u64::from(clamped_drift)
        * u64::from(config.clock_drift_max_penalty))
        / u64::from(config.clock_drift_limit_us)) as u16;

    let jitter_penalty = if sample.heartbeat_jitter_ms <= config.jitter_penalty_threshold_ms {
        0
    } else {
        let excess = sample
            .heartbeat_jitter_ms
            .saturating_sub(config.jitter_penalty_threshold_ms);
        let denom = config.jitter_penalty_threshold_ms.max(1);
        let scaled = (u64::from(excess) * u64::from(config.jitter_max_penalty)) / u64::from(denom);
        scaled.min(u64::from(config.jitter_max_penalty)) as u16
    };

    let total_penalty = u32::from(cpu_penalty)
        + u32::from(headroom_penalty)
        + u32::from(link_penalty)
        + u32::from(underrun_penalty)
        + u32::from(clock_drift_penalty)
        + u32::from(jitter_penalty);
    let score_permille = 1000_u32.saturating_sub(total_penalty) as u16;

    let grade = if score_permille >= config.optimal_threshold {
        HealthGrade::Optimal
    } else if score_permille >= config.degraded_threshold {
        HealthGrade::Degraded
    } else if score_permille >= config.critical_threshold {
        HealthGrade::Critical
    } else {
        HealthGrade::Offline
    };

    Ok(HealthScoreReport {
        score_permille,
        grade,
        cpu_penalty,
        headroom_penalty,
        link_penalty,
        underrun_penalty,
        clock_drift_penalty,
        jitter_penalty,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeartbeatPacket {
    pub sender: NodeRole,
    pub epoch: u64,
    pub sequence: u64,
    pub sent_at_ms: u64,
    pub received_at_ms: u64,
    pub claimed_active: bool,
    pub sample: NodeHealthSample,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeWatchdogState {
    pub role: NodeRole,
    pub online: bool,
    pub ready_for_takeover: bool,
    pub last_heartbeat_ms: Option<u64>,
    pub last_sequence: u64,
    pub consecutive_misses: u32,
    pub consecutive_healthy_beats: u32,
    pub jitter_warning_count: u32,
    pub latest_health: Option<HealthScoreReport>,
}

impl NodeWatchdogState {
    fn new(role: NodeRole) -> Self {
        Self {
            role,
            online: false,
            ready_for_takeover: false,
            last_heartbeat_ms: None,
            last_sequence: 0,
            consecutive_misses: 0,
            consecutive_healthy_beats: 0,
            jitter_warning_count: 0,
            latest_health: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ManualLockState {
    Unlocked,
    Locked {
        locked_role: NodeRole,
        operator: String,
        reason: String,
        locked_at_ms: u64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwitchoverTrigger {
    PrimaryHeartbeatTimeout,
    PrimaryHealthDegraded,
    ManualOperatorCommand,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SwitchoverPhase {
    Idle,
    PreMuteFade {
        started_at_ms: u64,
        ends_at_ms: u64,
        from_role: NodeRole,
        target_role: NodeRole,
        target_epoch: u64,
        trigger: SwitchoverTrigger,
    },
    MuteHoldSwitch {
        started_at_ms: u64,
        ends_at_ms: u64,
        from_role: NodeRole,
        target_role: NodeRole,
        target_epoch: u64,
        trigger: SwitchoverTrigger,
        switched: bool,
    },
    PostUnmuteFade {
        started_at_ms: u64,
        ends_at_ms: u64,
        active_role: NodeRole,
        active_epoch: u64,
        trigger: SwitchoverTrigger,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuditEventKind {
    HeartbeatAccepted,
    HeartbeatJitterWarning,
    HeartbeatTimeout,
    StaleEpochRejected,
    SplitBrainFenced,
    AutoFailoverInitiated,
    ManualSwitchInitiated,
    SwitchoverPhaseChanged,
    SwitchoverCompleted,
    ManualLockAcquired,
    ManualLockReleased,
    FailoverBlockedByLock,
    FailoverBlockedByCooldown,
    StandbyNotReady,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditLogEntry {
    pub id: u64,
    pub timestamp_ms: u64,
    pub epoch: u64,
    pub active_role: NodeRole,
    pub kind: AuditEventKind,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArbitrationDecision {
    HoldCurrent {
        active_role: NodeRole,
        epoch: u64,
    },
    SwitchoverStarted {
        from_role: NodeRole,
        target_role: NodeRole,
        target_epoch: u64,
        trigger: SwitchoverTrigger,
    },
    SwitchoverInProgress {
        phase: SwitchoverPhase,
        output_gain_permille: u16,
    },
    BlockedByManualLock {
        locked_role: NodeRole,
        trigger: SwitchoverTrigger,
    },
    BlockedByCooldown {
        remaining_ms: u64,
        trigger: SwitchoverTrigger,
    },
    StandbyNotReady {
        standby_role: NodeRole,
        trigger: SwitchoverTrigger,
    },
}

#[derive(Debug, Clone)]
pub struct RedundancyFailoverArbiter {
    config: FailoverSpecConfig,
    active_role: NodeRole,
    current_epoch: u64,
    last_tick_ms: u64,
    last_switch_completed_ms: Option<u64>,
    manual_lock: ManualLockState,
    switchover_phase: SwitchoverPhase,
    nodes: BTreeMap<NodeRole, NodeWatchdogState>,
    fenced_nodes: BTreeSet<NodeRole>,
    audit_log: VecDeque<AuditLogEntry>,
    next_audit_id: u64,
}

impl RedundancyFailoverArbiter {
    pub fn new(
        config: FailoverSpecConfig,
        initial_active: NodeRole,
        initial_epoch: u64,
        started_at_ms: u64,
    ) -> Result<Self, FailoverError> {
        config.validate()?;
        if initial_epoch == 0 {
            return Err(FailoverError::InvalidConfig(
                "初始单调纪元必须大于等于 1".to_string(),
            ));
        }

        let mut nodes = BTreeMap::new();
        nodes.insert(NodeRole::Primary, NodeWatchdogState::new(NodeRole::Primary));
        nodes.insert(NodeRole::Standby, NodeWatchdogState::new(NodeRole::Standby));

        Ok(Self {
            config,
            active_role: initial_active,
            current_epoch: initial_epoch,
            last_tick_ms: started_at_ms,
            last_switch_completed_ms: None,
            manual_lock: ManualLockState::Unlocked,
            switchover_phase: SwitchoverPhase::Idle,
            nodes,
            fenced_nodes: BTreeSet::new(),
            audit_log: VecDeque::new(),
            next_audit_id: 1,
        })
    }

    pub fn active_role(&self) -> NodeRole {
        self.active_role
    }

    pub fn current_epoch(&self) -> u64 {
        self.current_epoch
    }

    pub fn manual_lock(&self) -> &ManualLockState {
        &self.manual_lock
    }

    pub fn switchover_phase(&self) -> &SwitchoverPhase {
        &self.switchover_phase
    }

    pub fn node_state(&self, role: NodeRole) -> Option<&NodeWatchdogState> {
        self.nodes.get(&role)
    }

    pub fn fenced_nodes(&self) -> &BTreeSet<NodeRole> {
        &self.fenced_nodes
    }

    pub fn audit_logs(&self) -> Vec<AuditLogEntry> {
        self.audit_log.iter().cloned().collect()
    }

    pub fn audit_logs_by_epoch(&self, epoch: u64) -> Vec<AuditLogEntry> {
        self.audit_log
            .iter()
            .filter(|entry| entry.epoch == epoch)
            .cloned()
            .collect()
    }

    pub fn audit_event_counts(&self) -> BTreeMap<AuditEventKind, usize> {
        let mut counts = BTreeMap::new();
        for entry in &self.audit_log {
            let counter = counts.entry(entry.kind).or_insert(0);
            *counter += 1;
        }
        counts
    }

    pub fn is_in_mute_guard(&self) -> bool {
        !matches!(self.switchover_phase, SwitchoverPhase::Idle)
    }

    pub fn output_gain_permille(&self, now_ms: u64) -> u16 {
        match &self.switchover_phase {
            SwitchoverPhase::Idle => 1000,
            SwitchoverPhase::PreMuteFade {
                started_at_ms,
                ends_at_ms,
                ..
            } => {
                let duration = ends_at_ms.saturating_sub(*started_at_ms);
                if duration == 0 || now_ms >= *ends_at_ms {
                    0
                } else {
                    let elapsed = now_ms.saturating_sub(*started_at_ms);
                    let remaining = duration.saturating_sub(elapsed);
                    ((remaining * 1000) / duration).min(1000) as u16
                }
            }
            SwitchoverPhase::MuteHoldSwitch { .. } => 0,
            SwitchoverPhase::PostUnmuteFade {
                started_at_ms,
                ends_at_ms,
                ..
            } => {
                let duration = ends_at_ms.saturating_sub(*started_at_ms);
                if duration == 0 || now_ms >= *ends_at_ms {
                    1000
                } else {
                    let elapsed = now_ms.saturating_sub(*started_at_ms);
                    ((elapsed * 1000) / duration).min(1000) as u16
                }
            }
        }
    }

    pub fn ingest_heartbeat(
        &mut self,
        packet: HeartbeatPacket,
    ) -> Result<HealthScoreReport, FailoverError> {
        if packet.received_at_ms < self.last_tick_ms {
            return Err(FailoverError::TimestampRegression {
                now_ms: packet.received_at_ms,
                last_ms: self.last_tick_ms,
            });
        }
        if packet.received_at_ms < packet.sent_at_ms {
            return Err(FailoverError::InvalidSample(
                "心跳接收时间早于发送时间".to_string(),
            ));
        }

        if packet.epoch < self.current_epoch {
            self.fenced_nodes.insert(packet.sender);
            let event_kind = if packet.claimed_active {
                AuditEventKind::SplitBrainFenced
            } else {
                AuditEventKind::StaleEpochRejected
            };
            self.record_audit(
                packet.received_at_ms,
                event_kind,
                format!(
                    "拦截来自{}的过期纪元 {} 心跳（当前纪元 {}），已加入防脑裂隔离集合",
                    packet.sender.label(),
                    packet.epoch,
                    self.current_epoch
                ),
            );
            return Err(FailoverError::StaleEpoch {
                sender: packet.sender,
                packet_epoch: packet.epoch,
                current_epoch: self.current_epoch,
            });
        }

        if packet.epoch > self.current_epoch {
            self.fenced_nodes.insert(packet.sender);
            self.record_audit(
                packet.received_at_ms,
                AuditEventKind::SplitBrainFenced,
                format!(
                    "拦截来自{}的未授权超前纪元 {} 心跳（当前纪元 {}）",
                    packet.sender.label(),
                    packet.epoch,
                    self.current_epoch
                ),
            );
            return Err(FailoverError::UnexpectedFutureEpoch {
                sender: packet.sender,
                packet_epoch: packet.epoch,
                current_epoch: self.current_epoch,
            });
        }

        if packet.claimed_active && packet.sender != self.active_role {
            self.fenced_nodes.insert(packet.sender);
            self.record_audit(
                packet.received_at_ms,
                AuditEventKind::SplitBrainFenced,
                format!(
                    "同纪元 {} 检测到双主脑裂：{}非法声明主控权，已隔离",
                    self.current_epoch,
                    packet.sender.label()
                ),
            );
            return Err(FailoverError::SplitBrainConflict {
                sender: packet.sender,
                active_role: self.active_role,
                epoch: self.current_epoch,
            });
        }

        let report = evaluate_node_health(&packet.sample, &self.config.health)?;

        let mut jitter_warning = false;
        let mut elapsed_for_log = 0_u64;

        if let Some(state) = self.nodes.get_mut(&packet.sender) {
            if state.last_heartbeat_ms.is_some() && packet.sequence <= state.last_sequence {
                return Err(FailoverError::StaleSequence {
                    sender: packet.sender,
                    received: packet.sequence,
                    last_seen: state.last_sequence,
                });
            }

            if let Some(prev_ms) = state.last_heartbeat_ms {
                let elapsed = packet.received_at_ms.saturating_sub(prev_ms);
                elapsed_for_log = elapsed;
                if elapsed > self.config.heartbeat.timeout_ms
                    && elapsed <= self.config.heartbeat.effective_timeout_ms()
                {
                    jitter_warning = true;
                    state.jitter_warning_count = state.jitter_warning_count.saturating_add(1);
                }
            }

            state.online = true;
            state.last_heartbeat_ms = Some(packet.received_at_ms);
            state.last_sequence = packet.sequence;
            state.consecutive_misses = 0;
            if report.score_permille >= self.config.health.standby_min_ready_score {
                state.consecutive_healthy_beats = state.consecutive_healthy_beats.saturating_add(1);
            } else {
                state.consecutive_healthy_beats = 0;
            }
            state.ready_for_takeover = state.consecutive_healthy_beats
                >= self.config.heartbeat.recovery_consecutive_beats
                && report.score_permille >= self.config.health.standby_min_ready_score;
            state.latest_health = Some(report.clone());
        }

        self.fenced_nodes.remove(&packet.sender);
        self.last_tick_ms = packet.received_at_ms;

        if jitter_warning {
            self.record_audit(
                packet.received_at_ms,
                AuditEventKind::HeartbeatJitterWarning,
                format!(
                    "{}心跳间隔 {} 毫秒超出基础超时但处于抖动容忍窗口内，健康分 {}",
                    packet.sender.label(),
                    elapsed_for_log,
                    report.score_permille
                ),
            );
        } else {
            self.record_audit(
                packet.received_at_ms,
                AuditEventKind::HeartbeatAccepted,
                format!(
                    "接收{}纪元 {} 序列 {} 心跳，健康分 {}（{:?}）",
                    packet.sender.label(),
                    packet.epoch,
                    packet.sequence,
                    report.score_permille,
                    report.grade
                ),
            );
        }

        Ok(report)
    }

    pub fn lock_master(
        &mut self,
        role: NodeRole,
        operator: &str,
        reason: &str,
        now_ms: u64,
    ) -> Result<(), FailoverError> {
        if now_ms < self.last_tick_ms {
            return Err(FailoverError::TimestampRegression {
                now_ms,
                last_ms: self.last_tick_ms,
            });
        }
        if operator.trim().is_empty() || reason.trim().is_empty() {
            return Err(FailoverError::EmptyOperatorOrReason);
        }
        self.last_tick_ms = now_ms;
        self.manual_lock = ManualLockState::Locked {
            locked_role: role,
            operator: operator.trim().to_string(),
            reason: reason.trim().to_string(),
            locked_at_ms: now_ms,
        };
        self.record_audit(
            now_ms,
            AuditEventKind::ManualLockAcquired,
            format!(
                "操作员「{}」人工锁死主控为{}，原因：{}",
                operator.trim(),
                role.label(),
                reason.trim()
            ),
        );
        Ok(())
    }

    pub fn unlock_master(&mut self, operator: &str, now_ms: u64) -> Result<(), FailoverError> {
        if now_ms < self.last_tick_ms {
            return Err(FailoverError::TimestampRegression {
                now_ms,
                last_ms: self.last_tick_ms,
            });
        }
        if operator.trim().is_empty() {
            return Err(FailoverError::EmptyOperatorOrReason);
        }
        if matches!(self.manual_lock, ManualLockState::Unlocked) {
            return Err(FailoverError::NotLocked);
        }
        self.last_tick_ms = now_ms;
        self.manual_lock = ManualLockState::Unlocked;
        self.record_audit(
            now_ms,
            AuditEventKind::ManualLockReleased,
            format!("操作员「{}」解除人工主控锁定", operator.trim()),
        );
        Ok(())
    }

    pub fn manual_force_switch(
        &mut self,
        target_role: NodeRole,
        operator: &str,
        reason: &str,
        override_lock: bool,
        now_ms: u64,
    ) -> Result<ArbitrationDecision, FailoverError> {
        if now_ms < self.last_tick_ms {
            return Err(FailoverError::TimestampRegression {
                now_ms,
                last_ms: self.last_tick_ms,
            });
        }
        if operator.trim().is_empty() || reason.trim().is_empty() {
            return Err(FailoverError::EmptyOperatorOrReason);
        }
        if !matches!(self.switchover_phase, SwitchoverPhase::Idle) {
            return Err(FailoverError::SwitchoverAlreadyInProgress);
        }
        if target_role == self.active_role {
            return Err(FailoverError::SameTargetRole(target_role));
        }

        if let ManualLockState::Locked {
            locked_role,
            operator: lock_operator,
            ..
        } = &self.manual_lock
        {
            if !override_lock {
                return Err(FailoverError::ManualLockActive {
                    locked_role: *locked_role,
                    operator: lock_operator.clone(),
                });
            }
        }

        let target_grade = match self.nodes.get(&target_role) {
            Some(state) if state.online => match &state.latest_health {
                Some(report) if report.grade != HealthGrade::Offline => report.grade,
                _ => HealthGrade::Offline,
            },
            _ => HealthGrade::Offline,
        };
        if target_grade == HealthGrade::Offline {
            return Err(FailoverError::StandbyUnavailable {
                target: target_role,
                grade: target_grade,
            });
        }

        self.last_tick_ms = now_ms;
        if override_lock && !matches!(self.manual_lock, ManualLockState::Unlocked) {
            self.manual_lock = ManualLockState::Unlocked;
            self.record_audit(
                now_ms,
                AuditEventKind::ManualLockReleased,
                format!(
                    "操作员「{}」在强制切机时覆盖并解除原人工锁定",
                    operator.trim()
                ),
            );
        }

        let target_epoch = self
            .current_epoch
            .checked_add(1)
            .ok_or(FailoverError::EpochOverflow)?;
        let from_role = self.active_role;
        self.begin_switchover_window(
            now_ms,
            from_role,
            target_role,
            target_epoch,
            SwitchoverTrigger::ManualOperatorCommand,
            format!(
                "操作员「{}」发起人工无感切机：{} -> {}（目标纪元 {}），原因：{}",
                operator.trim(),
                from_role.label(),
                target_role.label(),
                target_epoch,
                reason.trim()
            ),
        );

        Ok(ArbitrationDecision::SwitchoverStarted {
            from_role,
            target_role,
            target_epoch,
            trigger: SwitchoverTrigger::ManualOperatorCommand,
        })
    }

    pub fn advance_and_arbitrate(
        &mut self,
        now_ms: u64,
    ) -> Result<ArbitrationDecision, FailoverError> {
        if now_ms < self.last_tick_ms {
            return Err(FailoverError::TimestampRegression {
                now_ms,
                last_ms: self.last_tick_ms,
            });
        }
        self.last_tick_ms = now_ms;

        self.update_watchdog_timeouts(now_ms);
        self.progress_switchover_window(now_ms);

        if !matches!(self.switchover_phase, SwitchoverPhase::Idle) {
            return Ok(ArbitrationDecision::SwitchoverInProgress {
                phase: self.switchover_phase.clone(),
                output_gain_permille: self.output_gain_permille(now_ms),
            });
        }

        let standby_role = self.active_role.peer();
        let active_timed_out = match self.nodes.get(&self.active_role) {
            Some(state) => {
                !state.online
                    && state.consecutive_misses
                        >= self.config.heartbeat.consecutive_misses_threshold
            }
            None => false,
        };

        let active_score = self
            .nodes
            .get(&self.active_role)
            .and_then(|state| state.latest_health.as_ref().map(|r| r.score_permille));
        let standby_score = self
            .nodes
            .get(&standby_role)
            .and_then(|state| state.latest_health.as_ref().map(|r| r.score_permille));

        let trigger = if active_timed_out {
            Some(SwitchoverTrigger::PrimaryHeartbeatTimeout)
        } else if let (Some(a_score), Some(s_score)) = (active_score, standby_score) {
            if a_score <= self.config.health.failover_trigger_score
                && s_score >= a_score.saturating_add(self.config.health.failover_advantage_margin)
            {
                Some(SwitchoverTrigger::PrimaryHealthDegraded)
            } else {
                None
            }
        } else {
            None
        };

        let Some(trigger_kind) = trigger else {
            return Ok(ArbitrationDecision::HoldCurrent {
                active_role: self.active_role,
                epoch: self.current_epoch,
            });
        };

        if let ManualLockState::Locked { locked_role, .. } = &self.manual_lock {
            let locked = *locked_role;
            self.record_audit(
                now_ms,
                AuditEventKind::FailoverBlockedByLock,
                format!(
                    "触发条件 {:?} 满足，但因人工锁定在{}而阻断自动切机",
                    trigger_kind,
                    locked.label()
                ),
            );
            return Ok(ArbitrationDecision::BlockedByManualLock {
                locked_role: locked,
                trigger: trigger_kind,
            });
        }

        if let Some(last_done) = self.last_switch_completed_ms {
            let elapsed_since_switch = now_ms.saturating_sub(last_done);
            let is_emergency = matches!(trigger_kind, SwitchoverTrigger::PrimaryHeartbeatTimeout);
            let bypass = is_emergency && self.config.mute_guard.allow_emergency_bypass_cooldown;
            if !bypass && elapsed_since_switch < self.config.mute_guard.switch_cooldown_ms {
                let remaining_ms = self
                    .config
                    .mute_guard
                    .switch_cooldown_ms
                    .saturating_sub(elapsed_since_switch);
                self.record_audit(
                    now_ms,
                    AuditEventKind::FailoverBlockedByCooldown,
                    format!(
                        "切机冷却窗口剩余 {} 毫秒，暂缓因 {:?} 触发的自动切机",
                        remaining_ms, trigger_kind
                    ),
                );
                return Ok(ArbitrationDecision::BlockedByCooldown {
                    remaining_ms,
                    trigger: trigger_kind,
                });
            }
        }

        let standby_ready = match self.nodes.get(&standby_role) {
            Some(state) => {
                state.online
                    && state.ready_for_takeover
                    && !self.fenced_nodes.contains(&standby_role)
            }
            None => false,
        };

        if !standby_ready {
            self.record_audit(
                now_ms,
                AuditEventKind::StandbyNotReady,
                format!(
                    "触发 {:?} 但备机{}未满足就绪条件，维持当前主控{}",
                    trigger_kind,
                    standby_role.label(),
                    self.active_role.label()
                ),
            );
            return Ok(ArbitrationDecision::StandbyNotReady {
                standby_role,
                trigger: trigger_kind,
            });
        }

        let target_epoch = self
            .current_epoch
            .checked_add(1)
            .ok_or(FailoverError::EpochOverflow)?;
        let from_role = self.active_role;
        self.begin_switchover_window(
            now_ms,
            from_role,
            standby_role,
            target_epoch,
            trigger_kind,
            format!(
                "自动切机仲裁启动（{:?}）：{} -> {}，目标单调纪元 {}",
                trigger_kind,
                from_role.label(),
                standby_role.label(),
                target_epoch
            ),
        );

        Ok(ArbitrationDecision::SwitchoverStarted {
            from_role,
            target_role: standby_role,
            target_epoch,
            trigger: trigger_kind,
        })
    }

    fn update_watchdog_timeouts(&mut self, now_ms: u64) {
        let effective_timeout = self.config.heartbeat.effective_timeout_ms();
        let interval = self.config.heartbeat.interval_ms.max(1);
        let miss_threshold = self.config.heartbeat.consecutive_misses_threshold;
        let mut timeout_events: Vec<(NodeRole, u32, u64)> = Vec::new();

        for (role, state) in &mut self.nodes {
            if let Some(last_ms) = state.last_heartbeat_ms {
                let elapsed = now_ms.saturating_sub(last_ms);
                if elapsed > effective_timeout {
                    let excess = elapsed.saturating_sub(effective_timeout);
                    let misses = 1_u32.saturating_add((excess / interval) as u32);
                    if misses > state.consecutive_misses {
                        state.consecutive_misses = misses;
                        state.consecutive_healthy_beats = 0;
                        state.ready_for_takeover = false;
                        if state.consecutive_misses >= miss_threshold {
                            state.online = false;
                        }
                        timeout_events.push((*role, state.consecutive_misses, elapsed));
                    }
                }
            }
        }

        for (role, misses, elapsed) in timeout_events {
            self.record_audit(
                now_ms,
                AuditEventKind::HeartbeatTimeout,
                format!(
                    "{}心跳已静默 {} 毫秒，连续丢失 {} 次心跳",
                    role.label(),
                    elapsed,
                    misses
                ),
            );
        }
    }

    fn begin_switchover_window(
        &mut self,
        now_ms: u64,
        from_role: NodeRole,
        target_role: NodeRole,
        target_epoch: u64,
        trigger: SwitchoverTrigger,
        detail: String,
    ) {
        let pre_ends = now_ms.saturating_add(self.config.mute_guard.pre_mute_fade_ms);
        self.switchover_phase = SwitchoverPhase::PreMuteFade {
            started_at_ms: now_ms,
            ends_at_ms: pre_ends,
            from_role,
            target_role,
            target_epoch,
            trigger,
        };
        let kind = match trigger {
            SwitchoverTrigger::ManualOperatorCommand => AuditEventKind::ManualSwitchInitiated,
            SwitchoverTrigger::PrimaryHeartbeatTimeout
            | SwitchoverTrigger::PrimaryHealthDegraded => AuditEventKind::AutoFailoverInitiated,
        };
        self.record_audit(now_ms, kind, detail);
    }

    fn progress_switchover_window(&mut self, now_ms: u64) {
        loop {
            match self.switchover_phase.clone() {
                SwitchoverPhase::Idle => break,
                SwitchoverPhase::PreMuteFade {
                    ends_at_ms,
                    from_role,
                    target_role,
                    target_epoch,
                    trigger,
                    ..
                } => {
                    if now_ms < ends_at_ms {
                        break;
                    }
                    let hold_ends = ends_at_ms.saturating_add(self.config.mute_guard.mute_hold_ms);
                    self.active_role = target_role;
                    self.current_epoch = target_epoch;
                    self.fenced_nodes.insert(from_role);
                    self.switchover_phase = SwitchoverPhase::MuteHoldSwitch {
                        started_at_ms: ends_at_ms,
                        ends_at_ms: hold_ends,
                        from_role,
                        target_role,
                        target_epoch,
                        trigger,
                        switched: true,
                    };
                    self.record_audit(
                        ends_at_ms,
                        AuditEventKind::SwitchoverPhaseChanged,
                        format!(
                            "进入静音保护保持窗口并完成原子主控切换：新主控{}，纪元 {}，已隔离旧主{}",
                            target_role.label(),
                            target_epoch,
                            from_role.label()
                        ),
                    );
                }
                SwitchoverPhase::MuteHoldSwitch {
                    ends_at_ms,
                    target_role,
                    target_epoch,
                    trigger,
                    ..
                } => {
                    if now_ms < ends_at_ms {
                        break;
                    }
                    let fade_ends =
                        ends_at_ms.saturating_add(self.config.mute_guard.post_unmute_fade_ms);
                    self.switchover_phase = SwitchoverPhase::PostUnmuteFade {
                        started_at_ms: ends_at_ms,
                        ends_at_ms: fade_ends,
                        active_role: target_role,
                        active_epoch: target_epoch,
                        trigger,
                    };
                    self.record_audit(
                        ends_at_ms,
                        AuditEventKind::SwitchoverPhaseChanged,
                        format!(
                            "静音保持结束，开始新主控{}切后淡入恢复输出",
                            target_role.label()
                        ),
                    );
                }
                SwitchoverPhase::PostUnmuteFade {
                    ends_at_ms,
                    active_role,
                    active_epoch,
                    trigger,
                    ..
                } => {
                    if now_ms < ends_at_ms {
                        break;
                    }
                    self.switchover_phase = SwitchoverPhase::Idle;
                    self.last_switch_completed_ms = Some(ends_at_ms);
                    self.record_audit(
                        ends_at_ms,
                        AuditEventKind::SwitchoverCompleted,
                        format!(
                            "无感切机全流程完成（{:?}）：当前主控{}，当前纪元 {}",
                            trigger,
                            active_role.label(),
                            active_epoch
                        ),
                    );
                    break;
                }
            }
        }
    }

    fn record_audit(&mut self, timestamp_ms: u64, kind: AuditEventKind, detail: String) {
        let entry = AuditLogEntry {
            id: self.next_audit_id,
            timestamp_ms,
            epoch: self.current_epoch,
            active_role: self.active_role,
            kind,
            detail,
        };
        self.next_audit_id = self.next_audit_id.saturating_add(1);
        if self.audit_log.len() >= self.config.max_audit_entries {
            self.audit_log.pop_front();
        }
        self.audit_log.push_back(entry);
    }
}

#[cfg(test)]
mod tests;

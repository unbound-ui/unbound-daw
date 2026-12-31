use std::error::Error;
use std::fmt;

const DEFAULT_EXT_KEY: &str = "live_failover_rig_spec_v1";
const DEFAULT_HEARTBEAT_INTERVAL_MS: u32 = 250;
const MIN_HEARTBEAT_INTERVAL_MS: u32 = 50;
const MAX_HEARTBEAT_INTERVAL_MS: u32 = 5_000;
const DEFAULT_MISSED_THRESHOLD: u8 = 3;
const MIN_MISSED_THRESHOLD: u8 = 1;
const MAX_MISSED_THRESHOLD: u8 = 20;
const DEFAULT_DEGRADED_SUSTAINED_MS: u32 = 1_500;
const DEFAULT_FAILOVER_RAMP_MS: u32 = 8;
const MIN_FAILOVER_RAMP_MS: u32 = 2;
const MAX_FAILOVER_RAMP_MS: u32 = 250;
const DEFAULT_COOLDOWN_MS: u32 = 3_000;
const MAX_COOLDOWN_MS: u32 = 60_000;
const DEFAULT_MAX_CLOCK_DRIFT_PPM: u32 = 50;
const MAX_CLOCK_DRIFT_PPM: u32 = 500;
const DEFAULT_AUDIO_DROPOUT_THRESHOLD: u16 = 3;
const MAX_AUDIO_DROPOUT_THRESHOLD: u16 = 1_000;
const DEFAULT_AUDIT_CAPACITY: usize = 256;
const MIN_AUDIT_CAPACITY: usize = 8;
const MAX_AUDIT_CAPACITY: usize = 4_096;
const MIN_RIG_NODES: usize = 1;
const MAX_RIG_NODES: usize = 16;
const HIGH_CPU_LOAD_PERMILLE: u16 = 920;

pub fn ext_key() -> &'static str {
    DEFAULT_EXT_KEY
}

pub fn default_failover_ramp_ms() -> u32 {
    DEFAULT_FAILOVER_RAMP_MS
}

pub fn default_audit_capacity() -> usize {
    DEFAULT_AUDIT_CAPACITY
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum RigRole {
    Primary,
    HotStandby,
    ColdSpare,
    Observer,
}

impl RigRole {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Primary => "主机",
            Self::HotStandby => "热备机",
            Self::ColdSpare => "冷备机",
            Self::Observer => "观察节点",
        }
    }

    pub fn is_switch_candidate(self) -> bool {
        !matches!(self, Self::Observer)
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum RigHealth {
    Healthy,
    Degraded,
    MissedHeartbeat,
    Isolated,
    Offline,
}

impl RigHealth {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Healthy => "健康",
            Self::Degraded => "降级",
            Self::MissedHeartbeat => "心跳缺失",
            Self::Isolated => "已隔离",
            Self::Offline => "离线",
        }
    }

    pub fn is_failover_eligible(self) -> bool {
        matches!(self, Self::Healthy | Self::Degraded)
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum FailoverPolicyMode {
    Automatic,
    ManualConfirm,
    LockedOnPrimary,
}

impl FailoverPolicyMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Automatic => "自动倒换",
            Self::ManualConfirm => "人工确认倒换",
            Self::LockedOnPrimary => "锁定主机",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum FailoverTrigger {
    PrimaryMissedHeartbeat,
    PrimaryOffline,
    PrimaryDegradedSustained,
    ClockSyncLost,
    AudioDropoutBurst,
    ManualOperatorSwitch,
    SplitBrainFencing,
}

impl FailoverTrigger {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::PrimaryMissedHeartbeat => "主机心跳超时",
            Self::PrimaryOffline => "主机离线",
            Self::PrimaryDegradedSustained => "主机持续降级",
            Self::ClockSyncLost => "主时钟失锁或漂移超限",
            Self::AudioDropoutBurst => "音频丢帧突发",
            Self::ManualOperatorSwitch => "操作员手动切换",
            Self::SplitBrainFencing => "裂脑隔离保护",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum SwitchDecisionKind {
    StayOnCurrent,
    PendingOperatorConfirm,
    SwitchToStandby,
    BlockedNoEligibleStandby,
    BlockedLockedOnPrimary,
    BlockedCooldownActive,
    FencedSplitBrain,
}

impl SwitchDecisionKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::StayOnCurrent => "保持当前活动节点",
            Self::PendingOperatorConfirm => "等待操作员确认切换",
            Self::SwitchToStandby => "执行主备切换",
            Self::BlockedNoEligibleStandby => "无可用热备节点已阻断",
            Self::BlockedLockedOnPrimary => "已锁定主机禁止倒换",
            Self::BlockedCooldownActive => "切换冷却中已阻断",
            Self::FencedSplitBrain => "检测到裂脑并执行隔离",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum BusSourceTarget {
    PrimaryBus,
    StandbyBus,
}

impl BusSourceTarget {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::PrimaryBus => "主音频总线",
            Self::StandbyBus => "热备音频总线",
        }
    }

    pub fn from_role(role: RigRole) -> Self {
        match role {
            RigRole::Primary => Self::PrimaryBus,
            RigRole::HotStandby | RigRole::ColdSpare | RigRole::Observer => Self::StandbyBus,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum ClockLockMode {
    Internal,
    WordClock,
    PtpV2,
    DanteLeader,
    SmpteTimecode,
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum AudioLinkProtocol {
    DantePrimarySecondary,
    AvbMilan,
    MadiOptical,
    Aes67,
    LocalDualInterface,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FailoverRigError {
    EmptyRigId,
    EmptyNodeId,
    InvalidHeartbeatIntervalMs {
        value_ms: u32,
        min_ms: u32,
        max_ms: u32,
    },
    InvalidMissedThreshold {
        value: u8,
        min: u8,
        max: u8,
    },
    InvalidCrossfadeRampMs {
        value_ms: u32,
        min_ms: u32,
        max_ms: u32,
    },
    InvalidCooldownMs {
        value_ms: u32,
        max_ms: u32,
    },
    InvalidClockDriftPpm {
        value_ppm: u32,
        max_ppm: u32,
    },
    InvalidDropoutThreshold {
        value: u16,
        max: u16,
    },
    InvalidAuditCapacity {
        value: usize,
        min: usize,
        max: usize,
    },
    InvalidNodeCount {
        count: usize,
        min: usize,
        max: usize,
    },
    DuplicateNodeId(String),
    DuplicatePrimaryRole,
    MissingPrimaryNode,
    UnknownNodeId(String),
    TimestampRegression {
        node_id: String,
        last_ms: u64,
        observed_ms: u64,
    },
    SequenceRegression {
        node_id: String,
        last_seq: u64,
        observed_seq: u64,
    },
    InvalidOperatorSwitchTarget {
        node_id: String,
        reason_zh: String,
    },
    PendingConfirmNotFound,
    NodeAlreadyActive(String),
    NodeNotFenced(String),
}

impl fmt::Display for FailoverRigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyRigId => write!(f, "冗余机架标识不能为空"),
            Self::EmptyNodeId => write!(f, "冗余节点标识不能为空"),
            Self::InvalidHeartbeatIntervalMs {
                value_ms,
                min_ms,
                max_ms,
            } => write!(
                f,
                "心跳间隔 {value_ms} 毫秒超出允许范围 {min_ms}..={max_ms}"
            ),
            Self::InvalidMissedThreshold { value, min, max } => {
                write!(f, "连续心跳缺失阈值 {value} 超出允许范围 {min}..={max}")
            }
            Self::InvalidCrossfadeRampMs {
                value_ms,
                min_ms,
                max_ms,
            } => write!(
                f,
                "交叉淡化斜坡 {value_ms} 毫秒超出允许范围 {min_ms}..={max_ms}"
            ),
            Self::InvalidCooldownMs { value_ms, max_ms } => {
                write!(f, "切换冷却时间 {value_ms} 毫秒超过上限 {max_ms}")
            }
            Self::InvalidClockDriftPpm { value_ppm, max_ppm } => {
                write!(f, "时钟漂移阈值 {value_ppm} ppm 超过上限 {max_ppm}")
            }
            Self::InvalidDropoutThreshold { value, max } => {
                write!(f, "音频丢帧阈值 {value} 超过上限 {max}")
            }
            Self::InvalidAuditCapacity { value, min, max } => {
                write!(f, "审计日志容量 {value} 超出允许范围 {min}..={max}")
            }
            Self::InvalidNodeCount { count, min, max } => {
                write!(f, "冗余节点数量 {count} 超出允许范围 {min}..={max}")
            }
            Self::DuplicateNodeId(id) => write!(f, "存在重复的冗余节点标识：{id}"),
            Self::DuplicatePrimaryRole => write!(f, "冗余拓扑只允许配置一个主机节点"),
            Self::MissingPrimaryNode => write!(f, "冗余拓扑必须包含一个主机节点"),
            Self::UnknownNodeId(id) => write!(f, "未找到指定的冗余节点：{id}"),
            Self::TimestampRegression {
                node_id,
                last_ms,
                observed_ms,
            } => write!(
                f,
                "节点 {node_id} 心跳时间戳回退：上次 {last_ms} 毫秒，本次 {observed_ms} 毫秒"
            ),
            Self::SequenceRegression {
                node_id,
                last_seq,
                observed_seq,
            } => write!(
                f,
                "节点 {node_id} 心跳序号回退：上次 {last_seq}，本次 {observed_seq}"
            ),
            Self::InvalidOperatorSwitchTarget { node_id, reason_zh } => {
                write!(f, "目标节点 {node_id} 无法执行手动切换：{reason_zh}")
            }
            Self::PendingConfirmNotFound => write!(f, "当前没有待确认的主备切换请求"),
            Self::NodeAlreadyActive(id) => write!(f, "节点 {id} 当前已是活动节点"),
            Self::NodeNotFenced(id) => write!(f, "节点 {id} 当前未处于隔离状态"),
        }
    }
}

impl Error for FailoverRigError {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RigNodeSpec {
    pub node_id: String,
    pub display_name: String,
    pub role: RigRole,
    pub priority: u8,
    pub protocol: AudioLinkProtocol,
    pub clock_mode: ClockLockMode,
    pub supports_hot_switch: bool,
}

impl RigNodeSpec {
    pub fn new(
        node_id: impl Into<String>,
        display_name: impl Into<String>,
        role: RigRole,
        priority: u8,
        protocol: AudioLinkProtocol,
        clock_mode: ClockLockMode,
        supports_hot_switch: bool,
    ) -> Self {
        Self {
            node_id: node_id.into(),
            display_name: display_name.into(),
            role,
            priority,
            protocol,
            clock_mode,
            supports_hot_switch,
        }
    }

    pub fn validate(&self) -> Result<(), FailoverRigError> {
        if self.node_id.trim().is_empty() {
            return Err(FailoverRigError::EmptyNodeId);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FailoverTimingSpec {
    pub heartbeat_interval_ms: u32,
    pub missed_threshold: u8,
    pub degraded_sustained_ms: u32,
    pub crossfade_ramp_ms: u32,
    pub cooldown_ms: u32,
    pub max_clock_drift_ppm: u32,
    pub audio_dropout_threshold: u16,
}

impl Default for FailoverTimingSpec {
    fn default() -> Self {
        Self {
            heartbeat_interval_ms: DEFAULT_HEARTBEAT_INTERVAL_MS,
            missed_threshold: DEFAULT_MISSED_THRESHOLD,
            degraded_sustained_ms: DEFAULT_DEGRADED_SUSTAINED_MS,
            crossfade_ramp_ms: DEFAULT_FAILOVER_RAMP_MS,
            cooldown_ms: DEFAULT_COOLDOWN_MS,
            max_clock_drift_ppm: DEFAULT_MAX_CLOCK_DRIFT_PPM,
            audio_dropout_threshold: DEFAULT_AUDIO_DROPOUT_THRESHOLD,
        }
    }
}

impl FailoverTimingSpec {
    pub fn validate(&self) -> Result<(), FailoverRigError> {
        if self.heartbeat_interval_ms < MIN_HEARTBEAT_INTERVAL_MS
            || self.heartbeat_interval_ms > MAX_HEARTBEAT_INTERVAL_MS
        {
            return Err(FailoverRigError::InvalidHeartbeatIntervalMs {
                value_ms: self.heartbeat_interval_ms,
                min_ms: MIN_HEARTBEAT_INTERVAL_MS,
                max_ms: MAX_HEARTBEAT_INTERVAL_MS,
            });
        }
        if self.missed_threshold < MIN_MISSED_THRESHOLD
            || self.missed_threshold > MAX_MISSED_THRESHOLD
        {
            return Err(FailoverRigError::InvalidMissedThreshold {
                value: self.missed_threshold,
                min: MIN_MISSED_THRESHOLD,
                max: MAX_MISSED_THRESHOLD,
            });
        }
        if self.crossfade_ramp_ms < MIN_FAILOVER_RAMP_MS
            || self.crossfade_ramp_ms > MAX_FAILOVER_RAMP_MS
        {
            return Err(FailoverRigError::InvalidCrossfadeRampMs {
                value_ms: self.crossfade_ramp_ms,
                min_ms: MIN_FAILOVER_RAMP_MS,
                max_ms: MAX_FAILOVER_RAMP_MS,
            });
        }
        if self.cooldown_ms > MAX_COOLDOWN_MS {
            return Err(FailoverRigError::InvalidCooldownMs {
                value_ms: self.cooldown_ms,
                max_ms: MAX_COOLDOWN_MS,
            });
        }
        if self.max_clock_drift_ppm > MAX_CLOCK_DRIFT_PPM {
            return Err(FailoverRigError::InvalidClockDriftPpm {
                value_ppm: self.max_clock_drift_ppm,
                max_ppm: MAX_CLOCK_DRIFT_PPM,
            });
        }
        if self.audio_dropout_threshold > MAX_AUDIO_DROPOUT_THRESHOLD {
            return Err(FailoverRigError::InvalidDropoutThreshold {
                value: self.audio_dropout_threshold,
                max: MAX_AUDIO_DROPOUT_THRESHOLD,
            });
        }
        Ok(())
    }

    pub fn offline_timeout_ms(&self) -> u64 {
        u64::from(self.heartbeat_interval_ms).saturating_mul(u64::from(self.missed_threshold))
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FailoverRigConfig {
    pub rig_id: String,
    pub policy_mode: FailoverPolicyMode,
    pub timing: FailoverTimingSpec,
    pub audit_capacity: usize,
    pub auto_fence_split_brain: bool,
    pub nodes: Vec<RigNodeSpec>,
}

impl FailoverRigConfig {
    pub fn validate(&self) -> Result<(), FailoverRigError> {
        if self.rig_id.trim().is_empty() {
            return Err(FailoverRigError::EmptyRigId);
        }
        self.timing.validate()?;
        if self.audit_capacity < MIN_AUDIT_CAPACITY || self.audit_capacity > MAX_AUDIT_CAPACITY {
            return Err(FailoverRigError::InvalidAuditCapacity {
                value: self.audit_capacity,
                min: MIN_AUDIT_CAPACITY,
                max: MAX_AUDIT_CAPACITY,
            });
        }
        if self.nodes.len() < MIN_RIG_NODES || self.nodes.len() > MAX_RIG_NODES {
            return Err(FailoverRigError::InvalidNodeCount {
                count: self.nodes.len(),
                min: MIN_RIG_NODES,
                max: MAX_RIG_NODES,
            });
        }
        let mut seen_ids: Vec<&str> = Vec::with_capacity(self.nodes.len());
        let mut primary_count = 0_usize;
        for node in &self.nodes {
            node.validate()?;
            let id = node.node_id.as_str();
            if seen_ids.contains(&id) {
                return Err(FailoverRigError::DuplicateNodeId(node.node_id.clone()));
            }
            seen_ids.push(id);
            if node.role == RigRole::Primary {
                primary_count += 1;
            }
        }
        if primary_count == 0 {
            return Err(FailoverRigError::MissingPrimaryNode);
        }
        if primary_count > 1 {
            return Err(FailoverRigError::DuplicatePrimaryRole);
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RigHeartbeatSample {
    pub node_id: String,
    pub timestamp_ms: u64,
    pub sequence: u64,
    pub clock_locked: bool,
    pub clock_drift_ppm: u32,
    pub dropout_count: u16,
    pub cpu_load_permille: u16,
    pub claiming_active: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RigNodeRuntime {
    pub spec: RigNodeSpec,
    pub health: RigHealth,
    pub last_heartbeat_ms: Option<u64>,
    pub last_sequence: u64,
    pub missed_beats: u8,
    pub degraded_since_ms: Option<u64>,
    pub clock_locked: bool,
    pub clock_drift_ppm: u32,
    pub dropout_count: u16,
    pub cpu_load_permille: u16,
    pub fenced: bool,
    pub claiming_active: bool,
}

impl RigNodeRuntime {
    fn from_spec(spec: RigNodeSpec) -> Self {
        Self {
            spec,
            health: RigHealth::Offline,
            last_heartbeat_ms: None,
            last_sequence: 0,
            missed_beats: 0,
            degraded_since_ms: None,
            clock_locked: true,
            clock_drift_ppm: 0,
            dropout_count: 0,
            cpu_load_permille: 0,
            fenced: false,
            claiming_active: false,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FailoverBusCommand {
    pub target_bus: BusSourceTarget,
    pub target_node_id: String,
    pub ramp_ms: u32,
    pub trigger: FailoverTrigger,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FailoverAuditRecord {
    pub seq: u64,
    pub timestamp_ms: u64,
    pub from_node_id: String,
    pub to_node_id: Option<String>,
    pub trigger: FailoverTrigger,
    pub decision: SwitchDecisionKind,
    pub detail_zh: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FailoverDecision {
    pub kind: SwitchDecisionKind,
    pub active_node_id: String,
    pub candidate_node_id: Option<String>,
    pub trigger: FailoverTrigger,
    pub bus_command: Option<FailoverBusCommand>,
    pub reason_zh: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PendingConfirmRequest {
    pub target_node_id: String,
    pub trigger: FailoverTrigger,
    pub requested_at_ms: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RigSummarySnapshot {
    pub rig_id: String,
    pub active_node_id: String,
    pub active_bus: BusSourceTarget,
    pub policy_mode: FailoverPolicyMode,
    pub total_nodes: usize,
    pub healthy_count: usize,
    pub degraded_count: usize,
    pub missed_count: usize,
    pub isolated_count: usize,
    pub offline_count: usize,
    pub fenced_count: usize,
    pub audit_count: usize,
    pub has_pending_confirm: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FailoverRigEngine {
    rig_id: String,
    policy_mode: FailoverPolicyMode,
    timing: FailoverTimingSpec,
    audit_capacity: usize,
    auto_fence_split_brain: bool,
    nodes: Vec<RigNodeRuntime>,
    active_node_id: String,
    last_switch_ms: Option<u64>,
    next_audit_seq: u64,
    audit_log: Vec<FailoverAuditRecord>,
    pending_confirm: Option<PendingConfirmRequest>,
}

impl FailoverRigEngine {
    pub fn new(config: FailoverRigConfig) -> Result<Self, FailoverRigError> {
        config.validate()?;
        let mut active_node_id = String::new();
        let mut nodes = Vec::with_capacity(config.nodes.len());
        for spec in config.nodes {
            if spec.role == RigRole::Primary {
                active_node_id = spec.node_id.clone();
            }
            nodes.push(RigNodeRuntime::from_spec(spec));
        }
        Ok(Self {
            rig_id: config.rig_id,
            policy_mode: config.policy_mode,
            timing: config.timing,
            audit_capacity: config.audit_capacity,
            auto_fence_split_brain: config.auto_fence_split_brain,
            nodes,
            active_node_id,
            last_switch_ms: None,
            next_audit_seq: 1,
            audit_log: Vec::new(),
            pending_confirm: None,
        })
    }

    pub fn rig_id(&self) -> &str {
        &self.rig_id
    }

    pub fn active_node_id(&self) -> &str {
        &self.active_node_id
    }

    pub fn active_bus_target(&self) -> BusSourceTarget {
        match self.node_runtime(&self.active_node_id) {
            Some(node) => BusSourceTarget::from_role(node.spec.role),
            None => BusSourceTarget::PrimaryBus,
        }
    }

    pub fn policy_mode(&self) -> FailoverPolicyMode {
        self.policy_mode
    }

    pub fn set_policy_mode(&mut self, mode: FailoverPolicyMode) {
        self.policy_mode = mode;
    }

    pub fn timing(&self) -> FailoverTimingSpec {
        self.timing
    }

    pub fn nodes(&self) -> &[RigNodeRuntime] {
        &self.nodes
    }

    pub fn node_runtime(&self, node_id: &str) -> Option<&RigNodeRuntime> {
        self.nodes.iter().find(|n| n.spec.node_id == node_id)
    }

    pub fn audit_log(&self) -> &[FailoverAuditRecord] {
        &self.audit_log
    }

    pub fn pending_confirm(&self) -> Option<&PendingConfirmRequest> {
        self.pending_confirm.as_ref()
    }

    pub fn record_heartbeat(
        &mut self,
        sample: RigHeartbeatSample,
    ) -> Result<RigHealth, FailoverRigError> {
        let timing = self.timing;
        let idx = self
            .nodes
            .iter()
            .position(|n| n.spec.node_id == sample.node_id)
            .ok_or_else(|| FailoverRigError::UnknownNodeId(sample.node_id.clone()))?;
        let node = &mut self.nodes[idx];
        if let Some(last_ms) = node.last_heartbeat_ms {
            if sample.timestamp_ms < last_ms {
                return Err(FailoverRigError::TimestampRegression {
                    node_id: sample.node_id,
                    last_ms,
                    observed_ms: sample.timestamp_ms,
                });
            }
            if sample.sequence < node.last_sequence {
                return Err(FailoverRigError::SequenceRegression {
                    node_id: sample.node_id,
                    last_seq: node.last_sequence,
                    observed_seq: sample.sequence,
                });
            }
        }
        node.last_heartbeat_ms = Some(sample.timestamp_ms);
        node.last_sequence = sample.sequence;
        node.missed_beats = 0;
        node.clock_locked = sample.clock_locked;
        node.clock_drift_ppm = sample.clock_drift_ppm;
        node.dropout_count = sample.dropout_count;
        node.cpu_load_permille = sample.cpu_load_permille;
        node.claiming_active = sample.claiming_active;

        if node.fenced {
            node.health = RigHealth::Isolated;
            return Ok(node.health);
        }

        let is_degraded = !sample.clock_locked
            || sample.clock_drift_ppm > timing.max_clock_drift_ppm
            || sample.dropout_count >= timing.audio_dropout_threshold
            || sample.cpu_load_permille >= HIGH_CPU_LOAD_PERMILLE;

        if is_degraded {
            if node.degraded_since_ms.is_none() {
                node.degraded_since_ms = Some(sample.timestamp_ms);
            }
            node.health = RigHealth::Degraded;
        } else {
            node.degraded_since_ms = None;
            node.health = RigHealth::Healthy;
        }
        Ok(node.health)
    }

    pub fn evaluate_at(&mut self, now_ms: u64) -> FailoverDecision {
        self.refresh_heartbeat_timeouts(now_ms);

        if let Some(fenced_decision) = self.check_and_fence_split_brain(now_ms) {
            return fenced_decision;
        }

        let active_id = self.active_node_id.clone();
        let active_trigger = self.detect_active_fault_trigger(now_ms);
        let Some(trigger) = active_trigger else {
            return FailoverDecision {
                kind: SwitchDecisionKind::StayOnCurrent,
                active_node_id: active_id,
                candidate_node_id: None,
                trigger: FailoverTrigger::PrimaryMissedHeartbeat,
                bus_command: None,
                reason_zh: "当前活动节点运行健康".to_string(),
            };
        };

        let Some(candidate_id) = self.select_best_standby() else {
            let decision = FailoverDecision {
                kind: SwitchDecisionKind::BlockedNoEligibleStandby,
                active_node_id: active_id.clone(),
                candidate_node_id: None,
                trigger,
                bus_command: None,
                reason_zh: "未找到可用热备节点，已维持当前输出".to_string(),
            };
            self.push_audit(
                now_ms,
                &active_id,
                None,
                trigger,
                decision.kind,
                &decision.reason_zh,
            );
            return decision;
        };

        if self.policy_mode == FailoverPolicyMode::LockedOnPrimary {
            let decision = FailoverDecision {
                kind: SwitchDecisionKind::BlockedLockedOnPrimary,
                active_node_id: active_id.clone(),
                candidate_node_id: Some(candidate_id.clone()),
                trigger,
                bus_command: None,
                reason_zh: "策略已锁定主机，禁止自动倒换".to_string(),
            };
            self.push_audit(
                now_ms,
                &active_id,
                Some(candidate_id),
                trigger,
                decision.kind,
                &decision.reason_zh,
            );
            return decision;
        }

        if self.is_cooldown_active(now_ms) {
            let decision = FailoverDecision {
                kind: SwitchDecisionKind::BlockedCooldownActive,
                active_node_id: active_id.clone(),
                candidate_node_id: Some(candidate_id.clone()),
                trigger,
                bus_command: None,
                reason_zh: "主备切换处于冷却保护窗口内".to_string(),
            };
            self.push_audit(
                now_ms,
                &active_id,
                Some(candidate_id),
                trigger,
                decision.kind,
                &decision.reason_zh,
            );
            return decision;
        }

        match self.policy_mode {
            FailoverPolicyMode::Automatic => {
                self.execute_switch(now_ms, &candidate_id, trigger, "触发自动主备无缝倒换")
            }
            FailoverPolicyMode::ManualConfirm => {
                self.pending_confirm = Some(PendingConfirmRequest {
                    target_node_id: candidate_id.clone(),
                    trigger,
                    requested_at_ms: now_ms,
                });
                let decision = FailoverDecision {
                    kind: SwitchDecisionKind::PendingOperatorConfirm,
                    active_node_id: active_id.clone(),
                    candidate_node_id: Some(candidate_id.clone()),
                    trigger,
                    bus_command: None,
                    reason_zh: format!(
                        "检测到 {}，等待操作员确认切换至 {}",
                        trigger.label_zh(),
                        candidate_id
                    ),
                };
                self.push_audit(
                    now_ms,
                    &active_id,
                    Some(candidate_id),
                    trigger,
                    decision.kind,
                    &decision.reason_zh,
                );
                decision
            }
            FailoverPolicyMode::LockedOnPrimary => FailoverDecision {
                kind: SwitchDecisionKind::BlockedLockedOnPrimary,
                active_node_id: active_id,
                candidate_node_id: Some(candidate_id),
                trigger,
                bus_command: None,
                reason_zh: "策略已锁定主机，禁止自动倒换".to_string(),
            },
        }
    }

    pub fn request_manual_switch(
        &mut self,
        target_node_id: &str,
        now_ms: u64,
    ) -> Result<FailoverDecision, FailoverRigError> {
        if target_node_id == self.active_node_id {
            return Err(FailoverRigError::NodeAlreadyActive(
                target_node_id.to_string(),
            ));
        }
        let target = self
            .node_runtime(target_node_id)
            .ok_or_else(|| FailoverRigError::UnknownNodeId(target_node_id.to_string()))?;
        if target.spec.role == RigRole::Observer {
            return Err(FailoverRigError::InvalidOperatorSwitchTarget {
                node_id: target_node_id.to_string(),
                reason_zh: "观察节点不参与音频接管".to_string(),
            });
        }
        if target.fenced || target.health == RigHealth::Isolated {
            return Err(FailoverRigError::InvalidOperatorSwitchTarget {
                node_id: target_node_id.to_string(),
                reason_zh: "目标节点处于隔离状态".to_string(),
            });
        }
        if target.health == RigHealth::Offline || target.health == RigHealth::MissedHeartbeat {
            return Err(FailoverRigError::InvalidOperatorSwitchTarget {
                node_id: target_node_id.to_string(),
                reason_zh: "目标节点离线或心跳缺失".to_string(),
            });
        }
        if !target.spec.supports_hot_switch {
            return Err(FailoverRigError::InvalidOperatorSwitchTarget {
                node_id: target_node_id.to_string(),
                reason_zh: "目标节点不支持热切换".to_string(),
            });
        }
        Ok(self.execute_switch(
            now_ms,
            target_node_id,
            FailoverTrigger::ManualOperatorSwitch,
            "执行操作员手动主备切换",
        ))
    }

    pub fn confirm_pending_switch(
        &mut self,
        now_ms: u64,
    ) -> Result<FailoverDecision, FailoverRigError> {
        let pending = self
            .pending_confirm
            .take()
            .ok_or(FailoverRigError::PendingConfirmNotFound)?;
        let target = self
            .node_runtime(&pending.target_node_id)
            .ok_or_else(|| FailoverRigError::UnknownNodeId(pending.target_node_id.clone()))?;
        if target.fenced || !target.health.is_failover_eligible() {
            return Err(FailoverRigError::InvalidOperatorSwitchTarget {
                node_id: pending.target_node_id,
                reason_zh: "待确认目标节点已不再满足接管条件".to_string(),
            });
        }
        Ok(self.execute_switch(
            now_ms,
            &pending.target_node_id,
            pending.trigger,
            "操作员已确认并执行主备切换",
        ))
    }

    pub fn cancel_pending_switch(&mut self, now_ms: u64) -> Result<(), FailoverRigError> {
        let pending = self
            .pending_confirm
            .take()
            .ok_or(FailoverRigError::PendingConfirmNotFound)?;
        let active_id = self.active_node_id.clone();
        self.push_audit(
            now_ms,
            &active_id,
            Some(pending.target_node_id),
            pending.trigger,
            SwitchDecisionKind::StayOnCurrent,
            "操作员取消了待确认的主备切换请求",
        );
        Ok(())
    }

    pub fn unfence_node(&mut self, node_id: &str, now_ms: u64) -> Result<(), FailoverRigError> {
        let idx = self
            .nodes
            .iter()
            .position(|n| n.spec.node_id == node_id)
            .ok_or_else(|| FailoverRigError::UnknownNodeId(node_id.to_string()))?;
        if !self.nodes[idx].fenced {
            return Err(FailoverRigError::NodeNotFenced(node_id.to_string()));
        }
        self.nodes[idx].fenced = false;
        self.nodes[idx].claiming_active = false;
        self.nodes[idx].health = RigHealth::Offline;
        self.nodes[idx].degraded_since_ms = None;
        let active_id = self.active_node_id.clone();
        self.push_audit(
            now_ms,
            &active_id,
            Some(node_id.to_string()),
            FailoverTrigger::SplitBrainFencing,
            SwitchDecisionKind::StayOnCurrent,
            "已解除节点隔离状态，等待重新接收心跳",
        );
        Ok(())
    }

    pub fn select_best_standby(&self) -> Option<String> {
        let mut best: Option<&RigNodeRuntime> = None;
        for node in &self.nodes {
            if node.spec.node_id == self.active_node_id {
                continue;
            }
            if !node.spec.role.is_switch_candidate() {
                continue;
            }
            if !node.spec.supports_hot_switch || node.fenced {
                continue;
            }
            if !node.health.is_failover_eligible() {
                continue;
            }
            let replace = match best {
                None => true,
                Some(current) => compare_candidate(node, current).is_lt(),
            };
            if replace {
                best = Some(node);
            }
        }
        best.map(|n| n.spec.node_id.clone())
    }

    pub fn canonical_summary(&self) -> RigSummarySnapshot {
        let mut healthy_count = 0_usize;
        let mut degraded_count = 0_usize;
        let mut missed_count = 0_usize;
        let mut isolated_count = 0_usize;
        let mut offline_count = 0_usize;
        let mut fenced_count = 0_usize;
        for node in &self.nodes {
            match node.health {
                RigHealth::Healthy => healthy_count += 1,
                RigHealth::Degraded => degraded_count += 1,
                RigHealth::MissedHeartbeat => missed_count += 1,
                RigHealth::Isolated => isolated_count += 1,
                RigHealth::Offline => offline_count += 1,
            }
            if node.fenced {
                fenced_count += 1;
            }
        }
        RigSummarySnapshot {
            rig_id: self.rig_id.clone(),
            active_node_id: self.active_node_id.clone(),
            active_bus: self.active_bus_target(),
            policy_mode: self.policy_mode,
            total_nodes: self.nodes.len(),
            healthy_count,
            degraded_count,
            missed_count,
            isolated_count,
            offline_count,
            fenced_count,
            audit_count: self.audit_log.len(),
            has_pending_confirm: self.pending_confirm.is_some(),
        }
    }

    fn refresh_heartbeat_timeouts(&mut self, now_ms: u64) {
        let interval_ms = u64::from(self.timing.heartbeat_interval_ms);
        let offline_ms = self.timing.offline_timeout_ms();
        for node in &mut self.nodes {
            if node.fenced {
                node.health = RigHealth::Isolated;
                continue;
            }
            let Some(last_ms) = node.last_heartbeat_ms else {
                node.health = RigHealth::Offline;
                continue;
            };
            let elapsed = now_ms.saturating_sub(last_ms);
            if elapsed >= offline_ms {
                node.missed_beats = self.timing.missed_threshold;
                node.health = RigHealth::Offline;
            } else if elapsed >= interval_ms {
                let raw_missed = elapsed / interval_ms;
                let capped = raw_missed.min(u64::from(u8::MAX)) as u8;
                node.missed_beats = capped;
                node.health = RigHealth::MissedHeartbeat;
            }
        }
    }

    fn check_and_fence_split_brain(&mut self, now_ms: u64) -> Option<FailoverDecision> {
        if !self.auto_fence_split_brain {
            return None;
        }
        let active_id = self.active_node_id.clone();
        let mut rogue_idx: Option<usize> = None;
        for (idx, node) in self.nodes.iter().enumerate() {
            if node.spec.node_id == active_id {
                continue;
            }
            if !node.fenced
                && node.claiming_active
                && node.health != RigHealth::Offline
                && node.spec.role != RigRole::Observer
            {
                rogue_idx = Some(idx);
                break;
            }
        }
        let idx = rogue_idx?;
        let rogue_id = self.nodes[idx].spec.node_id.clone();
        self.nodes[idx].fenced = true;
        self.nodes[idx].claiming_active = false;
        self.nodes[idx].health = RigHealth::Isolated;
        let reason_zh = format!("检测到双主裂脑，已自动隔离异常抢主节点 {}", rogue_id);
        self.push_audit(
            now_ms,
            &active_id,
            Some(rogue_id.clone()),
            FailoverTrigger::SplitBrainFencing,
            SwitchDecisionKind::FencedSplitBrain,
            &reason_zh,
        );
        Some(FailoverDecision {
            kind: SwitchDecisionKind::FencedSplitBrain,
            active_node_id: active_id,
            candidate_node_id: Some(rogue_id),
            trigger: FailoverTrigger::SplitBrainFencing,
            bus_command: None,
            reason_zh,
        })
    }

    fn detect_active_fault_trigger(&self, now_ms: u64) -> Option<FailoverTrigger> {
        let active = self.node_runtime(&self.active_node_id)?;
        match active.health {
            RigHealth::Offline => Some(FailoverTrigger::PrimaryOffline),
            RigHealth::MissedHeartbeat | RigHealth::Isolated => {
                Some(FailoverTrigger::PrimaryMissedHeartbeat)
            }
            RigHealth::Degraded => {
                if !active.clock_locked || active.clock_drift_ppm > self.timing.max_clock_drift_ppm
                {
                    return Some(FailoverTrigger::ClockSyncLost);
                }
                if active.dropout_count >= self.timing.audio_dropout_threshold {
                    return Some(FailoverTrigger::AudioDropoutBurst);
                }
                if let Some(since_ms) = active.degraded_since_ms {
                    let elapsed = now_ms.saturating_sub(since_ms);
                    if elapsed >= u64::from(self.timing.degraded_sustained_ms) {
                        return Some(FailoverTrigger::PrimaryDegradedSustained);
                    }
                }
                None
            }
            RigHealth::Healthy => None,
        }
    }

    fn is_cooldown_active(&self, now_ms: u64) -> bool {
        if self.timing.cooldown_ms == 0 {
            return false;
        }
        match self.last_switch_ms {
            None => false,
            Some(last_ms) => now_ms.saturating_sub(last_ms) < u64::from(self.timing.cooldown_ms),
        }
    }

    fn execute_switch(
        &mut self,
        now_ms: u64,
        target_node_id: &str,
        trigger: FailoverTrigger,
        note_zh: &str,
    ) -> FailoverDecision {
        let from_id = self.active_node_id.clone();
        self.active_node_id = target_node_id.to_string();
        self.last_switch_ms = Some(now_ms);
        self.pending_confirm = None;
        let target_bus = self.active_bus_target();
        let bus_command = FailoverBusCommand {
            target_bus,
            target_node_id: target_node_id.to_string(),
            ramp_ms: self.timing.crossfade_ramp_ms,
            trigger,
        };
        let reason_zh = format!("{note_zh}：{from_id} -> {target_node_id}");
        self.push_audit(
            now_ms,
            &from_id,
            Some(target_node_id.to_string()),
            trigger,
            SwitchDecisionKind::SwitchToStandby,
            &reason_zh,
        );
        FailoverDecision {
            kind: SwitchDecisionKind::SwitchToStandby,
            active_node_id: self.active_node_id.clone(),
            candidate_node_id: Some(target_node_id.to_string()),
            trigger,
            bus_command: Some(bus_command),
            reason_zh,
        }
    }

    fn push_audit(
        &mut self,
        timestamp_ms: u64,
        from_node_id: &str,
        to_node_id: Option<String>,
        trigger: FailoverTrigger,
        decision: SwitchDecisionKind,
        detail_zh: &str,
    ) {
        if self.audit_log.len() >= self.audit_capacity {
            let overflow = self.audit_log.len() + 1 - self.audit_capacity;
            self.audit_log.drain(0..overflow);
        }
        let seq = self.next_audit_seq;
        self.next_audit_seq = self.next_audit_seq.saturating_add(1);
        self.audit_log.push(FailoverAuditRecord {
            seq,
            timestamp_ms,
            from_node_id: from_node_id.to_string(),
            to_node_id,
            trigger,
            decision,
            detail_zh: detail_zh.to_string(),
        });
    }
}

fn compare_candidate(lhs: &RigNodeRuntime, rhs: &RigNodeRuntime) -> std::cmp::Ordering {
    let role_rank = |role: RigRole| -> u8 {
        match role {
            RigRole::HotStandby => 0,
            RigRole::ColdSpare => 1,
            RigRole::Primary => 2,
            RigRole::Observer => 3,
        }
    };
    let health_rank = |health: RigHealth| -> u8 {
        match health {
            RigHealth::Healthy => 0,
            RigHealth::Degraded => 1,
            RigHealth::MissedHeartbeat => 2,
            RigHealth::Isolated => 3,
            RigHealth::Offline => 4,
        }
    };
    role_rank(lhs.spec.role)
        .cmp(&role_rank(rhs.spec.role))
        .then_with(|| health_rank(lhs.health).cmp(&health_rank(rhs.health)))
        .then_with(|| lhs.spec.priority.cmp(&rhs.spec.priority))
        .then_with(|| lhs.spec.node_id.cmp(&rhs.spec.node_id))
}

#[cfg(test)]
mod tests;

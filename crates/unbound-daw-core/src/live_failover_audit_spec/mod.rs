use std::fmt;

pub const LIVE_FAILOVER_AUDIT_EXT_KEY: &str = "live_failover_audit_spec_v1";
pub const LIVE_FAILOVER_AUDIT_SCHEMA_VERSION: u32 = 1;
pub const MAX_AUDIT_LOG_EVENTS: usize = 256;
pub const TARGET_SETLIST_SONG_COUNT: usize = 50;
pub const DEFAULT_FAILOVER_RAMP_MS: u32 = 8;
pub const MAX_NODE_COUNT: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum NodeRole {
    Primary,
    HotStandby,
    ColdSpare,
    Observer,
}

impl NodeRole {
    pub fn can_assume_active(self) -> bool {
        matches!(self, Self::Primary | Self::HotStandby | Self::ColdSpare)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Primary => "主控节点",
            Self::HotStandby => "热备节点",
            Self::ColdSpare => "冷备节点",
            Self::Observer => "观察节点",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum NodeHealthStatus {
    Healthy,
    Degraded,
    MissedHeartbeat,
    Isolated,
    Offline,
}

impl NodeHealthStatus {
    pub fn is_switch_eligible(self) -> bool {
        matches!(self, Self::Healthy | Self::Degraded)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Healthy => "健康",
            Self::Degraded => "降级",
            Self::MissedHeartbeat => "心跳丢失",
            Self::Isolated => "已隔离",
            Self::Offline => "离线",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FailoverMode {
    Automatic,
    ManualConfirm,
    LockedOnPrimary,
}

impl FailoverMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Automatic => "自动切换",
            Self::ManualConfirm => "人工确认",
            Self::LockedOnPrimary => "锁定主控",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActiveBusSource {
    PrimaryBus,
    StandbyBus,
}

impl ActiveBusSource {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::PrimaryBus => "主总线",
            Self::StandbyBus => "备用总线",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FailoverReason {
    HeartbeatTimeout,
    JitterDegradedEscalation,
    SplitBrainFenced,
    ManualOperatorSwitch,
    ManualConfirmApproved,
    NodeRecovered,
    CooldownBlocked,
    NoEligibleStandby,
    LockedOnPrimaryBlocked,
    StaleEpochRejected,
    DrillInjectedFault,
}

impl FailoverReason {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::HeartbeatTimeout => "心跳超时",
            Self::JitterDegradedEscalation => "心跳抖动超限升级",
            Self::SplitBrainFenced => "主备脑裂隔离",
            Self::ManualOperatorSwitch => "人工切换指令",
            Self::ManualConfirmApproved => "人工确认放行",
            Self::NodeRecovered => "节点恢复健康",
            Self::CooldownBlocked => "冷却期拦截防抖",
            Self::NoEligibleStandby => "无可用热备节点",
            Self::LockedOnPrimaryBlocked => "锁定主控策略拦截",
            Self::StaleEpochRejected => "过期纪元心跳拒绝",
            Self::DrillInjectedFault => "演练故障注入",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum FailoverEventSeverity {
    Info,
    Warning,
    Critical,
}

impl FailoverEventSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Info => "信息",
            Self::Warning => "告警",
            Self::Critical => "严重",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreloadSlotState {
    Empty,
    Preloading { progress_permille: u16 },
    Ready,
    Active,
    Cooldown,
    Failed { code: u16 },
}

impl PreloadSlotState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Empty => "空槽位",
            Self::Preloading { .. } => "预加载中",
            Self::Ready => "已就绪",
            Self::Active => "当前演出",
            Self::Cooldown => "冷却中",
            Self::Failed { .. } => "加载失败",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum DrillVerdict {
    Pass,
    Warn,
    Fail,
}

impl DrillVerdict {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Pass => "通过",
            Self::Warn => "有条件通过",
            Self::Fail => "未通过",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FailoverAuditError {
    InvalidConfig {
        field: &'static str,
        detail: String,
    },
    EmptyNodes,
    TooManyNodes {
        count: usize,
        max: usize,
    },
    DuplicateNodeId {
        node_id: u32,
    },
    InvalidPrimaryTopology {
        detail: String,
    },
    NodeNotFound {
        node_id: u32,
    },
    StaleEpoch {
        node_id: u32,
        provided: u64,
        current: u64,
    },
    ClockRegression {
        node_id: u32,
        timestamp_ms: u64,
        last_ms: u64,
    },
    NodeFenced {
        node_id: u32,
    },
    InvalidManualTarget {
        node_id: u32,
        detail: String,
    },
    NoPendingConfirmation,
    PendingMismatch {
        expected_node_id: u32,
        got_node_id: u32,
        expected_epoch: u64,
        got_epoch: u64,
    },
    LockedOnPrimary,
    InvalidRingCapacity {
        capacity: usize,
    },
    InvalidPreloadProgress {
        song_id: u64,
        progress_permille: u16,
    },
    InvalidStemCount {
        song_id: u64,
        loaded: u16,
        expected: u16,
    },
}

impl fmt::Display for FailoverAuditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig { field, detail } => {
                write!(f, "配置项 `{field}` 无效：{detail}")
            }
            Self::EmptyNodes => write!(f, "节点拓扑不能为空"),
            Self::TooManyNodes { count, max } => {
                write!(f, "节点数量超出上限：当前 {count}，上限 {max}")
            }
            Self::DuplicateNodeId { node_id } => {
                write!(f, "检测到重复节点编号：{node_id}")
            }
            Self::InvalidPrimaryTopology { detail } => {
                write!(f, "主备拓扑不合法：{detail}")
            }
            Self::NodeNotFound { node_id } => {
                write!(f, "未找到目标节点：{node_id}")
            }
            Self::StaleEpoch {
                node_id,
                provided,
                current,
            } => {
                write!(
                    f,
                    "节点 {node_id} 上报的纪元 {provided} 低于当前纪元 {current}"
                )
            }
            Self::ClockRegression {
                node_id,
                timestamp_ms,
                last_ms,
            } => {
                write!(
                    f,
                    "节点 {node_id} 时间戳回退：当前 {timestamp_ms} 毫秒，上次 {last_ms} 毫秒"
                )
            }
            Self::NodeFenced { node_id } => {
                write!(f, "节点 {node_id} 已被脑裂隔离，拒绝其状态抢占")
            }
            Self::InvalidManualTarget { node_id, detail } => {
                write!(f, "人工切换目标节点 {node_id} 不可用：{detail}")
            }
            Self::NoPendingConfirmation => write!(f, "当前没有待确认的切换请求"),
            Self::PendingMismatch {
                expected_node_id,
                got_node_id,
                expected_epoch,
                got_epoch,
            } => write!(
                f,
                "切换确认参数不匹配：期望节点 {expected_node_id} 纪元 {expected_epoch}，实际节点 {got_node_id} 纪元 {got_epoch}"
            ),
            Self::LockedOnPrimary => write!(f, "当前处于锁定主控策略，已拒绝切换"),
            Self::InvalidRingCapacity { capacity } => {
                write!(
                    f,
                    "环形审计日志容量无效：{capacity}，允许范围 1..={MAX_AUDIT_LOG_EVENTS}"
                )
            }
            Self::InvalidPreloadProgress {
                song_id,
                progress_permille,
            } => {
                write!(
                    f,
                    "曲目 {song_id} 预加载进度千分比越界：{progress_permille}"
                )
            }
            Self::InvalidStemCount {
                song_id,
                loaded,
                expected,
            } => {
                write!(
                    f,
                    "曲目 {song_id} 分轨数量异常：已加载 {loaded}，期望 {expected}"
                )
            }
        }
    }
}

impl std::error::Error for FailoverAuditError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HysteresisConfig {
    pub heartbeat_interval_ms: u64,
    pub miss_timeout_ms: u64,
    pub degraded_jitter_ms: u64,
    pub miss_enter_count: u32,
    pub recovery_stable_count: u32,
    pub switch_cooldown_ms: u64,
    pub failover_ramp_ms: u32,
}

impl Default for HysteresisConfig {
    fn default() -> Self {
        Self {
            heartbeat_interval_ms: 50,
            miss_timeout_ms: 150,
            degraded_jitter_ms: 40,
            miss_enter_count: 3,
            recovery_stable_count: 4,
            switch_cooldown_ms: 1000,
            failover_ramp_ms: DEFAULT_FAILOVER_RAMP_MS,
        }
    }
}

impl HysteresisConfig {
    pub fn validate(&self) -> Result<(), FailoverAuditError> {
        if self.heartbeat_interval_ms == 0 {
            return Err(FailoverAuditError::InvalidConfig {
                field: "heartbeat_interval_ms",
                detail: String::from("必须大于 0"),
            });
        }
        if self.miss_timeout_ms <= self.heartbeat_interval_ms {
            return Err(FailoverAuditError::InvalidConfig {
                field: "miss_timeout_ms",
                detail: String::from("必须大于心跳间隔"),
            });
        }
        if self.degraded_jitter_ms == 0 {
            return Err(FailoverAuditError::InvalidConfig {
                field: "degraded_jitter_ms",
                detail: String::from("必须大于 0"),
            });
        }
        if self.miss_enter_count == 0 {
            return Err(FailoverAuditError::InvalidConfig {
                field: "miss_enter_count",
                detail: String::from("必须至少为 1"),
            });
        }
        if self.recovery_stable_count == 0 {
            return Err(FailoverAuditError::InvalidConfig {
                field: "recovery_stable_count",
                detail: String::from("必须至少为 1"),
            });
        }
        if self.failover_ramp_ms == 0 || self.failover_ramp_ms > 200 {
            return Err(FailoverAuditError::InvalidConfig {
                field: "failover_ramp_ms",
                detail: String::from("必须在 1..=200 毫秒范围内"),
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RedundancyNodeSpec {
    pub node_id: u32,
    pub label: String,
    pub role: NodeRole,
    pub priority: u16,
    pub bus_source: ActiveBusSource,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NodeHeartbeat {
    pub node_id: u32,
    pub timestamp_ms: u64,
    pub jitter_ms: u64,
    pub fencing_epoch: u64,
    pub claims_active: bool,
    pub cpu_permille: u16,
    pub xrun_delta: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NodeRuntimeState {
    pub spec: RedundancyNodeSpec,
    pub health: NodeHealthStatus,
    pub fencing_epoch: u64,
    pub last_heartbeat_ms: u64,
    pub last_jitter_ms: u64,
    pub max_jitter_ms: u64,
    pub consecutive_misses: u32,
    pub consecutive_healthy: u32,
    pub is_fenced: bool,
    pub claims_active: bool,
    pub xrun_total: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FailoverAuditEvent {
    pub seq: u64,
    pub timestamp_ms: u64,
    pub epoch: u64,
    pub severity: FailoverEventSeverity,
    pub reason: FailoverReason,
    pub from_node_id: Option<u32>,
    pub to_node_id: Option<u32>,
    pub message_zh: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FailoverAuditRingLog {
    capacity: usize,
    entries: Vec<Option<FailoverAuditEvent>>,
    head: usize,
    len: usize,
    next_seq: u64,
    dropped_count: u64,
}

impl FailoverAuditRingLog {
    pub fn new(capacity: usize) -> Result<Self, FailoverAuditError> {
        if capacity == 0 || capacity > MAX_AUDIT_LOG_EVENTS {
            return Err(FailoverAuditError::InvalidRingCapacity { capacity });
        }
        Ok(Self {
            capacity,
            entries: vec![None; capacity],
            head: 0,
            len: 0,
            next_seq: 1,
            dropped_count: 0,
        })
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn dropped_count(&self) -> u64 {
        self.dropped_count
    }

    pub fn total_recorded(&self) -> u64 {
        self.next_seq.saturating_sub(1)
    }

    pub fn push(
        &mut self,
        timestamp_ms: u64,
        epoch: u64,
        severity: FailoverEventSeverity,
        reason: FailoverReason,
        from_node_id: Option<u32>,
        to_node_id: Option<u32>,
        message_zh: String,
    ) -> u64 {
        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        let event = FailoverAuditEvent {
            seq,
            timestamp_ms,
            epoch,
            severity,
            reason,
            from_node_id,
            to_node_id,
            message_zh,
        };
        if let Some(slot) = self.entries.get_mut(self.head) {
            *slot = Some(event);
        }
        self.head = (self.head.saturating_add(1)) % self.capacity;
        if self.len < self.capacity {
            self.len = self.len.saturating_add(1);
        } else {
            self.dropped_count = self.dropped_count.saturating_add(1);
        }
        seq
    }

    pub fn latest(&self) -> Option<&FailoverAuditEvent> {
        if self.len == 0 {
            return None;
        }
        let idx = if self.head == 0 {
            self.capacity.saturating_sub(1)
        } else {
            self.head.saturating_sub(1)
        };
        self.entries.get(idx).and_then(Option::as_ref)
    }

    pub fn chronological(&self) -> Vec<&FailoverAuditEvent> {
        let mut out = Vec::with_capacity(self.len);
        if self.len == 0 {
            return out;
        }
        let start = if self.len < self.capacity {
            0
        } else {
            self.head
        };
        for offset in 0..self.len {
            let idx = (start.saturating_add(offset)) % self.capacity;
            if let Some(Some(event)) = self.entries.get(idx) {
                out.push(event);
            }
        }
        out
    }

    pub fn count_by_severity(&self, severity: FailoverEventSeverity) -> usize {
        self.chronological()
            .into_iter()
            .filter(|event| event.severity == severity)
            .count()
    }

    pub fn count_by_reason(&self, reason: FailoverReason) -> usize {
        self.chronological()
            .into_iter()
            .filter(|event| event.reason == reason)
            .count()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FailoverDecisionKind {
    NoChange,
    Switched {
        from_node_id: u32,
        to_node_id: u32,
        target_bus: ActiveBusSource,
        ramp_ms: u32,
    },
    PendingManualConfirm {
        from_node_id: u32,
        to_node_id: u32,
        target_epoch: u64,
    },
    SplitBrainResolved {
        winner_node_id: u32,
        fenced_node_id: u32,
        new_epoch: u64,
    },
    Blocked {
        reason: FailoverReason,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FailoverDecision {
    pub kind: FailoverDecisionKind,
    pub active_node_id: u32,
    pub active_bus: ActiveBusSource,
    pub epoch: u64,
    pub reason: FailoverReason,
    pub message_zh: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PendingFailover {
    pub from_node_id: u32,
    pub to_node_id: u32,
    pub target_epoch: u64,
    pub requested_at_ms: u64,
    pub reason: FailoverReason,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RedundancyAuditMachine {
    mode: FailoverMode,
    hysteresis: HysteresisConfig,
    nodes: Vec<NodeRuntimeState>,
    active_node_id: u32,
    active_bus: ActiveBusSource,
    current_epoch: u64,
    last_switch_ms: Option<u64>,
    split_brain_count: u64,
    switch_count: u64,
    rejected_stale_epoch_count: u64,
    pending: Option<PendingFailover>,
    audit_log: FailoverAuditRingLog,
}

impl RedundancyAuditMachine {
    pub fn new(
        mode: FailoverMode,
        hysteresis: HysteresisConfig,
        specs: Vec<RedundancyNodeSpec>,
        ring_capacity: usize,
        initial_time_ms: u64,
    ) -> Result<Self, FailoverAuditError> {
        hysteresis.validate()?;
        if specs.is_empty() {
            return Err(FailoverAuditError::EmptyNodes);
        }
        if specs.len() > MAX_NODE_COUNT {
            return Err(FailoverAuditError::TooManyNodes {
                count: specs.len(),
                max: MAX_NODE_COUNT,
            });
        }
        let mut seen_ids = Vec::with_capacity(specs.len());
        let mut primary_node: Option<(u32, ActiveBusSource)> = None;
        for spec in &specs {
            if seen_ids.contains(&spec.node_id) {
                return Err(FailoverAuditError::DuplicateNodeId {
                    node_id: spec.node_id,
                });
            }
            seen_ids.push(spec.node_id);
            if spec.role == NodeRole::Primary {
                if primary_node.is_some() {
                    return Err(FailoverAuditError::InvalidPrimaryTopology {
                        detail: String::from("初始拓扑中仅允许存在一个主控节点"),
                    });
                }
                primary_node = Some((spec.node_id, spec.bus_source));
            }
        }
        let (active_node_id, active_bus) = match primary_node {
            Some(pair) => pair,
            None => {
                return Err(FailoverAuditError::InvalidPrimaryTopology {
                    detail: String::from("初始拓扑必须包含一个主控节点"),
                });
            }
        };
        let audit_log = FailoverAuditRingLog::new(ring_capacity)?;
        let nodes = specs
            .into_iter()
            .map(|spec| {
                let is_active = spec.node_id == active_node_id;
                NodeRuntimeState {
                    spec,
                    health: NodeHealthStatus::Healthy,
                    fencing_epoch: 1,
                    last_heartbeat_ms: initial_time_ms,
                    last_jitter_ms: 0,
                    max_jitter_ms: 0,
                    consecutive_misses: 0,
                    consecutive_healthy: 0,
                    is_fenced: false,
                    claims_active: is_active,
                    xrun_total: 0,
                }
            })
            .collect();
        Ok(Self {
            mode,
            hysteresis,
            nodes,
            active_node_id,
            active_bus,
            current_epoch: 1,
            last_switch_ms: None,
            split_brain_count: 0,
            switch_count: 0,
            rejected_stale_epoch_count: 0,
            pending: None,
            audit_log,
        })
    }

    pub fn active_node_id(&self) -> u32 {
        self.active_node_id
    }

    pub fn active_bus(&self) -> ActiveBusSource {
        self.active_bus
    }

    pub fn current_epoch(&self) -> u64 {
        self.current_epoch
    }

    pub fn mode(&self) -> FailoverMode {
        self.mode
    }

    pub fn set_mode(&mut self, mode: FailoverMode) {
        self.mode = mode;
        if mode == FailoverMode::LockedOnPrimary {
            self.pending = None;
        }
    }

    pub fn split_brain_count(&self) -> u64 {
        self.split_brain_count
    }

    pub fn switch_count(&self) -> u64 {
        self.switch_count
    }

    pub fn rejected_stale_epoch_count(&self) -> u64 {
        self.rejected_stale_epoch_count
    }

    pub fn pending_failover(&self) -> Option<&PendingFailover> {
        self.pending.as_ref()
    }

    pub fn audit_log(&self) -> &FailoverAuditRingLog {
        &self.audit_log
    }

    pub fn node_state(&self, node_id: u32) -> Option<&NodeRuntimeState> {
        self.nodes.iter().find(|n| n.spec.node_id == node_id)
    }

    pub fn ingest_heartbeat(
        &mut self,
        hb: NodeHeartbeat,
    ) -> Result<FailoverDecision, FailoverAuditError> {
        let Some(node_idx) = self.nodes.iter().position(|n| n.spec.node_id == hb.node_id) else {
            return Err(FailoverAuditError::NodeNotFound {
                node_id: hb.node_id,
            });
        };

        let last_ms = self.nodes[node_idx].last_heartbeat_ms;
        if hb.timestamp_ms < last_ms {
            return Err(FailoverAuditError::ClockRegression {
                node_id: hb.node_id,
                timestamp_ms: hb.timestamp_ms,
                last_ms,
            });
        }

        if hb.fencing_epoch < self.current_epoch {
            self.rejected_stale_epoch_count = self.rejected_stale_epoch_count.saturating_add(1);
            let msg = format!(
                "已拒绝节点 {} 的过期纪元心跳（上报 {}，当前 {}）",
                hb.node_id, hb.fencing_epoch, self.current_epoch
            );
            self.audit_log.push(
                hb.timestamp_ms,
                self.current_epoch,
                FailoverEventSeverity::Warning,
                FailoverReason::StaleEpochRejected,
                Some(hb.node_id),
                Some(self.active_node_id),
                msg.clone(),
            );
            return Err(FailoverAuditError::StaleEpoch {
                node_id: hb.node_id,
                provided: hb.fencing_epoch,
                current: self.current_epoch,
            });
        }

        if self.nodes[node_idx].is_fenced {
            return Err(FailoverAuditError::NodeFenced {
                node_id: hb.node_id,
            });
        }

        let is_other_claiming_active = hb.claims_active && hb.node_id != self.active_node_id;
        if is_other_claiming_active {
            return Ok(self.resolve_split_brain(hb.node_id, hb.fencing_epoch, hb.timestamp_ms));
        }

        let node = &mut self.nodes[node_idx];
        node.last_heartbeat_ms = hb.timestamp_ms;
        node.last_jitter_ms = hb.jitter_ms;
        if hb.jitter_ms > node.max_jitter_ms {
            node.max_jitter_ms = hb.jitter_ms;
        }
        node.fencing_epoch = hb.fencing_epoch;
        node.claims_active = hb.claims_active;
        node.xrun_total = node.xrun_total.saturating_add(u64::from(hb.xrun_delta));
        node.consecutive_misses = 0;

        let previous_health = node.health;
        let high_jitter = hb.jitter_ms > self.hysteresis.degraded_jitter_ms;
        if high_jitter {
            node.consecutive_healthy = 0;
            node.health = NodeHealthStatus::Degraded;
        } else {
            node.consecutive_healthy = node.consecutive_healthy.saturating_add(1);
            if node.consecutive_healthy >= self.hysteresis.recovery_stable_count
                || previous_health == NodeHealthStatus::Healthy
            {
                node.health = NodeHealthStatus::Healthy;
                if previous_health != NodeHealthStatus::Healthy {
                    let msg = format!(
                        "节点 {} 连续稳定 {} 次，已从{}恢复为健康",
                        hb.node_id,
                        node.consecutive_healthy,
                        previous_health.label_zh()
                    );
                    self.audit_log.push(
                        hb.timestamp_ms,
                        self.current_epoch,
                        FailoverEventSeverity::Info,
                        FailoverReason::NodeRecovered,
                        Some(hb.node_id),
                        Some(hb.node_id),
                        msg,
                    );
                }
            } else {
                node.health = NodeHealthStatus::Degraded;
            }
        }

        Ok(FailoverDecision {
            kind: FailoverDecisionKind::NoChange,
            active_node_id: self.active_node_id,
            active_bus: self.active_bus,
            epoch: self.current_epoch,
            reason: FailoverReason::NodeRecovered,
            message_zh: String::from("心跳已接收，维持当前主备状态"),
        })
    }

    pub fn tick_watchdog(&mut self, now_ms: u64) -> FailoverDecision {
        let mut active_missed = false;
        for node in &mut self.nodes {
            if node.is_fenced || node.health == NodeHealthStatus::Offline {
                continue;
            }
            let elapsed = now_ms.saturating_sub(node.last_heartbeat_ms);
            if elapsed >= self.hysteresis.miss_timeout_ms {
                node.consecutive_misses = node.consecutive_misses.saturating_add(1);
                node.consecutive_healthy = 0;
                if node.consecutive_misses >= self.hysteresis.miss_enter_count {
                    node.health = NodeHealthStatus::MissedHeartbeat;
                    if node.spec.node_id == self.active_node_id {
                        active_missed = true;
                    }
                } else {
                    node.health = NodeHealthStatus::Degraded;
                }
            }
        }

        if !active_missed {
            return FailoverDecision {
                kind: FailoverDecisionKind::NoChange,
                active_node_id: self.active_node_id,
                active_bus: self.active_bus,
                epoch: self.current_epoch,
                reason: FailoverReason::HeartbeatTimeout,
                message_zh: String::from("看门狗巡检正常，未触发切换"),
            };
        }

        self.attempt_failover(now_ms, FailoverReason::HeartbeatTimeout)
    }

    pub fn request_manual_switch(
        &mut self,
        target_node_id: u32,
        now_ms: u64,
    ) -> Result<FailoverDecision, FailoverAuditError> {
        if self.mode == FailoverMode::LockedOnPrimary {
            self.audit_log.push(
                now_ms,
                self.current_epoch,
                FailoverEventSeverity::Warning,
                FailoverReason::LockedOnPrimaryBlocked,
                Some(self.active_node_id),
                Some(target_node_id),
                String::from("当前处于锁定主控策略，已拦截人工切换请求"),
            );
            return Err(FailoverAuditError::LockedOnPrimary);
        }
        let Some(target) = self.nodes.iter().find(|n| n.spec.node_id == target_node_id) else {
            return Err(FailoverAuditError::NodeNotFound {
                node_id: target_node_id,
            });
        };
        if target.is_fenced {
            return Err(FailoverAuditError::InvalidManualTarget {
                node_id: target_node_id,
                detail: String::from("目标节点已被脑裂隔离"),
            });
        }
        if !target.spec.role.can_assume_active() {
            return Err(FailoverAuditError::InvalidManualTarget {
                node_id: target_node_id,
                detail: String::from("观察节点不可接管主控"),
            });
        }
        if !target.health.is_switch_eligible() {
            return Err(FailoverAuditError::InvalidManualTarget {
                node_id: target_node_id,
                detail: format!("目标节点状态为{}，不可切换", target.health.label_zh()),
            });
        }
        let target_bus = target.spec.bus_source;
        Ok(self.commit_switch(
            target_node_id,
            target_bus,
            now_ms,
            FailoverReason::ManualOperatorSwitch,
        ))
    }

    pub fn confirm_pending_failover(
        &mut self,
        target_node_id: u32,
        target_epoch: u64,
        now_ms: u64,
    ) -> Result<FailoverDecision, FailoverAuditError> {
        let Some(pending) = self.pending.clone() else {
            return Err(FailoverAuditError::NoPendingConfirmation);
        };
        if pending.to_node_id != target_node_id || pending.target_epoch != target_epoch {
            return Err(FailoverAuditError::PendingMismatch {
                expected_node_id: pending.to_node_id,
                got_node_id: target_node_id,
                expected_epoch: pending.target_epoch,
                got_epoch: target_epoch,
            });
        }
        let Some(target) = self.nodes.iter().find(|n| n.spec.node_id == target_node_id) else {
            return Err(FailoverAuditError::NodeNotFound {
                node_id: target_node_id,
            });
        };
        if target.is_fenced || !target.health.is_switch_eligible() {
            self.pending = None;
            return Err(FailoverAuditError::InvalidManualTarget {
                node_id: target_node_id,
                detail: String::from("待确认节点已失效或被隔离"),
            });
        }
        let target_bus = target.spec.bus_source;
        self.pending = None;
        Ok(self.commit_switch(
            target_node_id,
            target_bus,
            now_ms,
            FailoverReason::ManualConfirmApproved,
        ))
    }

    pub fn clear_fence(&mut self, node_id: u32, now_ms: u64) -> Result<(), FailoverAuditError> {
        let Some(node) = self.nodes.iter_mut().find(|n| n.spec.node_id == node_id) else {
            return Err(FailoverAuditError::NodeNotFound { node_id });
        };
        node.is_fenced = false;
        node.health = NodeHealthStatus::Degraded;
        node.consecutive_healthy = 0;
        node.fencing_epoch = self.current_epoch;
        node.last_heartbeat_ms = now_ms;
        self.audit_log.push(
            now_ms,
            self.current_epoch,
            FailoverEventSeverity::Info,
            FailoverReason::NodeRecovered,
            Some(node_id),
            Some(node_id),
            format!("节点 {node_id} 已解除隔离，进入降级观察期"),
        );
        Ok(())
    }

    fn resolve_split_brain(
        &mut self,
        challenger_id: u32,
        challenger_epoch: u64,
        timestamp_ms: u64,
    ) -> FailoverDecision {
        self.split_brain_count = self.split_brain_count.saturating_add(1);
        let current_id = self.active_node_id;
        let current_priority = self
            .nodes
            .iter()
            .find(|n| n.spec.node_id == current_id)
            .map(|n| n.spec.priority)
            .unwrap_or(0);
        let challenger_priority = self
            .nodes
            .iter()
            .find(|n| n.spec.node_id == challenger_id)
            .map(|n| n.spec.priority)
            .unwrap_or(0);

        let challenger_wins = challenger_epoch > self.current_epoch
            || (challenger_epoch == self.current_epoch && challenger_priority > current_priority);

        let (winner_id, loser_id) = if challenger_wins {
            (challenger_id, current_id)
        } else {
            (current_id, challenger_id)
        };

        let new_epoch = self.current_epoch.max(challenger_epoch).saturating_add(1);
        self.current_epoch = new_epoch;

        let mut winner_bus = self.active_bus;
        for node in &mut self.nodes {
            if node.spec.node_id == loser_id {
                node.is_fenced = true;
                node.health = NodeHealthStatus::Isolated;
                node.claims_active = false;
            } else if node.spec.node_id == winner_id {
                node.is_fenced = false;
                node.claims_active = true;
                node.fencing_epoch = new_epoch;
                node.last_heartbeat_ms = timestamp_ms;
                winner_bus = node.spec.bus_source;
            }
        }
        self.active_node_id = winner_id;
        self.active_bus = winner_bus;
        self.pending = None;

        let message_zh = format!(
            "检测到主备脑裂：节点 {winner_id} 胜出并晋升至纪元 {new_epoch}，节点 {loser_id} 已隔离"
        );
        self.audit_log.push(
            timestamp_ms,
            new_epoch,
            FailoverEventSeverity::Critical,
            FailoverReason::SplitBrainFenced,
            Some(loser_id),
            Some(winner_id),
            message_zh.clone(),
        );

        FailoverDecision {
            kind: FailoverDecisionKind::SplitBrainResolved {
                winner_node_id: winner_id,
                fenced_node_id: loser_id,
                new_epoch,
            },
            active_node_id: winner_id,
            active_bus: winner_bus,
            epoch: new_epoch,
            reason: FailoverReason::SplitBrainFenced,
            message_zh,
        }
    }

    fn attempt_failover(&mut self, now_ms: u64, reason: FailoverReason) -> FailoverDecision {
        if self.mode == FailoverMode::LockedOnPrimary {
            let msg = String::from("主控心跳超时，但当前锁定主控策略阻止自动切换");
            self.audit_log.push(
                now_ms,
                self.current_epoch,
                FailoverEventSeverity::Critical,
                FailoverReason::LockedOnPrimaryBlocked,
                Some(self.active_node_id),
                None,
                msg.clone(),
            );
            return FailoverDecision {
                kind: FailoverDecisionKind::Blocked {
                    reason: FailoverReason::LockedOnPrimaryBlocked,
                },
                active_node_id: self.active_node_id,
                active_bus: self.active_bus,
                epoch: self.current_epoch,
                reason: FailoverReason::LockedOnPrimaryBlocked,
                message_zh: msg,
            };
        }

        if let Some(last_switch) = self.last_switch_ms {
            if now_ms.saturating_sub(last_switch) < self.hysteresis.switch_cooldown_ms {
                let msg = String::from("切换冷却期未结束，已拦截防抖");
                self.audit_log.push(
                    now_ms,
                    self.current_epoch,
                    FailoverEventSeverity::Warning,
                    FailoverReason::CooldownBlocked,
                    Some(self.active_node_id),
                    None,
                    msg.clone(),
                );
                return FailoverDecision {
                    kind: FailoverDecisionKind::Blocked {
                        reason: FailoverReason::CooldownBlocked,
                    },
                    active_node_id: self.active_node_id,
                    active_bus: self.active_bus,
                    epoch: self.current_epoch,
                    reason: FailoverReason::CooldownBlocked,
                    message_zh: msg,
                };
            }
        }

        let candidate = self
            .nodes
            .iter()
            .filter(|n| {
                n.spec.node_id != self.active_node_id
                    && !n.is_fenced
                    && n.spec.role.can_assume_active()
                    && n.health.is_switch_eligible()
            })
            .max_by_key(|n| (n.health == NodeHealthStatus::Healthy, n.spec.priority))
            .map(|n| (n.spec.node_id, n.spec.bus_source));

        let Some((target_node_id, target_bus)) = candidate else {
            let msg = String::from("主控心跳超时，但当前无符合条件的备用节点");
            self.audit_log.push(
                now_ms,
                self.current_epoch,
                FailoverEventSeverity::Critical,
                FailoverReason::NoEligibleStandby,
                Some(self.active_node_id),
                None,
                msg.clone(),
            );
            return FailoverDecision {
                kind: FailoverDecisionKind::Blocked {
                    reason: FailoverReason::NoEligibleStandby,
                },
                active_node_id: self.active_node_id,
                active_bus: self.active_bus,
                epoch: self.current_epoch,
                reason: FailoverReason::NoEligibleStandby,
                message_zh: msg,
            };
        };

        if self.mode == FailoverMode::ManualConfirm {
            let target_epoch = self.current_epoch.saturating_add(1);
            self.pending = Some(PendingFailover {
                from_node_id: self.active_node_id,
                to_node_id: target_node_id,
                target_epoch,
                requested_at_ms: now_ms,
                reason,
            });
            let msg = format!(
                "已生成待确认切换请求：从节点 {} 切换至节点 {}（目标纪元 {target_epoch}）",
                self.active_node_id, target_node_id
            );
            self.audit_log.push(
                now_ms,
                target_epoch,
                FailoverEventSeverity::Warning,
                reason,
                Some(self.active_node_id),
                Some(target_node_id),
                msg.clone(),
            );
            return FailoverDecision {
                kind: FailoverDecisionKind::PendingManualConfirm {
                    from_node_id: self.active_node_id,
                    to_node_id: target_node_id,
                    target_epoch,
                },
                active_node_id: self.active_node_id,
                active_bus: self.active_bus,
                epoch: self.current_epoch,
                reason,
                message_zh: msg,
            };
        }

        self.commit_switch(target_node_id, target_bus, now_ms, reason)
    }

    fn commit_switch(
        &mut self,
        target_node_id: u32,
        target_bus: ActiveBusSource,
        now_ms: u64,
        reason: FailoverReason,
    ) -> FailoverDecision {
        let from_node_id = self.active_node_id;
        let new_epoch = self.current_epoch.saturating_add(1);
        self.current_epoch = new_epoch;
        self.active_node_id = target_node_id;
        self.active_bus = target_bus;
        self.last_switch_ms = Some(now_ms);
        self.switch_count = self.switch_count.saturating_add(1);

        for node in &mut self.nodes {
            if node.spec.node_id == target_node_id {
                node.claims_active = true;
                node.fencing_epoch = new_epoch;
                node.last_heartbeat_ms = now_ms;
            } else if node.spec.node_id == from_node_id {
                node.claims_active = false;
            }
        }

        let ramp_ms = self.hysteresis.failover_ramp_ms;
        let message_zh = format!(
            "已完成主备切换：节点 {from_node_id} -> 节点 {target_node_id}（{}，斜坡 {ramp_ms} 毫秒，纪元 {new_epoch}）",
            target_bus.label_zh()
        );
        self.audit_log.push(
            now_ms,
            new_epoch,
            FailoverEventSeverity::Critical,
            reason,
            Some(from_node_id),
            Some(target_node_id),
            message_zh.clone(),
        );

        FailoverDecision {
            kind: FailoverDecisionKind::Switched {
                from_node_id,
                to_node_id: target_node_id,
                target_bus,
                ramp_ms,
            },
            active_node_id: target_node_id,
            active_bus: target_bus,
            epoch: new_epoch,
            reason,
            message_zh,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SongPreloadSnapshot {
    pub song_id: u64,
    pub slot_index: u16,
    pub state: PreloadSlotState,
    pub loaded_stems: u16,
    pub expected_stems: u16,
    pub memory_kib: u64,
    pub checksum_verified: bool,
    pub standby_mirrored: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreloadAuditPolicy {
    pub target_song_count: usize,
    pub max_memory_kib: u64,
    pub warn_unmirrored_count: usize,
}

impl Default for PreloadAuditPolicy {
    fn default() -> Self {
        Self {
            target_song_count: TARGET_SETLIST_SONG_COUNT,
            max_memory_kib: 8 * 1024 * 1024,
            warn_unmirrored_count: 0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetlistPreloadAuditReport {
    pub target_song_count: usize,
    pub total_slots: usize,
    pub ready_or_active_count: usize,
    pub preloading_count: usize,
    pub cooldown_count: usize,
    pub empty_count: usize,
    pub failed_count: usize,
    pub unverified_checksum_count: usize,
    pub unmirrored_count: usize,
    pub total_memory_kib: u64,
    pub memory_over_budget: bool,
    pub completeness_permille: u16,
    pub verdict: DrillVerdict,
    pub findings_zh: Vec<String>,
}

pub fn evaluate_preload_completeness(
    snapshots: &[SongPreloadSnapshot],
    policy: &PreloadAuditPolicy,
) -> Result<SetlistPreloadAuditReport, FailoverAuditError> {
    if policy.target_song_count == 0 {
        return Err(FailoverAuditError::InvalidConfig {
            field: "target_song_count",
            detail: String::from("目标曲目数必须大于 0"),
        });
    }

    let mut ready_or_active_count = 0usize;
    let mut preloading_count = 0usize;
    let mut cooldown_count = 0usize;
    let mut empty_count = 0usize;
    let mut failed_count = 0usize;
    let mut unverified_checksum_count = 0usize;
    let mut unmirrored_count = 0usize;
    let mut total_memory_kib = 0u64;
    let mut findings_zh = Vec::new();

    for snap in snapshots {
        if snap.loaded_stems > snap.expected_stems {
            return Err(FailoverAuditError::InvalidStemCount {
                song_id: snap.song_id,
                loaded: snap.loaded_stems,
                expected: snap.expected_stems,
            });
        }
        if let PreloadSlotState::Preloading { progress_permille } = snap.state {
            if progress_permille > 1000 {
                return Err(FailoverAuditError::InvalidPreloadProgress {
                    song_id: snap.song_id,
                    progress_permille,
                });
            }
        }

        total_memory_kib = total_memory_kib.saturating_add(snap.memory_kib);

        match snap.state {
            PreloadSlotState::Ready | PreloadSlotState::Active => {
                if snap.loaded_stems == snap.expected_stems && snap.checksum_verified {
                    ready_or_active_count = ready_or_active_count.saturating_add(1);
                } else {
                    if !snap.checksum_verified {
                        unverified_checksum_count = unverified_checksum_count.saturating_add(1);
                    }
                    findings_zh.push(format!(
                        "曲目 {} 状态为{}，但分轨或校验未完备",
                        snap.song_id,
                        snap.state.label_zh()
                    ));
                }
                if !snap.standby_mirrored {
                    unmirrored_count = unmirrored_count.saturating_add(1);
                }
            }
            PreloadSlotState::Preloading { .. } => {
                preloading_count = preloading_count.saturating_add(1);
            }
            PreloadSlotState::Cooldown => {
                cooldown_count = cooldown_count.saturating_add(1);
            }
            PreloadSlotState::Empty => {
                empty_count = empty_count.saturating_add(1);
            }
            PreloadSlotState::Failed { code } => {
                failed_count = failed_count.saturating_add(1);
                findings_zh.push(format!("曲目 {} 预加载失败，错误码 {code}", snap.song_id));
            }
        }
    }

    let capped_ready = ready_or_active_count.min(policy.target_song_count);
    let permille =
        ((capped_ready as u128).saturating_mul(1000) / (policy.target_song_count as u128)) as u16;
    let memory_over_budget = total_memory_kib > policy.max_memory_kib;

    if snapshots.len() < policy.target_song_count {
        findings_zh.push(format!(
            "曲目槽位数量不足：当前 {}，目标 {}",
            snapshots.len(),
            policy.target_song_count
        ));
    }
    if memory_over_budget {
        findings_zh.push(format!(
            "预加载内存超出预算：当前 {total_memory_kib} KiB，上限 {} KiB",
            policy.max_memory_kib
        ));
    }
    if unmirrored_count > policy.warn_unmirrored_count {
        findings_zh.push(format!(
            "存在 {unmirrored_count} 首就绪曲目尚未同步到备机镜像"
        ));
    }

    let verdict = if failed_count > 0
        || memory_over_budget
        || snapshots.len() < policy.target_song_count
        || unverified_checksum_count > 0
    {
        DrillVerdict::Fail
    } else if preloading_count > 0
        || empty_count > 0
        || unmirrored_count > policy.warn_unmirrored_count
        || permille < 1000
    {
        DrillVerdict::Warn
    } else {
        DrillVerdict::Pass
    };

    Ok(SetlistPreloadAuditReport {
        target_song_count: policy.target_song_count,
        total_slots: snapshots.len(),
        ready_or_active_count,
        preloading_count,
        cooldown_count,
        empty_count,
        failed_count,
        unverified_checksum_count,
        unmirrored_count,
        total_memory_kib,
        memory_over_budget,
        completeness_permille: permille,
        verdict,
        findings_zh,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DrillAuditSummary {
    pub schema_version: u32,
    pub active_node_id: u32,
    pub active_bus: ActiveBusSource,
    pub epoch: u64,
    pub switch_count: u64,
    pub split_brain_count: u64,
    pub rejected_stale_epoch_count: u64,
    pub audit_log_len: usize,
    pub audit_log_dropped: u64,
    pub preload_report: SetlistPreloadAuditReport,
    pub overall_verdict: DrillVerdict,
    pub summary_zh: String,
}

impl RedundancyAuditMachine {
    pub fn build_drill_summary(
        &self,
        snapshots: &[SongPreloadSnapshot],
        policy: &PreloadAuditPolicy,
    ) -> Result<DrillAuditSummary, FailoverAuditError> {
        let preload_report = evaluate_preload_completeness(snapshots, policy)?;
        let has_fenced_node = self.nodes.iter().any(|n| n.is_fenced);
        let overall_verdict = if preload_report.verdict == DrillVerdict::Fail || has_fenced_node {
            DrillVerdict::Fail
        } else if preload_report.verdict == DrillVerdict::Warn
            || self.split_brain_count > 0
            || self.pending.is_some()
        {
            DrillVerdict::Warn
        } else {
            DrillVerdict::Pass
        };

        let summary_zh = format!(
            "演练结论：{}｜当前主控节点：{}（{}，纪元 {}）｜切换次数：{}｜脑裂事件：{}｜曲目完整度：{}‰",
            overall_verdict.label_zh(),
            self.active_node_id,
            self.active_bus.label_zh(),
            self.current_epoch,
            self.switch_count,
            self.split_brain_count,
            preload_report.completeness_permille,
        );

        Ok(DrillAuditSummary {
            schema_version: LIVE_FAILOVER_AUDIT_SCHEMA_VERSION,
            active_node_id: self.active_node_id,
            active_bus: self.active_bus,
            epoch: self.current_epoch,
            switch_count: self.switch_count,
            split_brain_count: self.split_brain_count,
            rejected_stale_epoch_count: self.rejected_stale_epoch_count,
            audit_log_len: self.audit_log.len(),
            audit_log_dropped: self.audit_log.dropped_count(),
            preload_report,
            overall_verdict,
            summary_zh,
        })
    }
}

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DanteLinkNetwork {
    Primary,
    Secondary,
}

impl DanteLinkNetwork {
    pub fn peer(self) -> Self {
        match self {
            Self::Primary => Self::Secondary,
            Self::Secondary => Self::Primary,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Primary => "主网(Primary)",
            Self::Secondary => "备网(Secondary)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LinkHealthGrade {
    Healthy,
    Degraded,
    Critical,
    Offline,
}

impl LinkHealthGrade {
    pub fn is_usable(self) -> bool {
        !matches!(self, Self::Offline)
    }

    pub fn is_healthy(self) -> bool {
        matches!(self, Self::Healthy)
    }

    pub fn severity_rank(self) -> u8 {
        match self {
            Self::Healthy => 0,
            Self::Degraded => 1,
            Self::Critical => 2,
            Self::Offline => 3,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Healthy => "健康",
            Self::Degraded => "降级",
            Self::Critical => "严重告警",
            Self::Offline => "离线",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlowRedundancyMode {
    DualRedundant,
    PrimaryOnly,
    SecondaryOnly,
}

impl FlowRedundancyMode {
    pub fn supports_seamless_failover(self) -> bool {
        matches!(self, Self::DualRedundant)
    }

    pub fn allows_link(self, link: DanteLinkNetwork) -> bool {
        match (self, link) {
            (Self::DualRedundant, _) => true,
            (Self::PrimaryOnly, DanteLinkNetwork::Primary) => true,
            (Self::SecondaryOnly, DanteLinkNetwork::Secondary) => true,
            _ => false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailoverReason {
    LinkOffline,
    PacketLossCritical,
    JitterCritical,
    LatencyCritical,
    CrcBurst,
    RecoveredAutoRevert,
    ManualOperatorSwitch,
    EmergencyShowLockBypass,
}

impl FailoverReason {
    pub fn is_emergency(self) -> bool {
        matches!(
            self,
            Self::LinkOffline
                | Self::PacketLossCritical
                | Self::JitterCritical
                | Self::LatencyCritical
                | Self::CrcBurst
                | Self::EmergencyShowLockBypass
        )
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::LinkOffline => "链路离线",
            Self::PacketLossCritical => "丢包率超限",
            Self::JitterCritical => "抖动超限",
            Self::LatencyCritical => "时延超限",
            Self::CrcBurst => "校验错误突发",
            Self::RecoveredAutoRevert => "链路恢复自动回切",
            Self::ManualOperatorSwitch => "操作员手动切换",
            Self::EmergencyShowLockBypass => "演出锁定下紧急旁路切换",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailoverDecision {
    Stay,
    Switch {
        from: DanteLinkNetwork,
        to: DanteLinkNetwork,
        seamless: bool,
        reason: FailoverReason,
    },
    DegradeSinglePath {
        active: DanteLinkNetwork,
        reason: FailoverReason,
    },
    BlockedByShowLock {
        current: DanteLinkNetwork,
        requested: DanteLinkNetwork,
        mode: ShowLockMode,
    },
    BlockedByCooldown {
        current: DanteLinkNetwork,
        remaining_ms: u64,
    },
    BlockedBySwitchStorm {
        current: DanteLinkNetwork,
        window_switches: usize,
    },
    BlockedByStandbyUnusable {
        current: DanteLinkNetwork,
        standby_grade: LinkHealthGrade,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClockRole {
    PreferredLeader,
    Leader,
    Follower,
    Holdover,
    Freerun,
}

impl ClockRole {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::PreferredLeader => "首选主时钟",
            Self::Leader => "主时钟",
            Self::Follower => "从时钟",
            Self::Holdover => "保持模式",
            Self::Freerun => "自由振荡",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShowLockMode {
    Unlocked,
    PreventAutoRevert,
    FreezeTopology,
}

impl ShowLockMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Unlocked => "未锁定",
            Self::PreventAutoRevert => "防自动回切锁定",
            Self::FreezeTopology => "拓扑冻结锁定",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DanteFailoverError {
    InvalidPolicy(String),
    InvalidSample(String),
    UnknownFlow(String),
    DuplicateFlow(String),
    UnknownClockNode(String),
    DuplicateClockNode(String),
    NoUsableClockCandidate,
    TimestampRegression {
        previous_ms: u64,
        received_ms: u64,
    },
    ShowLockActive {
        mode: ShowLockMode,
        detail: String,
    },
    EmptyOperatorName,
    EmptyReasonText,
    StandbyLinkOffline {
        link: DanteLinkNetwork,
    },
    ModeDisallowsLink {
        flow_id: String,
        link: DanteLinkNetwork,
    },
}

impl fmt::Display for DanteFailoverError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPolicy(msg) => write!(f, "策略配置无效：{}", msg),
            Self::InvalidSample(msg) => write!(f, "遥测采样无效：{}", msg),
            Self::UnknownFlow(id) => write!(f, "未找到音频流：{}", id),
            Self::DuplicateFlow(id) => write!(f, "音频流标识重复：{}", id),
            Self::UnknownClockNode(id) => write!(f, "未找到时钟节点：{}", id),
            Self::DuplicateClockNode(id) => write!(f, "时钟节点标识重复：{}", id),
            Self::NoUsableClockCandidate => write!(f, "没有可用于重选仲裁的健康时钟候选节点"),
            Self::TimestampRegression {
                previous_ms,
                received_ms,
            } => write!(
                f,
                "采样时间戳发生回退：上一时刻 {} 毫秒，当前 {} 毫秒",
                previous_ms, received_ms
            ),
            Self::ShowLockActive { mode, detail } => {
                write!(f, "当前处于演出锁定状态（{}）：{}", mode.label_zh(), detail)
            }
            Self::EmptyOperatorName => write!(f, "操作员名称不能为空"),
            Self::EmptyReasonText => write!(f, "操作原因说明不能为空"),
            Self::StandbyLinkOffline { link } => {
                write!(f, "目标切换链路当前离线：{}", link.label_zh())
            }
            Self::ModeDisallowsLink { flow_id, link } => write!(
                f,
                "音频流 {} 的冗余模式不允许使用链路 {}",
                flow_id,
                link.label_zh()
            ),
        }
    }
}

impl Error for DanteFailoverError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkHealthPolicy {
    pub sample_window_size: usize,
    pub warn_loss_ppm: u32,
    pub critical_loss_ppm: u32,
    pub warn_jitter_us: u32,
    pub critical_jitter_us: u32,
    pub warn_latency_us: u32,
    pub critical_latency_us: u32,
    pub crc_error_penalty_per_event: u32,
    pub max_crc_penalty: u32,
    pub healthy_score_floor: u8,
    pub degraded_score_floor: u8,
    pub recover_hysteresis_score: u8,
}

impl Default for LinkHealthPolicy {
    fn default() -> Self {
        Self {
            sample_window_size: 8,
            warn_loss_ppm: 500,
            critical_loss_ppm: 5_000,
            warn_jitter_us: 250,
            critical_jitter_us: 1_000,
            warn_latency_us: 1_000,
            critical_latency_us: 5_000,
            crc_error_penalty_per_event: 4,
            max_crc_penalty: 40,
            healthy_score_floor: 80,
            degraded_score_floor: 50,
            recover_hysteresis_score: 5,
        }
    }
}

impl LinkHealthPolicy {
    pub fn validate(&self) -> Result<(), DanteFailoverError> {
        if self.sample_window_size == 0 || self.sample_window_size > 256 {
            return Err(DanteFailoverError::InvalidPolicy(
                "采样窗口大小必须在 1 到 256 之间".to_string(),
            ));
        }
        if self.warn_loss_ppm >= self.critical_loss_ppm || self.critical_loss_ppm > 1_000_000 {
            return Err(DanteFailoverError::InvalidPolicy(
                "丢包率阈值必须满足 告警 < 严重 <= 1000000 ppm".to_string(),
            ));
        }
        if self.warn_jitter_us >= self.critical_jitter_us {
            return Err(DanteFailoverError::InvalidPolicy(
                "抖动阈值必须满足 告警 < 严重".to_string(),
            ));
        }
        if self.warn_latency_us >= self.critical_latency_us {
            return Err(DanteFailoverError::InvalidPolicy(
                "时延阈值必须满足 告警 < 严重".to_string(),
            ));
        }
        if self.healthy_score_floor <= self.degraded_score_floor || self.healthy_score_floor > 100 {
            return Err(DanteFailoverError::InvalidPolicy(
                "健康评分下限必须大于降级评分下限且不超过 100".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkTelemetrySample {
    pub timestamp_ms: u64,
    pub link_up: bool,
    pub packet_loss_ppm: u32,
    pub jitter_us: u32,
    pub latency_us: u32,
    pub crc_errors: u32,
    pub multicast_drop_count: u32,
    pub ptp_offset_ns: i64,
}

impl LinkTelemetrySample {
    pub fn validate(&self) -> Result<(), DanteFailoverError> {
        if self.packet_loss_ppm > 1_000_000 {
            return Err(DanteFailoverError::InvalidSample(
                "丢包率不能超过 1000000 ppm".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkHealthReport {
    pub link: DanteLinkNetwork,
    pub timestamp_ms: u64,
    pub score: u8,
    pub grade: LinkHealthGrade,
    pub avg_loss_ppm: u32,
    pub max_jitter_us: u32,
    pub avg_latency_us: u32,
    pub total_crc_errors: u32,
    pub total_multicast_drops: u32,
    pub consecutive_bad: u32,
    pub consecutive_good: u32,
    pub primary_reason: Option<FailoverReason>,
}

#[derive(Debug, Clone)]
struct LinkMonitorState {
    samples: VecDeque<LinkTelemetrySample>,
    last_timestamp_ms: Option<u64>,
    last_report: LinkHealthReport,
}

impl LinkMonitorState {
    fn new(link: DanteLinkNetwork) -> Self {
        Self {
            samples: VecDeque::new(),
            last_timestamp_ms: None,
            last_report: LinkHealthReport {
                link,
                timestamp_ms: 0,
                score: 0,
                grade: LinkHealthGrade::Offline,
                avg_loss_ppm: 0,
                max_jitter_us: 0,
                avg_latency_us: 0,
                total_crc_errors: 0,
                total_multicast_drops: 0,
                consecutive_bad: 0,
                consecutive_good: 0,
                primary_reason: Some(FailoverReason::LinkOffline),
            },
        }
    }

    fn ingest(
        &mut self,
        sample: LinkTelemetrySample,
        policy: &LinkHealthPolicy,
    ) -> Result<LinkHealthReport, DanteFailoverError> {
        sample.validate()?;
        if let Some(prev) = self.last_timestamp_ms
            && sample.timestamp_ms < prev
        {
            return Err(DanteFailoverError::TimestampRegression {
                previous_ms: prev,
                received_ms: sample.timestamp_ms,
            });
        }
        self.last_timestamp_ms = Some(sample.timestamp_ms);
        self.samples.push_back(sample.clone());
        while self.samples.len() > policy.sample_window_size {
            let _ = self.samples.pop_front();
        }

        let report = self.evaluate(&sample, policy);
        self.last_report = report.clone();
        Ok(report)
    }

    fn evaluate(
        &self,
        latest: &LinkTelemetrySample,
        policy: &LinkHealthPolicy,
    ) -> LinkHealthReport {
        if !latest.link_up {
            return LinkHealthReport {
                link: self.last_report.link,
                timestamp_ms: latest.timestamp_ms,
                score: 0,
                grade: LinkHealthGrade::Offline,
                avg_loss_ppm: latest.packet_loss_ppm,
                max_jitter_us: latest.jitter_us,
                avg_latency_us: latest.latency_us,
                total_crc_errors: latest.crc_errors,
                total_multicast_drops: latest.multicast_drop_count,
                consecutive_bad: self.last_report.consecutive_bad.saturating_add(1),
                consecutive_good: 0,
                primary_reason: Some(FailoverReason::LinkOffline),
            };
        }

        let count = self.samples.len().max(1) as u64;
        let mut loss_sum = 0u64;
        let mut latency_sum = 0u64;
        let mut max_jitter = 0u32;
        let mut crc_total = 0u32;
        let mut mcast_total = 0u32;

        for item in &self.samples {
            if item.link_up {
                loss_sum = loss_sum.saturating_add(u64::from(item.packet_loss_ppm));
                latency_sum = latency_sum.saturating_add(u64::from(item.latency_us));
                max_jitter = max_jitter.max(item.jitter_us);
                crc_total = crc_total.saturating_add(item.crc_errors);
                mcast_total = mcast_total.saturating_add(item.multicast_drop_count);
            }
        }

        let avg_loss_ppm = (loss_sum / count) as u32;
        let avg_latency_us = (latency_sum / count) as u32;

        let loss_penalty = scaled_penalty(
            avg_loss_ppm,
            policy.warn_loss_ppm,
            policy.critical_loss_ppm,
            45,
        );
        let jitter_penalty = scaled_penalty(
            max_jitter,
            policy.warn_jitter_us,
            policy.critical_jitter_us,
            30,
        );
        let latency_penalty = scaled_penalty(
            avg_latency_us,
            policy.warn_latency_us,
            policy.critical_latency_us,
            20,
        );
        let crc_penalty = crc_total
            .saturating_mul(policy.crc_error_penalty_per_event)
            .min(policy.max_crc_penalty);

        let total_penalty = loss_penalty
            .saturating_add(jitter_penalty)
            .saturating_add(latency_penalty)
            .saturating_add(crc_penalty);
        let score = 100u32.saturating_sub(total_penalty) as u8;

        let mut primary_reason = None;
        if latest.packet_loss_ppm >= policy.critical_loss_ppm
            || avg_loss_ppm >= policy.critical_loss_ppm
        {
            primary_reason = Some(FailoverReason::PacketLossCritical);
        } else if latest.jitter_us >= policy.critical_jitter_us
            || max_jitter >= policy.critical_jitter_us
        {
            primary_reason = Some(FailoverReason::JitterCritical);
        } else if latest.latency_us >= policy.critical_latency_us
            || avg_latency_us >= policy.critical_latency_us
        {
            primary_reason = Some(FailoverReason::LatencyCritical);
        } else if crc_penalty >= policy.max_crc_penalty && policy.max_crc_penalty > 0 {
            primary_reason = Some(FailoverReason::CrcBurst);
        }

        let recovering_from_bad = self.last_report.grade != LinkHealthGrade::Healthy;
        let healthy_gate = if recovering_from_bad {
            policy
                .healthy_score_floor
                .saturating_add(policy.recover_hysteresis_score)
                .min(100)
        } else {
            policy.healthy_score_floor
        };

        let grade = if primary_reason.is_some() || score < policy.degraded_score_floor {
            LinkHealthGrade::Critical
        } else if score >= healthy_gate {
            LinkHealthGrade::Healthy
        } else {
            LinkHealthGrade::Degraded
        };

        let (consecutive_bad, consecutive_good) = match grade {
            LinkHealthGrade::Healthy => (0, self.last_report.consecutive_good.saturating_add(1)),
            LinkHealthGrade::Degraded => (self.last_report.consecutive_bad, 0),
            LinkHealthGrade::Critical | LinkHealthGrade::Offline => {
                (self.last_report.consecutive_bad.saturating_add(1), 0)
            }
        };

        LinkHealthReport {
            link: self.last_report.link,
            timestamp_ms: latest.timestamp_ms,
            score,
            grade,
            avg_loss_ppm,
            max_jitter_us: max_jitter,
            avg_latency_us,
            total_crc_errors: crc_total,
            total_multicast_drops: mcast_total,
            consecutive_bad,
            consecutive_good,
            primary_reason,
        }
    }
}

fn scaled_penalty(value: u32, warn: u32, critical: u32, max_points: u32) -> u32 {
    if value <= warn {
        return 0;
    }
    if value >= critical {
        return max_points;
    }
    let span = critical.saturating_sub(warn).max(1);
    let excess = value.saturating_sub(warn);
    let num = u64::from(excess).saturating_mul(u64::from(max_points));
    (num / u64::from(span)) as u32
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FailoverPolicy {
    pub bad_samples_to_switch: u32,
    pub good_samples_to_revert: u32,
    pub switch_cooldown_ms: u64,
    pub storm_window_ms: u64,
    pub max_switches_per_window: usize,
    pub auto_revert_enabled: bool,
    pub emergency_bypass_freeze_on_offline: bool,
    pub max_audit_entries: usize,
}

impl Default for FailoverPolicy {
    fn default() -> Self {
        Self {
            bad_samples_to_switch: 2,
            good_samples_to_revert: 5,
            switch_cooldown_ms: 2_000,
            storm_window_ms: 30_000,
            max_switches_per_window: 4,
            auto_revert_enabled: true,
            emergency_bypass_freeze_on_offline: true,
            max_audit_entries: 128,
        }
    }
}

impl FailoverPolicy {
    pub fn validate(&self) -> Result<(), DanteFailoverError> {
        if self.bad_samples_to_switch == 0 {
            return Err(DanteFailoverError::InvalidPolicy(
                "触发切换所需的连续异常采样数必须大于 0".to_string(),
            ));
        }
        if self.good_samples_to_revert == 0 {
            return Err(DanteFailoverError::InvalidPolicy(
                "触发回切所需的连续健康采样数必须大于 0".to_string(),
            ));
        }
        if self.max_switches_per_window == 0 {
            return Err(DanteFailoverError::InvalidPolicy(
                "窗口内最大切换次数必须大于 0".to_string(),
            ));
        }
        if self.max_audit_entries == 0 {
            return Err(DanteFailoverError::InvalidPolicy(
                "审计日志容量必须大于 0".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DanteFlowState {
    pub flow_id: String,
    pub label: String,
    pub mode: FlowRedundancyMode,
    pub active_link: DanteLinkNetwork,
    pub standby_ready: bool,
    pub glitch_free_armed: bool,
    pub last_switch_ms: Option<u64>,
    pub switch_count: u64,
    pub degraded_single_path: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FailoverEvent {
    pub sequence: u64,
    pub timestamp_ms: u64,
    pub flow_id: String,
    pub from: DanteLinkNetwork,
    pub to: DanteLinkNetwork,
    pub seamless: bool,
    pub reason: FailoverReason,
    pub active_score: u8,
    pub target_score: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HoldoverPolicy {
    pub sync_timeout_ms: u64,
    pub warning_holdover_ms: u64,
    pub max_holdover_ms: u64,
    pub max_drift_ppb: u32,
    pub max_offset_jump_ns: i64,
    pub reclaim_stability_ms: u64,
}

impl Default for HoldoverPolicy {
    fn default() -> Self {
        Self {
            sync_timeout_ms: 500,
            warning_holdover_ms: 10_000,
            max_holdover_ms: 60_000,
            max_drift_ppb: 500,
            max_offset_jump_ns: 50_000,
            reclaim_stability_ms: 5_000,
        }
    }
}

impl HoldoverPolicy {
    pub fn validate(&self) -> Result<(), DanteFailoverError> {
        if self.sync_timeout_ms == 0 {
            return Err(DanteFailoverError::InvalidPolicy(
                "时钟同步超时时间必须大于 0".to_string(),
            ));
        }
        if self.warning_holdover_ms >= self.max_holdover_ms {
            return Err(DanteFailoverError::InvalidPolicy(
                "保持告警时间必须小于最大保持时间".to_string(),
            ));
        }
        if self.max_offset_jump_ns <= 0 {
            return Err(DanteFailoverError::InvalidPolicy(
                "最大允许时钟偏移跳变必须大于 0".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClockNodeState {
    pub node_id: String,
    pub label: String,
    pub priority1: u8,
    pub priority2: u8,
    pub clock_class: u8,
    pub clock_accuracy_ns: u32,
    pub preferred_leader: bool,
    pub link_available: bool,
    pub synced: bool,
    pub offset_ns: i64,
    pub last_sync_ms: u64,
    pub stable_uptime_ms: u64,
}

impl ClockNodeState {
    pub fn is_eligible(&self, now_ms: u64, policy: &HoldoverPolicy) -> bool {
        if !self.link_available || !self.synced {
            return false;
        }
        if now_ms.saturating_sub(self.last_sync_ms) > policy.sync_timeout_ms {
            return false;
        }
        if self.offset_ns.unsigned_abs() > policy.max_offset_jump_ns.unsigned_abs() {
            return false;
        }
        true
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HoldoverStatus {
    pub active: bool,
    pub entered_at_ms: Option<u64>,
    pub elapsed_ms: u64,
    pub estimated_drift_ns: i64,
    pub warning_reached: bool,
    pub expired: bool,
}

impl Default for HoldoverStatus {
    fn default() -> Self {
        Self {
            active: false,
            entered_at_ms: None,
            elapsed_ms: 0,
            estimated_drift_ns: 0,
            warning_reached: false,
            expired: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClockElectionResult {
    pub timestamp_ms: u64,
    pub previous_leader_id: Option<String>,
    pub selected_leader_id: Option<String>,
    pub role: ClockRole,
    pub used_preferred_leader: bool,
    pub holdover: HoldoverStatus,
    pub tie_break_reason: String,
    pub candidates_evaluated: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShowLockState {
    pub mode: ShowLockMode,
    pub locked_at_ms: Option<u64>,
    pub operator: Option<String>,
    pub reason: Option<String>,
    pub pinned_link: Option<DanteLinkNetwork>,
    pub pinned_leader_id: Option<String>,
    pub override_count: u64,
}

impl Default for ShowLockState {
    fn default() -> Self {
        Self {
            mode: ShowLockMode::Unlocked,
            locked_at_ms: None,
            operator: None,
            reason: None,
            pinned_link: None,
            pinned_leader_id: None,
            override_count: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditEntry {
    pub sequence: u64,
    pub timestamp_ms: u64,
    pub category: String,
    pub detail: String,
}

#[derive(Debug, Clone)]
pub struct DanteRedundantFailoverController {
    health_policy: LinkHealthPolicy,
    failover_policy: FailoverPolicy,
    holdover_policy: HoldoverPolicy,
    primary_monitor: LinkMonitorState,
    secondary_monitor: LinkMonitorState,
    flows: BTreeMap<String, DanteFlowState>,
    clock_nodes: BTreeMap<String, ClockNodeState>,
    active_leader_id: Option<String>,
    clock_role: ClockRole,
    holdover: HoldoverStatus,
    show_lock: ShowLockState,
    switch_timestamps_ms: VecDeque<u64>,
    failover_history: VecDeque<FailoverEvent>,
    audit_log: VecDeque<AuditEntry>,
    next_sequence: u64,
    clock_now_ms: u64,
}

impl DanteRedundantFailoverController {
    pub fn new(
        health_policy: LinkHealthPolicy,
        failover_policy: FailoverPolicy,
        holdover_policy: HoldoverPolicy,
    ) -> Result<Self, DanteFailoverError> {
        health_policy.validate()?;
        failover_policy.validate()?;
        holdover_policy.validate()?;
        Ok(Self {
            health_policy,
            failover_policy,
            holdover_policy,
            primary_monitor: LinkMonitorState::new(DanteLinkNetwork::Primary),
            secondary_monitor: LinkMonitorState::new(DanteLinkNetwork::Secondary),
            flows: BTreeMap::new(),
            clock_nodes: BTreeMap::new(),
            active_leader_id: None,
            clock_role: ClockRole::Freerun,
            holdover: HoldoverStatus::default(),
            show_lock: ShowLockState::default(),
            switch_timestamps_ms: VecDeque::new(),
            failover_history: VecDeque::new(),
            audit_log: VecDeque::new(),
            next_sequence: 1,
            clock_now_ms: 0,
        })
    }

    pub fn register_flow(
        &mut self,
        flow_id: impl Into<String>,
        label: impl Into<String>,
        mode: FlowRedundancyMode,
        initial_link: DanteLinkNetwork,
        standby_ready: bool,
    ) -> Result<(), DanteFailoverError> {
        let id = flow_id.into();
        if id.trim().is_empty() {
            return Err(DanteFailoverError::InvalidPolicy(
                "音频流标识不能为空".to_string(),
            ));
        }
        if !mode.allows_link(initial_link) {
            return Err(DanteFailoverError::ModeDisallowsLink {
                flow_id: id,
                link: initial_link,
            });
        }
        if self.flows.contains_key(&id) {
            return Err(DanteFailoverError::DuplicateFlow(id));
        }
        let glitch_free_armed = mode.supports_seamless_failover() && standby_ready;
        self.flows.insert(
            id.clone(),
            DanteFlowState {
                flow_id: id.clone(),
                label: label.into(),
                mode,
                active_link: initial_link,
                standby_ready,
                glitch_free_armed,
                last_switch_ms: None,
                switch_count: 0,
                degraded_single_path: !mode.supports_seamless_failover() || !standby_ready,
            },
        );
        self.push_audit(
            self.clock_now_ms,
            "注册音频流",
            format!("已注册音频流 {}，初始链路 {}", id, initial_link.label_zh()),
        );
        Ok(())
    }

    pub fn set_flow_standby_ready(
        &mut self,
        flow_id: &str,
        standby_ready: bool,
    ) -> Result<(), DanteFailoverError> {
        let flow = self
            .flows
            .get_mut(flow_id)
            .ok_or_else(|| DanteFailoverError::UnknownFlow(flow_id.to_string()))?;
        flow.standby_ready = standby_ready;
        flow.glitch_free_armed = flow.mode.supports_seamless_failover() && standby_ready;
        flow.degraded_single_path = !flow.glitch_free_armed;
        Ok(())
    }

    pub fn flow_state(&self, flow_id: &str) -> Option<&DanteFlowState> {
        self.flows.get(flow_id)
    }

    pub fn ingest_link_sample(
        &mut self,
        link: DanteLinkNetwork,
        sample: LinkTelemetrySample,
    ) -> Result<LinkHealthReport, DanteFailoverError> {
        self.clock_now_ms = self.clock_now_ms.max(sample.timestamp_ms);
        let report = match link {
            DanteLinkNetwork::Primary => {
                self.primary_monitor.ingest(sample, &self.health_policy)?
            }
            DanteLinkNetwork::Secondary => {
                self.secondary_monitor.ingest(sample, &self.health_policy)?
            }
        };
        Ok(report)
    }

    pub fn link_report(&self, link: DanteLinkNetwork) -> &LinkHealthReport {
        match link {
            DanteLinkNetwork::Primary => &self.primary_monitor.last_report,
            DanteLinkNetwork::Secondary => &self.secondary_monitor.last_report,
        }
    }

    pub fn evaluate_flow_failover(
        &mut self,
        flow_id: &str,
        now_ms: u64,
    ) -> Result<FailoverDecision, DanteFailoverError> {
        self.clock_now_ms = self.clock_now_ms.max(now_ms);
        let flow = self
            .flows
            .get(flow_id)
            .cloned()
            .ok_or_else(|| DanteFailoverError::UnknownFlow(flow_id.to_string()))?;

        if !flow.mode.supports_seamless_failover() {
            let active_report = self.link_report(flow.active_link);
            if !active_report.grade.is_usable() {
                let reason = active_report
                    .primary_reason
                    .map_or(FailoverReason::LinkOffline, |r| r);
                if let Some(entry) = self.flows.get_mut(flow_id) {
                    entry.degraded_single_path = true;
                }
                return Ok(FailoverDecision::DegradeSinglePath {
                    active: flow.active_link,
                    reason,
                });
            }
            return Ok(FailoverDecision::Stay);
        }

        let active_link = flow.active_link;
        let peer_link = active_link.peer();
        let active_report = self.link_report(active_link).clone();
        let peer_report = self.link_report(peer_link).clone();

        let active_needs_failover = matches!(
            active_report.grade,
            LinkHealthGrade::Offline | LinkHealthGrade::Critical
        ) && active_report.consecutive_bad
            >= self.failover_policy.bad_samples_to_switch;

        if active_needs_failover {
            if !peer_report.grade.is_usable() {
                if let Some(entry) = self.flows.get_mut(flow_id) {
                    entry.degraded_single_path = true;
                }
                return Ok(FailoverDecision::BlockedByStandbyUnusable {
                    current: active_link,
                    standby_grade: peer_report.grade,
                });
            }

            if self.show_lock.mode == ShowLockMode::FreezeTopology
                && !(self.failover_policy.emergency_bypass_freeze_on_offline
                    && active_report.grade == LinkHealthGrade::Offline)
            {
                return Ok(FailoverDecision::BlockedByShowLock {
                    current: active_link,
                    requested: peer_link,
                    mode: self.show_lock.mode,
                });
            }

            if let Some(remaining_ms) = self.cooldown_remaining(flow.last_switch_ms, now_ms)
                && active_report.grade != LinkHealthGrade::Offline
            {
                return Ok(FailoverDecision::BlockedByCooldown {
                    current: active_link,
                    remaining_ms,
                });
            }

            let window_switches = self.prune_and_count_switches(now_ms);
            if window_switches >= self.failover_policy.max_switches_per_window
                && active_report.grade != LinkHealthGrade::Offline
            {
                return Ok(FailoverDecision::BlockedBySwitchStorm {
                    current: active_link,
                    window_switches,
                });
            }

            let reason = if self.show_lock.mode == ShowLockMode::FreezeTopology
                && active_report.grade == LinkHealthGrade::Offline
            {
                FailoverReason::EmergencyShowLockBypass
            } else {
                active_report
                    .primary_reason
                    .map_or(FailoverReason::LinkOffline, |r| r)
            };
            let seamless = flow.standby_ready && peer_report.grade.is_healthy();
            self.apply_flow_switch(
                flow_id,
                now_ms,
                active_link,
                peer_link,
                seamless,
                reason,
                active_report.score,
                peer_report.score,
            );
            return Ok(FailoverDecision::Switch {
                from: active_link,
                to: peer_link,
                seamless,
                reason,
            });
        }

        if active_link == DanteLinkNetwork::Secondary
            && self.failover_policy.auto_revert_enabled
            && self.primary_monitor.last_report.grade.is_healthy()
            && self.primary_monitor.last_report.consecutive_good
                >= self.failover_policy.good_samples_to_revert
        {
            if matches!(
                self.show_lock.mode,
                ShowLockMode::PreventAutoRevert | ShowLockMode::FreezeTopology
            ) {
                return Ok(FailoverDecision::BlockedByShowLock {
                    current: active_link,
                    requested: DanteLinkNetwork::Primary,
                    mode: self.show_lock.mode,
                });
            }
            if let Some(remaining_ms) = self.cooldown_remaining(flow.last_switch_ms, now_ms) {
                return Ok(FailoverDecision::BlockedByCooldown {
                    current: active_link,
                    remaining_ms,
                });
            }
            let window_switches = self.prune_and_count_switches(now_ms);
            if window_switches >= self.failover_policy.max_switches_per_window {
                return Ok(FailoverDecision::BlockedBySwitchStorm {
                    current: active_link,
                    window_switches,
                });
            }
            let target_score = self.primary_monitor.last_report.score;
            self.apply_flow_switch(
                flow_id,
                now_ms,
                DanteLinkNetwork::Secondary,
                DanteLinkNetwork::Primary,
                flow.standby_ready,
                FailoverReason::RecoveredAutoRevert,
                active_report.score,
                target_score,
            );
            return Ok(FailoverDecision::Switch {
                from: DanteLinkNetwork::Secondary,
                to: DanteLinkNetwork::Primary,
                seamless: flow.standby_ready,
                reason: FailoverReason::RecoveredAutoRevert,
            });
        }

        Ok(FailoverDecision::Stay)
    }

    pub fn manual_switch_flow(
        &mut self,
        flow_id: &str,
        target: DanteLinkNetwork,
        now_ms: u64,
        operator: &str,
        reason_text: &str,
        override_show_lock: bool,
    ) -> Result<FailoverDecision, DanteFailoverError> {
        if operator.trim().is_empty() {
            return Err(DanteFailoverError::EmptyOperatorName);
        }
        if reason_text.trim().is_empty() {
            return Err(DanteFailoverError::EmptyReasonText);
        }
        let flow = self
            .flows
            .get(flow_id)
            .cloned()
            .ok_or_else(|| DanteFailoverError::UnknownFlow(flow_id.to_string()))?;
        if !flow.mode.allows_link(target) {
            return Err(DanteFailoverError::ModeDisallowsLink {
                flow_id: flow_id.to_string(),
                link: target,
            });
        }
        let target_report = self.link_report(target).clone();
        if !target_report.grade.is_usable() {
            return Err(DanteFailoverError::StandbyLinkOffline { link: target });
        }
        if self.show_lock.mode != ShowLockMode::Unlocked && !override_show_lock {
            return Err(DanteFailoverError::ShowLockActive {
                mode: self.show_lock.mode,
                detail: "手动切换需要显式启用演出锁定覆盖".to_string(),
            });
        }
        if flow.active_link == target {
            return Ok(FailoverDecision::Stay);
        }
        if self.show_lock.mode != ShowLockMode::Unlocked && override_show_lock {
            self.show_lock.override_count = self.show_lock.override_count.saturating_add(1);
            self.show_lock.pinned_link = Some(target);
        }
        let from = flow.active_link;
        let from_score = self.link_report(from).score;
        let seamless = flow.standby_ready && target_report.grade.is_healthy();
        self.apply_flow_switch(
            flow_id,
            now_ms,
            from,
            target,
            seamless,
            FailoverReason::ManualOperatorSwitch,
            from_score,
            target_report.score,
        );
        self.push_audit(
            now_ms,
            "手动切换",
            format!(
                "操作员 {} 将 {} 从 {} 切换至 {}，原因：{}",
                operator,
                flow_id,
                from.label_zh(),
                target.label_zh(),
                reason_text
            ),
        );
        Ok(FailoverDecision::Switch {
            from,
            to: target,
            seamless,
            reason: FailoverReason::ManualOperatorSwitch,
        })
    }

    pub fn lock_show(
        &mut self,
        mode: ShowLockMode,
        now_ms: u64,
        operator: &str,
        reason_text: &str,
        pinned_link: Option<DanteLinkNetwork>,
    ) -> Result<ShowLockState, DanteFailoverError> {
        if operator.trim().is_empty() {
            return Err(DanteFailoverError::EmptyOperatorName);
        }
        if reason_text.trim().is_empty() {
            return Err(DanteFailoverError::EmptyReasonText);
        }
        self.clock_now_ms = self.clock_now_ms.max(now_ms);
        self.show_lock = ShowLockState {
            mode,
            locked_at_ms: if mode == ShowLockMode::Unlocked {
                None
            } else {
                Some(now_ms)
            },
            operator: Some(operator.to_string()),
            reason: Some(reason_text.to_string()),
            pinned_link,
            pinned_leader_id: self.active_leader_id.clone(),
            override_count: self.show_lock.override_count,
        };
        self.push_audit(
            now_ms,
            "演出锁定变更",
            format!(
                "操作员 {} 设置锁定模式为 {}，原因：{}",
                operator,
                mode.label_zh(),
                reason_text
            ),
        );
        Ok(self.show_lock.clone())
    }

    pub fn unlock_show(
        &mut self,
        now_ms: u64,
        operator: &str,
        reason_text: &str,
    ) -> Result<ShowLockState, DanteFailoverError> {
        self.lock_show(ShowLockMode::Unlocked, now_ms, operator, reason_text, None)
    }

    pub fn show_lock_state(&self) -> &ShowLockState {
        &self.show_lock
    }

    pub fn register_clock_node(&mut self, node: ClockNodeState) -> Result<(), DanteFailoverError> {
        if node.node_id.trim().is_empty() {
            return Err(DanteFailoverError::InvalidPolicy(
                "时钟节点标识不能为空".to_string(),
            ));
        }
        if self.clock_nodes.contains_key(&node.node_id) {
            return Err(DanteFailoverError::DuplicateClockNode(node.node_id));
        }
        let id = node.node_id.clone();
        self.clock_nodes.insert(id.clone(), node);
        self.push_audit(
            self.clock_now_ms,
            "注册时钟节点",
            format!("已注册时钟节点 {}", id),
        );
        Ok(())
    }

    pub fn update_clock_node(
        &mut self,
        node_id: &str,
        link_available: bool,
        synced: bool,
        offset_ns: i64,
        last_sync_ms: u64,
        stable_uptime_ms: u64,
    ) -> Result<(), DanteFailoverError> {
        let node = self
            .clock_nodes
            .get_mut(node_id)
            .ok_or_else(|| DanteFailoverError::UnknownClockNode(node_id.to_string()))?;
        node.link_available = link_available;
        node.synced = synced;
        node.offset_ns = offset_ns;
        node.last_sync_ms = last_sync_ms;
        node.stable_uptime_ms = stable_uptime_ms;
        Ok(())
    }

    pub fn evaluate_clock_arbitration(
        &mut self,
        now_ms: u64,
    ) -> Result<ClockElectionResult, DanteFailoverError> {
        self.clock_now_ms = self.clock_now_ms.max(now_ms);
        let prev_leader = self.active_leader_id.clone();

        let current_leader_healthy = prev_leader
            .as_ref()
            .and_then(|id| self.clock_nodes.get(id))
            .is_some_and(|node| node.is_eligible(now_ms, &self.holdover_policy));

        if let Some(ref prev_id) = prev_leader
            && !current_leader_healthy
        {
            if !self.holdover.active {
                self.holdover = HoldoverStatus {
                    active: true,
                    entered_at_ms: Some(now_ms),
                    elapsed_ms: 0,
                    estimated_drift_ns: 0,
                    warning_reached: false,
                    expired: false,
                };
                self.clock_role = ClockRole::Holdover;
                self.push_audit(
                    now_ms,
                    "进入保持模式",
                    format!("主时钟 {} 失效，本地进入 Holdover 保持", prev_id),
                );
            } else {
                let entered = match self.holdover.entered_at_ms {
                    Some(ts) => ts,
                    None => now_ms,
                };
                let elapsed = now_ms.saturating_sub(entered);
                let drift = ((elapsed as i128)
                    .saturating_mul(i128::from(self.holdover_policy.max_drift_ppb))
                    / 1_000) as i64;
                self.holdover.elapsed_ms = elapsed;
                self.holdover.estimated_drift_ns = drift;
                self.holdover.warning_reached = elapsed >= self.holdover_policy.warning_holdover_ms;
                self.holdover.expired = elapsed >= self.holdover_policy.max_holdover_ms;
            }
        }

        let raw_eligible: Vec<&ClockNodeState> = self
            .clock_nodes
            .values()
            .filter(|node| node.is_eligible(now_ms, &self.holdover_policy))
            .collect();

        let mut eligible: Vec<&ClockNodeState> = if current_leader_healthy {
            let filtered: Vec<&ClockNodeState> = raw_eligible
                .iter()
                .copied()
                .filter(|node| {
                    if prev_leader.as_deref() == Some(node.node_id.as_str()) {
                        true
                    } else if node.preferred_leader {
                        node.stable_uptime_ms >= self.holdover_policy.reclaim_stability_ms
                    } else {
                        true
                    }
                })
                .collect();
            if filtered.is_empty() {
                raw_eligible
            } else {
                filtered
            }
        } else {
            raw_eligible
        };

        if eligible.is_empty() {
            let role = if self.holdover.active && !self.holdover.expired {
                ClockRole::Holdover
            } else {
                ClockRole::Freerun
            };
            self.clock_role = role;
            return Ok(ClockElectionResult {
                timestamp_ms: now_ms,
                previous_leader_id: prev_leader,
                selected_leader_id: None,
                role,
                used_preferred_leader: false,
                holdover: self.holdover.clone(),
                tie_break_reason: if role == ClockRole::Holdover {
                    "无健康候选节点，维持 Holdover 时钟保持".to_string()
                } else {
                    "Holdover 已超时且无健康候选节点，降级为自由振荡".to_string()
                },
                candidates_evaluated: 0,
            });
        }

        let reclaim_blocked = self.show_lock.mode != ShowLockMode::Unlocked
            && current_leader_healthy
            && prev_leader.is_some();

        if reclaim_blocked {
            let kept = prev_leader.clone();
            let used_preferred = kept
                .as_ref()
                .and_then(|id| self.clock_nodes.get(id))
                .is_some_and(|n| n.preferred_leader);
            return Ok(ClockElectionResult {
                timestamp_ms: now_ms,
                previous_leader_id: prev_leader,
                selected_leader_id: kept,
                role: if used_preferred {
                    ClockRole::PreferredLeader
                } else {
                    ClockRole::Leader
                },
                used_preferred_leader: used_preferred,
                holdover: self.holdover.clone(),
                tie_break_reason: "演出锁定生效中，保持当前主时钟不变".to_string(),
                candidates_evaluated: eligible.len(),
            });
        }

        eligible.sort_by(|a, b| {
            let a_pref_ready = a.preferred_leader
                && a.stable_uptime_ms >= self.holdover_policy.reclaim_stability_ms;
            let b_pref_ready = b.preferred_leader
                && b.stable_uptime_ms >= self.holdover_policy.reclaim_stability_ms;
            b_pref_ready
                .cmp(&a_pref_ready)
                .then_with(|| a.priority1.cmp(&b.priority1))
                .then_with(|| a.clock_class.cmp(&b.clock_class))
                .then_with(|| a.clock_accuracy_ns.cmp(&b.clock_accuracy_ns))
                .then_with(|| a.priority2.cmp(&b.priority2))
                .then_with(|| a.node_id.cmp(&b.node_id))
        });

        let candidates_evaluated = eligible.len();
        let winner = eligible[0];
        let used_preferred = winner.preferred_leader
            && winner.stable_uptime_ms >= self.holdover_policy.reclaim_stability_ms;
        let selected_id = winner.node_id.clone();

        let holdover_was_active = self.holdover.active;
        if holdover_was_active {
            self.holdover = HoldoverStatus::default();
            self.push_audit(
                now_ms,
                "退出保持模式",
                format!("已完成重选仲裁，新主时钟 {}", selected_id),
            );
        }

        let role = if used_preferred {
            ClockRole::PreferredLeader
        } else {
            ClockRole::Leader
        };
        let tie_break_reason = if used_preferred {
            "首选主时钟满足稳定性门限并赢得仲裁".to_string()
        } else {
            "按优先级/时钟等级/精度/节点标识顺序完成确定性仲裁".to_string()
        };

        self.active_leader_id = Some(selected_id.clone());
        self.clock_role = role;

        if prev_leader.as_deref() != Some(selected_id.as_str()) {
            self.push_audit(
                now_ms,
                "主时钟切换",
                format!(
                    "主时钟由 {} 切换至 {}（{}）",
                    match prev_leader.as_deref() {
                        Some(id) => id,
                        None => "无",
                    },
                    selected_id,
                    tie_break_reason
                ),
            );
        }

        Ok(ClockElectionResult {
            timestamp_ms: now_ms,
            previous_leader_id: prev_leader,
            selected_leader_id: Some(selected_id),
            role,
            used_preferred_leader: used_preferred,
            holdover: self.holdover.clone(),
            tie_break_reason,
            candidates_evaluated,
        })
    }

    pub fn active_leader_id(&self) -> Option<&str> {
        self.active_leader_id.as_deref()
    }

    pub fn clock_role(&self) -> ClockRole {
        self.clock_role
    }

    pub fn holdover_status(&self) -> &HoldoverStatus {
        &self.holdover
    }

    pub fn failover_history(&self) -> Vec<FailoverEvent> {
        self.failover_history.iter().cloned().collect()
    }

    pub fn audit_log(&self) -> Vec<AuditEntry> {
        self.audit_log.iter().cloned().collect()
    }

    pub fn healthy_flow_ids(&self) -> BTreeSet<String> {
        self.flows
            .iter()
            .filter(|(_, flow)| self.link_report(flow.active_link).grade.is_healthy())
            .map(|(id, _)| id.clone())
            .collect()
    }

    fn cooldown_remaining(&self, last_switch_ms: Option<u64>, now_ms: u64) -> Option<u64> {
        let last = last_switch_ms?;
        let elapsed = now_ms.saturating_sub(last);
        if elapsed < self.failover_policy.switch_cooldown_ms {
            Some(
                self.failover_policy
                    .switch_cooldown_ms
                    .saturating_sub(elapsed),
            )
        } else {
            None
        }
    }

    fn prune_and_count_switches(&mut self, now_ms: u64) -> usize {
        while let Some(front) = self.switch_timestamps_ms.front().copied() {
            if now_ms.saturating_sub(front) > self.failover_policy.storm_window_ms {
                let _ = self.switch_timestamps_ms.pop_front();
            } else {
                break;
            }
        }
        self.switch_timestamps_ms.len()
    }

    fn apply_flow_switch(
        &mut self,
        flow_id: &str,
        now_ms: u64,
        from: DanteLinkNetwork,
        to: DanteLinkNetwork,
        seamless: bool,
        reason: FailoverReason,
        active_score: u8,
        target_score: u8,
    ) {
        if let Some(flow) = self.flows.get_mut(flow_id) {
            flow.active_link = to;
            flow.last_switch_ms = Some(now_ms);
            flow.switch_count = flow.switch_count.saturating_add(1);
            flow.degraded_single_path = !seamless;
        }
        self.switch_timestamps_ms.push_back(now_ms);
        let seq = self.next_sequence;
        self.next_sequence = self.next_sequence.saturating_add(1);
        self.failover_history.push_back(FailoverEvent {
            sequence: seq,
            timestamp_ms: now_ms,
            flow_id: flow_id.to_string(),
            from,
            to,
            seamless,
            reason,
            active_score,
            target_score,
        });
        while self.failover_history.len() > self.failover_policy.max_audit_entries {
            let _ = self.failover_history.pop_front();
        }
        self.push_audit(
            now_ms,
            "链路切换",
            format!(
                "音频流 {} 从 {} 切换至 {}，无缝={}，原因：{}",
                flow_id,
                from.label_zh(),
                to.label_zh(),
                if seamless { "是" } else { "否" },
                reason.label_zh()
            ),
        );
    }

    fn push_audit(&mut self, timestamp_ms: u64, category: &str, detail: String) {
        let seq = self.next_sequence;
        self.next_sequence = self.next_sequence.saturating_add(1);
        self.audit_log.push_back(AuditEntry {
            sequence: seq,
            timestamp_ms,
            category: category.to_string(),
            detail,
        });
        while self.audit_log.len() > self.failover_policy.max_audit_entries {
            let _ = self.audit_log.pop_front();
        }
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod tests;

use core::fmt;

pub const MAX_WATCHDOG_NODES: usize = 4;
pub const MAX_FAILOVER_EVENTS: usize = 16;
pub const MAX_VISIBLE_EVENTS: usize = 6;
pub const WATCHDOG_MAX_FRAME_PRIMITIVES: usize = 950;
pub const CONSOLE_MAX_FRAME_PRIMITIVES: usize = 1150;
pub const COMBINED_LIVE_FRAME_PRIMITIVE_BUDGET: usize = 2400;
pub const DEFAULT_FAILOVER_RAMP_MS: f32 = 8.0;
pub const MAX_SAFE_SWITCH_PEAK_DELTA: f32 = 0.05;
pub const MAX_HEARTBEAT_RTT_MS: f32 = 500.0;
pub const MAX_SYNC_LAG_MS: f32 = 250.0;
pub const MAX_SWITCHOVER_MS: f32 = 5000.0;

pub const COPY_STATUS_ALL_NOMINAL: &str = "双机热备正常";
pub const COPY_STATUS_DEGRADED: &str = "存在降级风险";
pub const COPY_STATUS_CRITICAL: &str = "需要立即介入";
pub const COPY_STATUS_FALLBACK: &str = "遥测异常降级";

pub const COPY_ROLE_PRIMARY: &str = "主用引擎";
pub const COPY_ROLE_HOT_STANDBY: &str = "热备引擎";
pub const COPY_ROLE_COLD_SPARE: &str = "冷备节点";
pub const COPY_ROLE_MONITOR: &str = "仲裁监视";

pub const COPY_HEALTH_HEALTHY: &str = "运行正常";
pub const COPY_HEALTH_DEGRADED: &str = "性能降级";
pub const COPY_HEALTH_UNRESPONSIVE: &str = "心跳超时";
pub const COPY_HEALTH_OFFLINE: &str = "节点离线";

pub const COPY_POLICY_AUTO: &str = "自动无感切换";
pub const COPY_POLICY_ASSISTED: &str = "确认后切换";
pub const COPY_POLICY_LOCKED: &str = "锁定仅手动";

pub const COPY_SEVERITY_INFO: &str = "通知";
pub const COPY_SEVERITY_WARNING: &str = "告警";
pub const COPY_SEVERITY_CRITICAL: &str = "严重";

pub const COPY_BUS_PRIMARY: &str = "主总线";
pub const COPY_BUS_STANDBY: &str = "热备总线";

pub const COPY_REASON_HEARTBEAT_TIMEOUT: &str = "心跳超时";
pub const COPY_REASON_XRUN_SPIKE: &str = "欠载毛刺超限";
pub const COPY_REASON_CLOCK_DRIFT: &str = "时钟漂移超限";
pub const COPY_REASON_SPLIT_BRAIN: &str = "裂脑防护隔离";
pub const COPY_REASON_MANUAL_SWITCH: &str = "手动切换";
pub const COPY_REASON_AUDIO_SPEC: &str = "音频规格不匹配";
pub const COPY_REASON_PRIMARY_OFFLINE: &str = "主节点离线";

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum NodeRole {
    Primary,
    HotStandby,
    ColdSpare,
    Observer,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NodeHealthStatus {
    Healthy,
    Degraded,
    MissedHeartbeat,
    Isolated,
    Offline,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FailoverMode {
    Automatic,
    ManualConfirm,
    LockedOnPrimary,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FailoverReason {
    HeartbeatTimeout,
    XrunSpike,
    ClockDriftExceeded,
    SplitBrainFenced,
    ManualSwitch,
    AudioSpecMismatch,
    PrimaryOffline,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ActiveBusSource {
    PrimaryBus,
    StandbyBus,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WatchdogNodeRole {
    Primary,
    HotStandby,
    ColdSpare,
    Monitor,
}

impl WatchdogNodeRole {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Primary => COPY_ROLE_PRIMARY,
            Self::HotStandby => COPY_ROLE_HOT_STANDBY,
            Self::ColdSpare => COPY_ROLE_COLD_SPARE,
            Self::Monitor => COPY_ROLE_MONITOR,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum WatchdogNodeHealth {
    Healthy,
    Degraded,
    Unresponsive,
    Offline,
}

impl WatchdogNodeHealth {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Healthy => COPY_HEALTH_HEALTHY,
            Self::Degraded => COPY_HEALTH_DEGRADED,
            Self::Unresponsive => COPY_HEALTH_UNRESPONSIVE,
            Self::Offline => COPY_HEALTH_OFFLINE,
        }
    }

    #[must_use]
    pub const fn is_failover_ready(self) -> bool {
        matches!(self, Self::Healthy | Self::Degraded)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FailoverPolicyMode {
    Automatic,
    AssistedConfirm,
    ManualLocked,
}

impl FailoverPolicyMode {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Automatic => COPY_POLICY_AUTO,
            Self::AssistedConfirm => COPY_POLICY_ASSISTED,
            Self::ManualLocked => COPY_POLICY_LOCKED,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FailoverEventSeverity {
    Info,
    Warning,
    Critical,
}

impl FailoverEventSeverity {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Info => COPY_SEVERITY_INFO,
            Self::Warning => COPY_SEVERITY_WARNING,
            Self::Critical => COPY_SEVERITY_CRITICAL,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct CoreNodeSnapshot {
    pub node_id: String,
    pub display_name: String,
    pub role: NodeRole,
    pub health: NodeHealthStatus,
    pub heartbeat_rtt_ms: f32,
    pub cpu_load_permille: u16,
    pub sync_lag_ms: f32,
    pub buffer_underruns: u32,
    pub missed_heartbeats: u32,
    pub clock_locked: bool,
    pub split_brain_flagged: bool,
    pub uptime_secs: u64,
    pub status_detail: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CoreAuditEventSnapshot {
    pub seq: u64,
    pub timestamp_ms: u64,
    pub from_node: String,
    pub to_node: String,
    pub reason: FailoverReason,
    pub switch_budget_ms: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CoreWatchdogSnapshot {
    pub cluster_id: String,
    pub active_node_id: Option<String>,
    pub failover_mode: FailoverMode,
    pub auto_armed: bool,
    pub split_brain_fenced: bool,
    pub nodes: Vec<CoreNodeSnapshot>,
    pub audit_log: Vec<CoreAuditEventSnapshot>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LivePerformanceTelemetrySnapshot {
    pub effective_latency_samples: u32,
    pub bypassed_insert_count: u16,
    pub active_bus: ActiveBusSource,
    pub crossfade_progress: f32,
    pub sanitized_non_finite_count: u64,
    pub peak_delta_on_switch: f32,
}

impl Default for LivePerformanceTelemetrySnapshot {
    fn default() -> Self {
        Self {
            effective_latency_samples: 0,
            bypassed_insert_count: 0,
            active_bus: ActiveBusSource::PrimaryBus,
            crossfade_progress: 0.0,
            sanitized_non_finite_count: 0,
            peak_delta_on_switch: 0.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct WatchdogNodeVm {
    pub node_id: u32,
    pub label: String,
    pub role: WatchdogNodeRole,
    pub health: WatchdogNodeHealth,
    pub heartbeat_rtt_ms: f32,
    pub cpu_load_pct: f32,
    pub sync_lag_ms: f32,
    pub buffer_underruns: u32,
    pub missed_heartbeats: u32,
    pub clock_locked: bool,
    pub uptime_secs: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FailoverEventVm {
    pub seq: u64,
    pub timestamp_label: String,
    pub severity: FailoverEventSeverity,
    pub source_label: String,
    pub target_label: String,
    pub switchover_ms: f32,
    pub summary: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TelemetryOverlayVm {
    pub effective_latency_samples: u32,
    pub bypassed_insert_count: u16,
    pub active_bus_label_zh: &'static str,
    pub crossfade_progress_pct: f32,
    pub sanitized_non_finite_count: u64,
    pub peak_delta_on_switch: f32,
    pub telemetry_degraded: bool,
    pub summary_zh: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WatchdogBridgeProjection {
    pub policy: FailoverPolicyMode,
    pub auto_armed: bool,
    pub split_brain_fenced: bool,
    pub overall_status_zh: &'static str,
    pub active_node_id: Option<String>,
    pub nodes: Vec<WatchdogNodeVm>,
    pub failover_events: Vec<FailoverEventVm>,
    pub telemetry: TelemetryOverlayVm,
    pub degraded_reason_zh: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum WatchdogBridgeError {
    EmptyNodeId,
    NodeLimitExceeded {
        actual: usize,
        max: usize,
    },
    TargetNodeMissing {
        node_id: String,
    },
    ObserverCannotPromote {
        node_id: String,
    },
    SplitBrainBlocksFailover {
        node_id: String,
    },
    OfflineStandbyBlocksFailover {
        node_id: String,
    },
    ManualConfirmRequired {
        from_node: String,
        target_node: String,
    },
    PrimaryLocked {
        target_node: String,
    },
}

impl fmt::Display for WatchdogBridgeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyNodeId => write!(formatter, "节点标识不能为空"),
            Self::NodeLimitExceeded { actual, max } => {
                write!(formatter, "节点数量超出界面上限：当前 {actual}，上限 {max}")
            }
            Self::TargetNodeMissing { node_id } => {
                write!(formatter, "未找到目标冗余节点：{node_id}")
            }
            Self::ObserverCannotPromote { node_id } => {
                write!(formatter, "仲裁监视节点禁止晋升为主用节点：{node_id}")
            }
            Self::SplitBrainBlocksFailover { node_id } => {
                write!(formatter, "节点 {node_id} 处于裂脑隔离状态，禁止执行热切")
            }
            Self::OfflineStandbyBlocksFailover { node_id } => {
                write!(formatter, "目标节点 {node_id} 离线或心跳超时，热切已阻止")
            }
            Self::ManualConfirmRequired {
                from_node,
                target_node,
            } => {
                write!(
                    formatter,
                    "当前策略需要人工确认：从 {from_node} 切换至 {target_node}"
                )
            }
            Self::PrimaryLocked { target_node } => {
                write!(formatter, "当前策略已锁定主节点，禁止切换至 {target_node}")
            }
        }
    }
}

#[must_use]
pub const fn map_node_role_to_ui(role: NodeRole) -> WatchdogNodeRole {
    match role {
        NodeRole::Primary => WatchdogNodeRole::Primary,
        NodeRole::HotStandby => WatchdogNodeRole::HotStandby,
        NodeRole::ColdSpare => WatchdogNodeRole::ColdSpare,
        NodeRole::Observer => WatchdogNodeRole::Monitor,
    }
}

#[must_use]
pub const fn map_ui_role_to_core(role: WatchdogNodeRole) -> NodeRole {
    match role {
        WatchdogNodeRole::Primary => NodeRole::Primary,
        WatchdogNodeRole::HotStandby => NodeRole::HotStandby,
        WatchdogNodeRole::ColdSpare => NodeRole::ColdSpare,
        WatchdogNodeRole::Monitor => NodeRole::Observer,
    }
}

#[must_use]
pub const fn map_node_health_to_ui(health: NodeHealthStatus) -> WatchdogNodeHealth {
    match health {
        NodeHealthStatus::Healthy => WatchdogNodeHealth::Healthy,
        NodeHealthStatus::Degraded => WatchdogNodeHealth::Degraded,
        NodeHealthStatus::MissedHeartbeat => WatchdogNodeHealth::Unresponsive,
        NodeHealthStatus::Isolated => WatchdogNodeHealth::Offline,
        NodeHealthStatus::Offline => WatchdogNodeHealth::Offline,
    }
}

#[must_use]
pub const fn map_ui_health_to_core(health: WatchdogNodeHealth) -> NodeHealthStatus {
    match health {
        WatchdogNodeHealth::Healthy => NodeHealthStatus::Healthy,
        WatchdogNodeHealth::Degraded => NodeHealthStatus::Degraded,
        WatchdogNodeHealth::Unresponsive => NodeHealthStatus::MissedHeartbeat,
        WatchdogNodeHealth::Offline => NodeHealthStatus::Offline,
    }
}

#[must_use]
pub const fn map_failover_mode_to_ui(mode: FailoverMode) -> FailoverPolicyMode {
    match mode {
        FailoverMode::Automatic => FailoverPolicyMode::Automatic,
        FailoverMode::ManualConfirm => FailoverPolicyMode::AssistedConfirm,
        FailoverMode::LockedOnPrimary => FailoverPolicyMode::ManualLocked,
    }
}

#[must_use]
pub const fn map_ui_policy_to_core(policy: FailoverPolicyMode) -> FailoverMode {
    match policy {
        FailoverPolicyMode::Automatic => FailoverMode::Automatic,
        FailoverPolicyMode::AssistedConfirm => FailoverMode::ManualConfirm,
        FailoverPolicyMode::ManualLocked => FailoverMode::LockedOnPrimary,
    }
}

#[must_use]
pub const fn map_failover_reason_severity(reason: FailoverReason) -> FailoverEventSeverity {
    match reason {
        FailoverReason::ManualSwitch => FailoverEventSeverity::Info,
        FailoverReason::XrunSpike
        | FailoverReason::ClockDriftExceeded
        | FailoverReason::AudioSpecMismatch => FailoverEventSeverity::Warning,
        FailoverReason::HeartbeatTimeout
        | FailoverReason::SplitBrainFenced
        | FailoverReason::PrimaryOffline => FailoverEventSeverity::Critical,
    }
}

#[must_use]
pub const fn map_failover_reason_label_zh(reason: FailoverReason) -> &'static str {
    match reason {
        FailoverReason::HeartbeatTimeout => COPY_REASON_HEARTBEAT_TIMEOUT,
        FailoverReason::XrunSpike => COPY_REASON_XRUN_SPIKE,
        FailoverReason::ClockDriftExceeded => COPY_REASON_CLOCK_DRIFT,
        FailoverReason::SplitBrainFenced => COPY_REASON_SPLIT_BRAIN,
        FailoverReason::ManualSwitch => COPY_REASON_MANUAL_SWITCH,
        FailoverReason::AudioSpecMismatch => COPY_REASON_AUDIO_SPEC,
        FailoverReason::PrimaryOffline => COPY_REASON_PRIMARY_OFFLINE,
    }
}

#[must_use]
pub const fn map_active_bus_label_zh(bus: ActiveBusSource) -> &'static str {
    match bus {
        ActiveBusSource::PrimaryBus => COPY_BUS_PRIMARY,
        ActiveBusSource::StandbyBus => COPY_BUS_STANDBY,
    }
}

#[must_use]
pub const fn map_role_to_bus_source(role: NodeRole) -> Option<ActiveBusSource> {
    match role {
        NodeRole::Primary => Some(ActiveBusSource::PrimaryBus),
        NodeRole::HotStandby | NodeRole::ColdSpare => Some(ActiveBusSource::StandbyBus),
        NodeRole::Observer => None,
    }
}

#[must_use]
pub fn sanitize_bounded_f32(value: f32, max_value: f32) -> f32 {
    if !value.is_finite() {
        return 0.0;
    }
    let upper = if max_value.is_finite() && max_value > 0.0 {
        max_value
    } else {
        0.0
    };
    value.clamp(0.0, upper)
}

#[must_use]
pub fn derive_stable_node_id(raw_id: &str) -> u32 {
    let mut hash: u32 = 0x811c_9dc5;
    for byte in raw_id.as_bytes() {
        hash ^= u32::from(*byte);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    if hash == 0 { 1 } else { hash }
}

#[must_use]
pub fn project_node_vm(node: &CoreNodeSnapshot) -> WatchdogNodeVm {
    let mapped_health = map_node_health_to_ui(node.health);
    let (health, clock_locked) = if node.split_brain_flagged {
        (WatchdogNodeHealth::Offline, false)
    } else {
        (mapped_health, node.clock_locked)
    };
    let cpu_load_pct = (f32::from(node.cpu_load_permille) / 10.0).clamp(0.0, 100.0);
    let label = if node.display_name.trim().is_empty() {
        node.node_id.clone()
    } else {
        node.display_name.clone()
    };

    WatchdogNodeVm {
        node_id: derive_stable_node_id(&node.node_id),
        label,
        role: map_node_role_to_ui(node.role),
        health,
        heartbeat_rtt_ms: sanitize_bounded_f32(node.heartbeat_rtt_ms, MAX_HEARTBEAT_RTT_MS),
        cpu_load_pct,
        sync_lag_ms: sanitize_bounded_f32(node.sync_lag_ms, MAX_SYNC_LAG_MS),
        buffer_underruns: node.buffer_underruns,
        missed_heartbeats: node.missed_heartbeats,
        clock_locked,
        uptime_secs: node.uptime_secs,
    }
}

#[must_use]
pub fn project_audit_event_vm(event: &CoreAuditEventSnapshot) -> FailoverEventVm {
    FailoverEventVm {
        seq: event.seq,
        timestamp_label: format!("序号 {}", event.seq),
        severity: map_failover_reason_severity(event.reason),
        source_label: event.from_node.clone(),
        target_label: event.to_node.clone(),
        switchover_ms: sanitize_bounded_f32(event.switch_budget_ms as f32, MAX_SWITCHOVER_MS),
        summary: map_failover_reason_label_zh(event.reason).to_string(),
    }
}

#[must_use]
pub fn project_telemetry_overlay(
    telemetry: &LivePerformanceTelemetrySnapshot,
) -> TelemetryOverlayVm {
    let raw_progress_invalid = !telemetry.crossfade_progress.is_finite();
    let raw_peak_invalid = !telemetry.peak_delta_on_switch.is_finite();
    let clean_progress = sanitize_bounded_f32(telemetry.crossfade_progress, 1.0);
    let clean_peak_delta = sanitize_bounded_f32(telemetry.peak_delta_on_switch, 2.0);
    let crossfade_progress_pct = clean_progress * 100.0;
    let active_bus_label_zh = map_active_bus_label_zh(telemetry.active_bus);

    let telemetry_degraded = raw_progress_invalid
        || raw_peak_invalid
        || telemetry.sanitized_non_finite_count > 0
        || clean_peak_delta > MAX_SAFE_SWITCH_PEAK_DELTA;

    let summary_zh = if telemetry_degraded {
        format!(
            "遥测降级：{} · 延迟 {} 采样 · 旁路 {} 个 · 非有限清零 {}",
            active_bus_label_zh,
            telemetry.effective_latency_samples,
            telemetry.bypassed_insert_count,
            telemetry.sanitized_non_finite_count
        )
    } else {
        format!(
            "{} · 有效延迟 {} 采样 · 旁路 {} 个 · 切换进度 {:.0}%",
            active_bus_label_zh,
            telemetry.effective_latency_samples,
            telemetry.bypassed_insert_count,
            crossfade_progress_pct
        )
    };

    TelemetryOverlayVm {
        effective_latency_samples: telemetry.effective_latency_samples,
        bypassed_insert_count: telemetry.bypassed_insert_count,
        active_bus_label_zh,
        crossfade_progress_pct,
        sanitized_non_finite_count: telemetry.sanitized_non_finite_count,
        peak_delta_on_switch: clean_peak_delta,
        telemetry_degraded,
        summary_zh,
    }
}

#[must_use]
pub fn validate_node_topology(nodes: &[CoreNodeSnapshot]) -> Result<(), WatchdogBridgeError> {
    if nodes.len() > MAX_WATCHDOG_NODES {
        return Err(WatchdogBridgeError::NodeLimitExceeded {
            actual: nodes.len(),
            max: MAX_WATCHDOG_NODES,
        });
    }
    for node in nodes {
        if node.node_id.trim().is_empty() {
            return Err(WatchdogBridgeError::EmptyNodeId);
        }
    }
    Ok(())
}

pub fn validate_manual_failover(
    snapshot: &CoreWatchdogSnapshot,
    target_node_id: &str,
) -> Result<ActiveBusSource, WatchdogBridgeError> {
    if target_node_id.trim().is_empty() {
        return Err(WatchdogBridgeError::EmptyNodeId);
    }
    if snapshot.failover_mode == FailoverMode::LockedOnPrimary {
        return Err(WatchdogBridgeError::PrimaryLocked {
            target_node: target_node_id.to_string(),
        });
    }
    let Some(target) = snapshot
        .nodes
        .iter()
        .find(|node| node.node_id == target_node_id)
    else {
        return Err(WatchdogBridgeError::TargetNodeMissing {
            node_id: target_node_id.to_string(),
        });
    };
    if target.split_brain_flagged || target.health == NodeHealthStatus::Isolated {
        return Err(WatchdogBridgeError::SplitBrainBlocksFailover {
            node_id: target.node_id.clone(),
        });
    }
    let Some(target_bus) = map_role_to_bus_source(target.role) else {
        return Err(WatchdogBridgeError::ObserverCannotPromote {
            node_id: target.node_id.clone(),
        });
    };
    if !map_node_health_to_ui(target.health).is_failover_ready() {
        return Err(WatchdogBridgeError::OfflineStandbyBlocksFailover {
            node_id: target.node_id.clone(),
        });
    }
    if snapshot.failover_mode == FailoverMode::ManualConfirm {
        let from_node = match snapshot.active_node_id.clone() {
            Some(node_id) => node_id,
            None => "未知主节点".to_string(),
        };
        return Err(WatchdogBridgeError::ManualConfirmRequired {
            from_node,
            target_node: target.node_id.clone(),
        });
    }
    Ok(target_bus)
}

#[must_use]
pub fn project_watchdog_state(
    snapshot: &CoreWatchdogSnapshot,
    telemetry: &LivePerformanceTelemetrySnapshot,
) -> WatchdogBridgeProjection {
    let policy = map_failover_mode_to_ui(snapshot.failover_mode);
    let telemetry_vm = project_telemetry_overlay(telemetry);
    let mut nodes: Vec<WatchdogNodeVm> = snapshot
        .nodes
        .iter()
        .take(MAX_WATCHDOG_NODES)
        .map(project_node_vm)
        .collect();
    if nodes.is_empty() {
        return project_watchdog_degraded_fallback("冗余拓扑为空，已进入保守降级显示模式");
    }

    let mut failover_events: Vec<FailoverEventVm> = snapshot
        .audit_log
        .iter()
        .rev()
        .take(MAX_FAILOVER_EVENTS)
        .map(project_audit_event_vm)
        .collect();
    failover_events.truncate(MAX_VISIBLE_EVENTS);

    let worst_health = match nodes.iter().map(|node| node.health).max() {
        Some(health) => health,
        None => WatchdogNodeHealth::Healthy,
    };

    let mut degraded_reasons = Vec::new();
    if snapshot.split_brain_fenced {
        degraded_reasons.push("检测到裂脑冲突并已触发隔离防护".to_string());
    }
    if snapshot.nodes.len() > MAX_WATCHDOG_NODES {
        degraded_reasons.push(format!(
            "节点总数 {} 超过面板上限 {}，已截断显示",
            snapshot.nodes.len(),
            MAX_WATCHDOG_NODES
        ));
    }
    if telemetry_vm.telemetry_degraded {
        degraded_reasons.push("实时音频遥测存在异常值或切歌峰值偏高".to_string());
    }
    if snapshot.active_node_id.is_none() {
        degraded_reasons.push("当前无活动主节点".to_string());
    }

    let overall_status_zh = if snapshot.split_brain_fenced
        || snapshot.active_node_id.is_none()
        || matches!(
            worst_health,
            WatchdogNodeHealth::Unresponsive | WatchdogNodeHealth::Offline
        ) {
        COPY_STATUS_CRITICAL
    } else if worst_health == WatchdogNodeHealth::Degraded || telemetry_vm.telemetry_degraded {
        COPY_STATUS_DEGRADED
    } else {
        COPY_STATUS_ALL_NOMINAL
    };

    for node in &mut nodes {
        if node.health == WatchdogNodeHealth::Offline {
            node.clock_locked = false;
        }
    }

    let degraded_reason_zh = if degraded_reasons.is_empty() {
        None
    } else {
        Some(degraded_reasons.join("；"))
    };

    WatchdogBridgeProjection {
        policy,
        auto_armed: snapshot.auto_armed && !snapshot.split_brain_fenced,
        split_brain_fenced: snapshot.split_brain_fenced,
        overall_status_zh,
        active_node_id: snapshot.active_node_id.clone(),
        nodes,
        failover_events,
        telemetry: telemetry_vm,
        degraded_reason_zh,
    }
}

#[must_use]
pub fn project_watchdog_degraded_fallback(reason_zh: &str) -> WatchdogBridgeProjection {
    let reason = if reason_zh.trim().is_empty() {
        "冗余状态快照不可用，已切换至安全降级视图".to_string()
    } else {
        reason_zh.to_string()
    };
    let telemetry = TelemetryOverlayVm {
        effective_latency_samples: 0,
        bypassed_insert_count: 0,
        active_bus_label_zh: COPY_BUS_PRIMARY,
        crossfade_progress_pct: 0.0,
        sanitized_non_finite_count: 0,
        peak_delta_on_switch: 0.0,
        telemetry_degraded: true,
        summary_zh: format!("遥测降级：{reason}"),
    };

    WatchdogBridgeProjection {
        policy: FailoverPolicyMode::ManualLocked,
        auto_armed: false,
        split_brain_fenced: false,
        overall_status_zh: COPY_STATUS_FALLBACK,
        active_node_id: None,
        nodes: Vec::new(),
        failover_events: Vec::new(),
        telemetry,
        degraded_reason_zh: Some(reason),
    }
}

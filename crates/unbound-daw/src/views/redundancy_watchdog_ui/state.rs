use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::redundancy_watchdog_ui::copy::{
    COPY_DEFAULT_COLD_NAME, COPY_DEFAULT_MONITOR_NAME, COPY_DEFAULT_PRIMARY_NAME,
    COPY_DEFAULT_STANDBY_NAME, COPY_EVENT_ALERTS_ACKED, COPY_EVENT_AUTO_ARM_OFF,
    COPY_EVENT_AUTO_ARM_ON, COPY_EVENT_COUNTERS_RESET, COPY_EVENT_FAILOVER_BLOCKED,
    COPY_EVENT_MANUAL_SWITCH, COPY_HEALTH_DEGRADED, COPY_HEALTH_HEALTHY, COPY_HEALTH_OFFLINE,
    COPY_HEALTH_UNRESPONSIVE, COPY_POLICY_ASSISTED, COPY_POLICY_AUTO, COPY_POLICY_LOCKED,
    COPY_ROLE_COLD_SPARE, COPY_ROLE_HOT_STANDBY, COPY_ROLE_MONITOR, COPY_ROLE_PRIMARY,
    COPY_SEVERITY_CRITICAL, COPY_SEVERITY_INFO, COPY_SEVERITY_WARNING, COPY_STATUS_ALL_NOMINAL,
    COPY_STATUS_CRITICAL, COPY_STATUS_DEGRADED,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub type Draw2dContext = Vec<Draw2dCommand>;
pub type Draw2dRect = Rect;

pub const WATCHDOG_MAX_FRAME_PRIMITIVES: usize = 950;
pub const MAX_WATCHDOG_NODES: usize = 4;
pub const MAX_HEARTBEAT_HISTORY: usize = 24;
pub const MAX_FAILOVER_EVENTS: usize = 16;
pub const MAX_VISIBLE_EVENTS: usize = 6;

#[must_use]
pub fn sanitize_non_negative_f32(value: f32, max_value: f32) -> f32 {
    if !value.is_finite() {
        return 0.0;
    }
    value.clamp(0.0, max_value.max(0.0))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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

    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::Automatic => Self::AssistedConfirm,
            Self::AssistedConfirm => Self::ManualLocked,
            Self::ManualLocked => Self::Automatic,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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

#[derive(Debug, Clone, PartialEq)]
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

impl WatchdogNodeVm {
    #[must_use]
    pub fn sanitized(mut self) -> Self {
        self.heartbeat_rtt_ms = sanitize_non_negative_f32(self.heartbeat_rtt_ms, 500.0);
        self.cpu_load_pct = sanitize_non_negative_f32(self.cpu_load_pct, 100.0);
        self.sync_lag_ms = sanitize_non_negative_f32(self.sync_lag_ms, 250.0);
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeartbeatSampleVm {
    pub rtt_ms: f32,
    pub cpu_pct: f32,
    pub jitter_ms: f32,
    pub dropped: bool,
}

impl HeartbeatSampleVm {
    #[must_use]
    pub fn sanitized(self) -> Self {
        Self {
            rtt_ms: sanitize_non_negative_f32(self.rtt_ms, 100.0),
            cpu_pct: sanitize_non_negative_f32(self.cpu_pct, 100.0),
            jitter_ms: sanitize_non_negative_f32(self.jitter_ms, 50.0),
            dropped: self.dropped,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FailoverEventVm {
    pub seq: u64,
    pub timestamp_label: String,
    pub severity: FailoverEventSeverity,
    pub source_label: String,
    pub target_label: String,
    pub switchover_ms: f32,
    pub summary: String,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WatchdogLayoutMetrics {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub nodes_rect: Rect,
    pub heartbeat_rect: Rect,
    pub events_rect: Rect,
    pub footer_rect: Rect,
    pub compact: bool,
}

impl WatchdogLayoutMetrics {
    #[must_use]
    pub fn compute(rect: Rect, compact: bool) -> Self {
        let pad = if compact { 10.0 } else { 14.0 };
        let gap = if compact { 8.0 } else { 10.0 };
        let inner_x = rect.origin.x + pad;
        let inner_w = (rect.size.x - pad * 2.0).max(320.0);
        let header_h = if compact { 50.0 } else { 60.0 };
        let footer_h = if compact { 40.0 } else { 46.0 };
        let remaining_h = (rect.size.y - pad * 2.0 - header_h - footer_h - gap * 3.0).max(180.0);
        let nodes_h = (remaining_h * 0.36).max(88.0);
        let heartbeat_h = (remaining_h * 0.30).max(66.0);
        let events_h = (remaining_h - nodes_h - heartbeat_h).max(52.0);

        let header_y = rect.origin.y + pad;
        let nodes_y = header_y + header_h + gap;
        let heartbeat_y = nodes_y + nodes_h + gap;
        let events_y = heartbeat_y + heartbeat_h + gap;
        let footer_y = events_y + events_h + gap;

        Self {
            root_rect: rect,
            header_rect: Rect::new(inner_x, header_y, inner_w, header_h),
            nodes_rect: Rect::new(inner_x, nodes_y, inner_w, nodes_h),
            heartbeat_rect: Rect::new(inner_x, heartbeat_y, inner_w, heartbeat_h),
            events_rect: Rect::new(inner_x, events_y, inner_w, events_h),
            footer_rect: Rect::new(inner_x, footer_y, inner_w, footer_h),
            compact,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WatchdogRenderStats {
    pub header_primitives: usize,
    pub nodes_primitives: usize,
    pub heartbeat_primitives: usize,
    pub events_primitives: usize,
    pub footer_primitives: usize,
    pub total_primitives: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub enum RedundancyWatchdogAction {
    SelectNode(usize),
    SwitchTheme(DawThemeId),
    SetPolicy(FailoverPolicyMode),
    CyclePolicy,
    ToggleAutoArm,
    TriggerManualFailover,
    AcknowledgeAlerts,
    ResetFailoverCounters,
    PushHeartbeat(HeartbeatSampleVm),
    SetNodeHealth {
        node_index: usize,
        health: WatchdogNodeHealth,
    },
    ToggleCompact,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RedundancyWatchdogState {
    pub theme_id: DawThemeId,
    pub policy: FailoverPolicyMode,
    pub auto_armed: bool,
    pub compact: bool,
    pub selected_node_index: usize,
    pub focus_index: usize,
    pub switchover_count: u32,
    pub unacked_alert_count: u32,
    pub next_event_seq: u64,
    pub nodes: Vec<WatchdogNodeVm>,
    pub heartbeat_history: Vec<HeartbeatSampleVm>,
    pub failover_events: Vec<FailoverEventVm>,
}

impl Default for RedundancyWatchdogState {
    fn default() -> Self {
        Self::default_live_rig()
    }
}

impl RedundancyWatchdogState {
    #[must_use]
    pub fn default_live_rig() -> Self {
        let nodes = vec![
            WatchdogNodeVm {
                node_id: 1,
                label: COPY_DEFAULT_PRIMARY_NAME.to_string(),
                role: WatchdogNodeRole::Primary,
                health: WatchdogNodeHealth::Healthy,
                heartbeat_rtt_ms: 1.4,
                cpu_load_pct: 38.0,
                sync_lag_ms: 0.0,
                buffer_underruns: 0,
                missed_heartbeats: 0,
                clock_locked: true,
                uptime_secs: 14_820,
            },
            WatchdogNodeVm {
                node_id: 2,
                label: COPY_DEFAULT_STANDBY_NAME.to_string(),
                role: WatchdogNodeRole::HotStandby,
                health: WatchdogNodeHealth::Healthy,
                heartbeat_rtt_ms: 1.9,
                cpu_load_pct: 29.0,
                sync_lag_ms: 0.4,
                buffer_underruns: 0,
                missed_heartbeats: 0,
                clock_locked: true,
                uptime_secs: 14_810,
            },
            WatchdogNodeVm {
                node_id: 3,
                label: COPY_DEFAULT_COLD_NAME.to_string(),
                role: WatchdogNodeRole::ColdSpare,
                health: WatchdogNodeHealth::Healthy,
                heartbeat_rtt_ms: 4.2,
                cpu_load_pct: 8.0,
                sync_lag_ms: 12.5,
                buffer_underruns: 0,
                missed_heartbeats: 0,
                clock_locked: true,
                uptime_secs: 14_800,
            },
            WatchdogNodeVm {
                node_id: 4,
                label: COPY_DEFAULT_MONITOR_NAME.to_string(),
                role: WatchdogNodeRole::Monitor,
                health: WatchdogNodeHealth::Healthy,
                heartbeat_rtt_ms: 1.1,
                cpu_load_pct: 6.0,
                sync_lag_ms: 0.2,
                buffer_underruns: 0,
                missed_heartbeats: 0,
                clock_locked: true,
                uptime_secs: 14_840,
            },
        ];

        let heartbeat_history = vec![
            HeartbeatSampleVm {
                rtt_ms: 1.3,
                cpu_pct: 35.0,
                jitter_ms: 0.2,
                dropped: false,
            },
            HeartbeatSampleVm {
                rtt_ms: 1.5,
                cpu_pct: 37.0,
                jitter_ms: 0.3,
                dropped: false,
            },
            HeartbeatSampleVm {
                rtt_ms: 1.4,
                cpu_pct: 36.0,
                jitter_ms: 0.2,
                dropped: false,
            },
            HeartbeatSampleVm {
                rtt_ms: 1.8,
                cpu_pct: 41.0,
                jitter_ms: 0.4,
                dropped: false,
            },
            HeartbeatSampleVm {
                rtt_ms: 1.6,
                cpu_pct: 39.0,
                jitter_ms: 0.3,
                dropped: false,
            },
            HeartbeatSampleVm {
                rtt_ms: 1.4,
                cpu_pct: 38.0,
                jitter_ms: 0.2,
                dropped: false,
            },
            HeartbeatSampleVm {
                rtt_ms: 1.7,
                cpu_pct: 40.0,
                jitter_ms: 0.3,
                dropped: false,
            },
            HeartbeatSampleVm {
                rtt_ms: 1.5,
                cpu_pct: 38.0,
                jitter_ms: 0.2,
                dropped: false,
            },
        ];

        Self {
            theme_id: DawThemeId::Dark,
            policy: FailoverPolicyMode::Automatic,
            auto_armed: true,
            compact: false,
            selected_node_index: 0,
            focus_index: 0,
            switchover_count: 0,
            unacked_alert_count: 0,
            next_event_seq: 1,
            nodes,
            heartbeat_history,
            failover_events: Vec::new(),
        }
    }

    #[must_use]
    pub fn worst_health(&self) -> WatchdogNodeHealth {
        self.nodes
            .iter()
            .map(|n| n.health)
            .max()
            .unwrap_or(WatchdogNodeHealth::Healthy)
    }

    #[must_use]
    pub fn overall_status_copy(&self) -> &'static str {
        match self.worst_health() {
            WatchdogNodeHealth::Healthy => COPY_STATUS_ALL_NOMINAL,
            WatchdogNodeHealth::Degraded => COPY_STATUS_DEGRADED,
            WatchdogNodeHealth::Unresponsive | WatchdogNodeHealth::Offline => COPY_STATUS_CRITICAL,
        }
    }

    pub fn push_event(
        &mut self,
        severity: FailoverEventSeverity,
        source_label: impl Into<String>,
        target_label: impl Into<String>,
        switchover_ms: f32,
        summary: impl Into<String>,
    ) {
        let seq = self.next_event_seq;
        self.next_event_seq = self.next_event_seq.saturating_add(1);
        let event = FailoverEventVm {
            seq,
            timestamp_label: format!("序号 {seq}"),
            severity,
            source_label: source_label.into(),
            target_label: target_label.into(),
            switchover_ms: sanitize_non_negative_f32(switchover_ms, 5000.0),
            summary: summary.into(),
        };
        if matches!(
            severity,
            FailoverEventSeverity::Warning | FailoverEventSeverity::Critical
        ) {
            self.unacked_alert_count = self.unacked_alert_count.saturating_add(1);
        }
        self.failover_events.insert(0, event);
        if self.failover_events.len() > MAX_FAILOVER_EVENTS {
            self.failover_events.truncate(MAX_FAILOVER_EVENTS);
        }
    }

    pub fn push_heartbeat_sample(&mut self, sample: HeartbeatSampleVm) {
        let clean = sample.sanitized();
        if self.heartbeat_history.len() >= MAX_HEARTBEAT_HISTORY {
            let overflow = self.heartbeat_history.len() + 1 - MAX_HEARTBEAT_HISTORY;
            self.heartbeat_history.drain(0..overflow);
        }
        self.heartbeat_history.push(clean);
    }

    pub fn apply_action(&mut self, action: RedundancyWatchdogAction) -> bool {
        match action {
            RedundancyWatchdogAction::SelectNode(idx) => {
                if self.nodes.is_empty() {
                    self.selected_node_index = 0;
                    return false;
                }
                let clamped = idx.min(self.nodes.len() - 1);
                let changed = self.selected_node_index != clamped;
                self.selected_node_index = clamped;
                changed
            }
            RedundancyWatchdogAction::SwitchTheme(theme_id) => {
                let changed = self.theme_id != theme_id;
                self.theme_id = theme_id;
                changed
            }
            RedundancyWatchdogAction::SetPolicy(policy) => {
                let changed = self.policy != policy;
                self.policy = policy;
                changed
            }
            RedundancyWatchdogAction::CyclePolicy => {
                self.policy = self.policy.next();
                true
            }
            RedundancyWatchdogAction::ToggleAutoArm => {
                self.auto_armed = !self.auto_armed;
                let msg = if self.auto_armed {
                    COPY_EVENT_AUTO_ARM_ON
                } else {
                    COPY_EVENT_AUTO_ARM_OFF
                };
                self.push_event(FailoverEventSeverity::Info, "守卫", "全局", 0.0, msg);
                true
            }
            RedundancyWatchdogAction::TriggerManualFailover => {
                let primary_pos = self
                    .nodes
                    .iter()
                    .position(|n| n.role == WatchdogNodeRole::Primary);
                let standby_pos = self.nodes.iter().position(|n| {
                    n.role == WatchdogNodeRole::HotStandby && n.health.is_failover_ready()
                });
                let (Some(p_idx), Some(s_idx)) = (primary_pos, standby_pos) else {
                    self.push_event(
                        FailoverEventSeverity::Warning,
                        "主用",
                        "热备",
                        0.0,
                        COPY_EVENT_FAILOVER_BLOCKED,
                    );
                    return false;
                };
                let src_label = self.nodes[p_idx].label.clone();
                let dst_label = self.nodes[s_idx].label.clone();
                let switch_ms = self.nodes[s_idx].sync_lag_ms.max(0.8);
                self.nodes[p_idx].role = WatchdogNodeRole::HotStandby;
                self.nodes[s_idx].role = WatchdogNodeRole::Primary;
                self.nodes[s_idx].sync_lag_ms = 0.0;
                self.switchover_count = self.switchover_count.saturating_add(1);
                self.push_event(
                    FailoverEventSeverity::Warning,
                    src_label,
                    dst_label,
                    switch_ms,
                    COPY_EVENT_MANUAL_SWITCH,
                );
                true
            }
            RedundancyWatchdogAction::AcknowledgeAlerts => {
                if self.unacked_alert_count == 0 {
                    return false;
                }
                self.unacked_alert_count = 0;
                self.push_event(
                    FailoverEventSeverity::Info,
                    "控制台",
                    "全局",
                    0.0,
                    COPY_EVENT_ALERTS_ACKED,
                );
                true
            }
            RedundancyWatchdogAction::ResetFailoverCounters => {
                self.switchover_count = 0;
                for node in &mut self.nodes {
                    node.buffer_underruns = 0;
                    node.missed_heartbeats = 0;
                }
                self.push_event(
                    FailoverEventSeverity::Info,
                    "控制台",
                    "全部节点",
                    0.0,
                    COPY_EVENT_COUNTERS_RESET,
                );
                true
            }
            RedundancyWatchdogAction::PushHeartbeat(sample) => {
                self.push_heartbeat_sample(sample);
                true
            }
            RedundancyWatchdogAction::SetNodeHealth { node_index, health } => {
                let Some(node) = self.nodes.get_mut(node_index) else {
                    return false;
                };
                let changed = node.health != health;
                if changed {
                    let label = node.label.clone();
                    node.health = health;
                    let severity = match health {
                        WatchdogNodeHealth::Healthy => FailoverEventSeverity::Info,
                        WatchdogNodeHealth::Degraded => FailoverEventSeverity::Warning,
                        WatchdogNodeHealth::Unresponsive | WatchdogNodeHealth::Offline => {
                            FailoverEventSeverity::Critical
                        }
                    };
                    self.push_event(severity, label, "仲裁", 0.0, health.label_zh());
                }
                changed
            }
            RedundancyWatchdogAction::ToggleCompact => {
                self.compact = !self.compact;
                true
            }
        }
    }
}

pub fn apply_watchdog_action(
    state: &mut RedundancyWatchdogState,
    action: RedundancyWatchdogAction,
) -> bool {
    state.apply_action(action)
}

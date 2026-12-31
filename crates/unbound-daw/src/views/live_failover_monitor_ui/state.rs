use unbound_ui::widgets::Draw2dCommand;

use crate::views::live_failover_monitor_ui::copy::{
    COPY_EVENT_ALERTS_ACKED, COPY_EVENT_DRY_RUN_DONE, COPY_EVENT_SWITCH_BACK_DONE,
    COPY_EVENT_SWITCHOVER_DONE, COPY_PRIMARY_MACHINE, COPY_STANDBY_MACHINE,
};

pub const LIVE_FAILOVER_HUD_MAX_PRIMITIVES: usize = 960;
pub const LIVE_FAILOVER_MAX_TIMELINE_POINTS: usize = 48;
pub const LIVE_FAILOVER_MAX_EVENTS: usize = 16;
pub const DEFAULT_HUD_WIDTH_PX: f32 = 1280.0;
pub const DEFAULT_HUD_HEIGHT_PX: f32 = 720.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailoverLinkState {
    Synchronized,
    Degraded,
    Switching,
    FailedOver,
    Disconnected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MachineRole {
    Primary,
    Standby,
    Isolated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MachineHealthStatus {
    Healthy,
    Warning,
    Critical,
    Offline,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransitionMode {
    AutoHotStandby,
    ManualArmed,
    LockedOut,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailoverEventSeverity {
    Info,
    Warning,
    Critical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailoverHudAction {
    TriggerManualSwitchover,
    SwitchBackToPrimary,
    ToggleLockGuard,
    RunDryRunCheck,
    AcknowledgeAlerts,
    SetTransitionMode(TransitionMode),
}

#[derive(Debug, Clone, PartialEq)]
pub struct FailoverMachineVm {
    pub label: String,
    pub role: MachineRole,
    pub status: MachineHealthStatus,
    pub heartbeat_ms: f32,
    pub clock_drift_us: f32,
    pub cpu_load_norm: f32,
    pub audio_buffer_norm: f32,
    pub packet_loss_norm: f32,
    pub sync_checksum_ok: bool,
    pub muted: bool,
}

impl Default for FailoverMachineVm {
    fn default() -> Self {
        Self {
            label: COPY_PRIMARY_MACHINE.to_string(),
            role: MachineRole::Primary,
            status: MachineHealthStatus::Healthy,
            heartbeat_ms: 1.2,
            clock_drift_us: 14.0,
            cpu_load_norm: 0.28,
            audio_buffer_norm: 0.35,
            packet_loss_norm: 0.0,
            sync_checksum_ok: true,
            muted: false,
        }
    }
}

impl FailoverMachineVm {
    #[must_use]
    pub fn clamped_cpu(&self) -> f32 {
        clamp_unit(self.cpu_load_norm)
    }

    #[must_use]
    pub fn clamped_buffer(&self) -> f32 {
        clamp_unit(self.audio_buffer_norm)
    }

    #[must_use]
    pub fn clamped_packet_loss(&self) -> f32 {
        clamp_unit(self.packet_loss_norm)
    }

    #[must_use]
    pub fn sanitized_heartbeat_ms(&self) -> f32 {
        if self.heartbeat_ms.is_finite() && self.heartbeat_ms >= 0.0 {
            self.heartbeat_ms.min(999.9)
        } else {
            999.9
        }
    }

    #[must_use]
    pub fn sanitized_drift_us(&self) -> f32 {
        if self.clock_drift_us.is_finite() {
            self.clock_drift_us.clamp(-9999.0, 9999.0)
        } else {
            0.0
        }
    }

    #[must_use]
    pub fn has_alert(&self) -> bool {
        !self.sync_checksum_ok
            || matches!(
                self.status,
                MachineHealthStatus::Warning
                    | MachineHealthStatus::Critical
                    | MachineHealthStatus::Offline
            )
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransitionSampleVm {
    pub heartbeat_ms: f32,
    pub drift_us: f32,
    pub failover_active: bool,
}

impl TransitionSampleVm {
    #[must_use]
    pub fn normalized_heartbeat(&self, max_ms: f32) -> f32 {
        let ceiling = if max_ms.is_finite() && max_ms > 0.1 {
            max_ms
        } else {
            20.0
        };
        if self.heartbeat_ms.is_finite() && self.heartbeat_ms >= 0.0 {
            (self.heartbeat_ms / ceiling).clamp(0.0, 1.0)
        } else {
            1.0
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FailoverEventVm {
    pub timecode: String,
    pub summary: String,
    pub severity: FailoverEventSeverity,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LiveFailoverMonitorVm {
    pub stage_name: String,
    pub setlist_cue: String,
    pub link_state: FailoverLinkState,
    pub transition_mode: TransitionMode,
    pub lock_guard_active: bool,
    pub armed_for_switchover: bool,
    pub last_switchover_ms: f32,
    pub switchover_count: u32,
    pub sync_progress_norm: f32,
    pub alert_threshold_ms: f32,
    pub unacknowledged_alerts: u32,
    pub primary: FailoverMachineVm,
    pub standby: FailoverMachineVm,
    pub timeline: Vec<TransitionSampleVm>,
    pub events: Vec<FailoverEventVm>,
}

impl Default for LiveFailoverMonitorVm {
    fn default() -> Self {
        let standby = FailoverMachineVm {
            label: COPY_STANDBY_MACHINE.to_string(),
            role: MachineRole::Standby,
            status: MachineHealthStatus::Healthy,
            heartbeat_ms: 1.4,
            clock_drift_us: 18.0,
            cpu_load_norm: 0.24,
            audio_buffer_norm: 0.34,
            packet_loss_norm: 0.0,
            sync_checksum_ok: true,
            muted: true,
        };
        Self {
            stage_name: String::new(),
            setlist_cue: String::new(),
            link_state: FailoverLinkState::Synchronized,
            transition_mode: TransitionMode::AutoHotStandby,
            lock_guard_active: false,
            armed_for_switchover: true,
            last_switchover_ms: 0.0,
            switchover_count: 0,
            sync_progress_norm: 1.0,
            alert_threshold_ms: 8.0,
            unacknowledged_alerts: 0,
            primary: FailoverMachineVm::default(),
            standby,
            timeline: Vec::new(),
            events: Vec::new(),
        }
    }
}

impl LiveFailoverMonitorVm {
    #[must_use]
    pub fn clamped_sync_progress(&self) -> f32 {
        clamp_unit(self.sync_progress_norm)
    }

    #[must_use]
    pub fn sanitized_threshold_ms(&self) -> f32 {
        if self.alert_threshold_ms.is_finite() && self.alert_threshold_ms >= 0.5 {
            self.alert_threshold_ms.min(100.0)
        } else {
            8.0
        }
    }

    #[must_use]
    pub fn sanitized_last_switchover_ms(&self) -> f32 {
        if self.last_switchover_ms.is_finite() && self.last_switchover_ms >= 0.0 {
            self.last_switchover_ms.min(9999.9)
        } else {
            0.0
        }
    }

    #[must_use]
    pub fn has_critical_alert(&self) -> bool {
        matches!(
            self.link_state,
            FailoverLinkState::Disconnected | FailoverLinkState::FailedOver
        ) || matches!(
            self.primary.status,
            MachineHealthStatus::Critical | MachineHealthStatus::Offline
        ) || matches!(
            self.standby.status,
            MachineHealthStatus::Critical | MachineHealthStatus::Offline
        )
    }

    #[must_use]
    pub fn has_warning_alert(&self) -> bool {
        matches!(
            self.link_state,
            FailoverLinkState::Degraded | FailoverLinkState::Switching
        ) || self.primary.has_alert()
            || self.standby.has_alert()
    }

    pub fn push_event(&mut self, event: FailoverEventVm) {
        self.events.push(event);
        if self.events.len() > LIVE_FAILOVER_MAX_EVENTS {
            let overflow = self.events.len().saturating_sub(LIVE_FAILOVER_MAX_EVENTS);
            self.events.drain(0..overflow);
        }
    }

    pub fn apply_action(&mut self, action: FailoverHudAction) -> bool {
        match action {
            FailoverHudAction::ToggleLockGuard => {
                self.lock_guard_active = !self.lock_guard_active;
                if self.lock_guard_active {
                    self.transition_mode = TransitionMode::LockedOut;
                } else {
                    self.transition_mode = TransitionMode::AutoHotStandby;
                }
                true
            }
            FailoverHudAction::TriggerManualSwitchover => {
                if self.lock_guard_active || self.transition_mode == TransitionMode::LockedOut {
                    return false;
                }
                self.primary.role = MachineRole::Standby;
                self.primary.muted = true;
                self.standby.role = MachineRole::Primary;
                self.standby.muted = false;
                self.link_state = FailoverLinkState::FailedOver;
                self.switchover_count = self.switchover_count.saturating_add(1);
                self.last_switchover_ms = 2.6;
                self.unacknowledged_alerts = self.unacknowledged_alerts.saturating_add(1);
                self.push_event(FailoverEventVm {
                    timecode: "00:00:00:00".to_string(),
                    summary: COPY_EVENT_SWITCHOVER_DONE.to_string(),
                    severity: FailoverEventSeverity::Critical,
                });
                true
            }
            FailoverHudAction::SwitchBackToPrimary => {
                if self.lock_guard_active || self.transition_mode == TransitionMode::LockedOut {
                    return false;
                }
                self.primary.role = MachineRole::Primary;
                self.primary.muted = false;
                self.standby.role = MachineRole::Standby;
                self.standby.muted = true;
                self.link_state = FailoverLinkState::Synchronized;
                self.sync_progress_norm = 1.0;
                self.push_event(FailoverEventVm {
                    timecode: "00:00:00:00".to_string(),
                    summary: COPY_EVENT_SWITCH_BACK_DONE.to_string(),
                    severity: FailoverEventSeverity::Info,
                });
                true
            }
            FailoverHudAction::RunDryRunCheck => {
                self.armed_for_switchover = true;
                self.sync_progress_norm = 1.0;
                self.push_event(FailoverEventVm {
                    timecode: "00:00:00:00".to_string(),
                    summary: COPY_EVENT_DRY_RUN_DONE.to_string(),
                    severity: FailoverEventSeverity::Info,
                });
                true
            }
            FailoverHudAction::AcknowledgeAlerts => {
                let had_alerts = self.unacknowledged_alerts > 0;
                self.unacknowledged_alerts = 0;
                if had_alerts {
                    self.push_event(FailoverEventVm {
                        timecode: "00:00:00:00".to_string(),
                        summary: COPY_EVENT_ALERTS_ACKED.to_string(),
                        severity: FailoverEventSeverity::Info,
                    });
                }
                had_alerts
            }
            FailoverHudAction::SetTransitionMode(mode) => {
                if self.transition_mode == mode {
                    return false;
                }
                self.transition_mode = mode;
                self.lock_guard_active = mode == TransitionMode::LockedOut;
                true
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LiveFailoverRenderStats {
    pub primitive_count: usize,
    pub within_budget: bool,
    pub rendered_events: usize,
    pub rendered_timeline_points: usize,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Draw2dScene {
    commands: Vec<Draw2dCommand>,
}

impl Draw2dScene {
    #[must_use]
    pub fn new() -> Self {
        Self {
            commands: Vec::new(),
        }
    }

    #[must_use]
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            commands: Vec::with_capacity(capacity),
        }
    }

    pub fn push(&mut self, command: Draw2dCommand) {
        self.commands.push(command);
    }

    #[must_use]
    pub fn commands(&self) -> &[Draw2dCommand] {
        &self.commands
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.commands.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.commands.is_empty()
    }

    pub fn clear(&mut self) {
        self.commands.clear();
    }
}

#[must_use]
pub(crate) fn clamp_unit(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

#[must_use]
pub(crate) fn sanitize_dimension(value: f32, fallback: f32) -> f32 {
    if value.is_finite() && value > 1.0 {
        value
    } else {
        fallback
    }
}

#[must_use]
pub(crate) fn format_ms(value: f32) -> String {
    format!("{value:.1}")
}

#[must_use]
pub(crate) fn format_drift_us(value: f32) -> String {
    format!("{value:+.0}")
}

#[must_use]
pub(crate) fn format_percent(norm: f32) -> String {
    let pct = clamp_unit(norm) * 100.0;
    format!("{pct:.0}")
}

use super::copy::{COPY_BADGE_ACCEPTABLE, COPY_BADGE_ALERT, COPY_BADGE_DANGER, COPY_BADGE_GOOD};

pub const INDACOUSTIC_MONITOR_MAX_DRAW_COMMANDS: usize = 1150;
pub const INDACOUSTIC_MAX_MACHINES: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MonitorViewport {
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MachineHealthBadge {
    Good,
    Acceptable,
    Alert,
    Danger,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MachineCardVm {
    pub asset_id: String,
    pub display_name: String,
    pub rated_rpm: f32,
    pub velocity_rms_mm_s: f32,
    pub crest_factor: f32,
    pub spectral_kurtosis: f32,
    pub impact_events: u32,
    pub badge: MachineHealthBadge,
}

#[derive(Debug, Clone, PartialEq)]
pub struct IndustrialMonitorViewState {
    pub plant_name: String,
    pub show_alerts_only: bool,
    pub selected_asset_id: Option<String>,
    pub machines: Vec<MachineCardVm>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MonitorRenderStats {
    pub total_commands: usize,
    pub cards_rendered: usize,
    pub within_budget: bool,
}

pub fn is_alert_badge(badge: MachineHealthBadge) -> bool {
    matches!(
        badge,
        MachineHealthBadge::Alert | MachineHealthBadge::Danger
    )
}

pub fn badge_label_zh(badge: MachineHealthBadge) -> &'static str {
    match badge {
        MachineHealthBadge::Good => COPY_BADGE_GOOD,
        MachineHealthBadge::Acceptable => COPY_BADGE_ACCEPTABLE,
        MachineHealthBadge::Alert => COPY_BADGE_ALERT,
        MachineHealthBadge::Danger => COPY_BADGE_DANGER,
    }
}

pub fn sanitize_non_negative(value: f32) -> f32 {
    if value.is_finite() && value > 0.0 {
        value
    } else {
        0.0
    }
}

pub fn visible_machines(state: &IndustrialMonitorViewState) -> Vec<&MachineCardVm> {
    state
        .machines
        .iter()
        .filter(|machine| !state.show_alerts_only || is_alert_badge(machine.badge))
        .take(INDACOUSTIC_MAX_MACHINES)
        .collect()
}

pub fn active_machine<'a>(
    state: &'a IndustrialMonitorViewState,
    visible: &[&'a MachineCardVm],
) -> Option<&'a MachineCardVm> {
    if let Some(selected_id) = state.selected_asset_id.as_deref()
        && let Some(found) = visible.iter().copied().find(|m| m.asset_id == selected_id)
    {
        return Some(found);
    }
    visible.first().copied()
}

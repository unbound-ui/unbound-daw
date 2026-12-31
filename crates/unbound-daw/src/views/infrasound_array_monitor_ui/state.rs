pub const INFRASOUND_ARRAY_MAX_DRAW_COMMANDS: usize = 1150;
pub const DEFAULT_ARRAY_APERTURE_M: f32 = 1200.0;
pub const STALTA_TRIGGER_THRESHOLD: f32 = 4.0;
pub const MAX_ELEMENT_TILES: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArrayMonitorPanelMode {
    PolarRadar,
    WaveformEnergy,
    ElementHealth,
}

#[derive(Debug, Clone, PartialEq)]
pub struct InfrasoundArrayMonitorViewState {
    pub mode: ArrayMonitorPanelMode,
    pub selected_station_id: Option<String>,
    pub stalta_ratio: f32,
    pub coherence_score: f32,
    pub azimuth_deg: f32,
    pub slowness_s_per_km: f32,
    pub online_count: u16,
    pub total_count: u16,
    pub in_trigger: bool,
    pub dropped_trigger_count: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InfrasoundArrayMonitorAction {
    SwitchMode(ArrayMonitorPanelMode),
    ResetDetector,
    SelectNextStation,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArrayMonitorViewport {
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArrayMonitorRenderStats {
    pub total_commands: usize,
    pub within_budget: bool,
}

pub fn sanitize_finite(value: f32, fallback: f32) -> f32 {
    if value.is_finite() { value } else { fallback }
}

pub fn sanitize_unit(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

pub fn normalize_azimuth_deg(value: f32) -> f32 {
    let raw = sanitize_finite(value, 0.0);
    raw.rem_euclid(360.0)
}

pub fn apparent_velocity_km_s(slowness_s_per_km: f32) -> Option<f32> {
    let s = sanitize_finite(slowness_s_per_km, 0.0);
    if s > 0.001 { Some(1.0 / s) } else { None }
}

pub fn apply_action(
    state: &mut InfrasoundArrayMonitorViewState,
    action: InfrasoundArrayMonitorAction,
    stations: &[String],
) {
    match action {
        InfrasoundArrayMonitorAction::SwitchMode(mode) => {
            state.mode = mode;
        }
        InfrasoundArrayMonitorAction::ResetDetector => {
            state.in_trigger = false;
            state.stalta_ratio = 1.0;
            state.dropped_trigger_count = 0;
        }
        InfrasoundArrayMonitorAction::SelectNextStation => {
            if stations.is_empty() {
                state.selected_station_id = None;
                return;
            }
            let next_idx = match state.selected_station_id.as_deref() {
                Some(current) => match stations.iter().position(|s| s == current) {
                    Some(pos) => (pos + 1) % stations.len(),
                    None => 0,
                },
                None => 0,
            };
            if let Some(id) = stations.get(next_idx) {
                state.selected_station_id = Some(id.clone());
            }
        }
    }
}
